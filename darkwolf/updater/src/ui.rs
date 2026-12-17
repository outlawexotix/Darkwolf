use darkwolf_updater::{
    download_path, install_arguments, select_update, stage_installer, windows, Update, Version,
    CURRENT_VERSION, RELEASES_API,
};
use std::cell::RefCell;
use std::ffi::c_void;
use std::io::Read;
use std::path::PathBuf;
use std::ptr::null_mut;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{GetStockObject, DEFAULT_GUI_FONT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

enum Event {
    Checked(Result<Option<Update>, String>),
    Progress(u64),
    Downloaded(Result<PathBuf, String>),
    Launched(Result<(), String>),
}

struct App {
    status: HWND,
    check: HWND,
    download: HWND,
    install: HWND,
    tx: Sender<Event>,
    rx: Receiver<Event>,
    update: Option<Update>,
    file: Option<PathBuf>,
    busy: bool,
}

thread_local! { static APP: RefCell<Option<App>> = const { RefCell::new(None) }; }

impl App {
    fn display(&self, text: &str) {
        unsafe {
            SetWindowTextW(self.status, wide(text).as_ptr());
            EnableWindow(self.check, (!self.busy) as i32);
            EnableWindow(
                self.download,
                (!self.busy && self.update.is_some() && self.file.is_none()) as i32,
            );
            EnableWindow(self.install, (!self.busy && self.file.is_some()) as i32);
        }
    }
    fn check(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.update = None;
        self.file = None;
        self.display("Checking GitHub for updates…");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let response = windows::get(RELEASES_API)?;
                let mut json = Vec::new();
                response
                    .take(2 * 1024 * 1024 + 1)
                    .read_to_end(&mut json)
                    .map_err(|e| e.to_string())?;
                if json.len() > 2 * 1024 * 1024 {
                    return Err("GitHub response is too large.".into());
                }
                select_update(
                    &json,
                    Version::parse(CURRENT_VERSION).ok_or("Invalid installed version.")?,
                )
            })();
            let _ = tx.send(Event::Checked(result));
        });
    }
    fn download(&mut self) {
        if self.busy {
            return;
        }
        let Some(update) = self.update.clone() else {
            return;
        };
        self.busy = true;
        self.display("Downloading update…");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                let base =
                    std::env::var_os("LOCALAPPDATA").ok_or("Local AppData is unavailable.")?;
                let dir = PathBuf::from(base).join("Darkwolf").join("Updates");
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("Cannot create update folder: {e}"))?;
                let nonce = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_err(|e| e.to_string())?
                    .as_nanos();
                let path = download_path(&dir, &update, nonce);
                let response = windows::get(&update.url())?;
                let mut last = 0;
                stage_installer(response, &update, &path, |total| {
                    if total - last >= 1024 * 1024 || total == update.size {
                        last = total;
                        let _ = tx.send(Event::Progress(total));
                    }
                })?;
                Ok(path)
            })();
            let _ = tx.send(Event::Downloaded(result));
        });
    }
    fn install(&mut self) {
        if self.busy {
            return;
        }
        let (Some(update), Some(file)) = (self.update.clone(), self.file.clone()) else {
            return;
        };
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        let Some(dir) =
            dir.filter(|d| d.join("Darkwolf.exe").is_file() && d.join("unins000.exe").is_file())
        else {
            self.display("Open Updates from an installed copy of Darkwolf to install.");
            return;
        };
        self.busy = true;
        self.display("Verifying installer and opening Setup…");
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (|| {
                // Recheck immediately before launch and deny writes/deletion while starting it.
                use std::os::windows::fs::OpenOptionsExt;
                let handle = std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(1)
                    .open(&file)
                    .map_err(|e| format!("Cannot lock installer: {e}"))?;
                if handle.metadata().map_err(|e| e.to_string())?.len() != update.size
                    || windows::sha256(&handle)? != update.sha256
                {
                    return Err("Installer verification failed. Download it again.".into());
                }
                std::process::Command::new(&file)
                    .args(install_arguments(&dir))
                    .spawn()
                    .map_err(|e| format!("Cannot start Setup: {e}"))?;
                drop(handle);
                Ok(())
            })();
            let _ = tx.send(Event::Launched(result));
        });
    }
    fn poll(&mut self, window: HWND) {
        while let Ok(event) = self.rx.try_recv() {
            match event {
                Event::Checked(result) => {
                    self.busy = false;
                    match result {
                        Ok(Some(update)) => {
                            let text = format!(
                                "Darkwolf {} is available. Download size {:.1} MB.",
                                update.version,
                                update.size as f64 / 1_000_000.0
                            );
                            self.update = Some(update);
                            self.display(&text);
                        }
                        Ok(None) => self.display("Darkwolf is up to date."),
                        Err(e) => self.display(&format!("Update check failed. {e}")),
                    }
                }
                Event::Progress(bytes) => {
                    let percent = self
                        .update
                        .as_ref()
                        .map_or(0, |u| bytes.saturating_mul(100) / u.size);
                    self.display(&format!("Downloading update… {percent}%"));
                }
                Event::Downloaded(result) => {
                    self.busy = false;
                    match result {
                        Ok(path) => {
                            self.file = Some(path);
                            self.display(
                                "Download verified. Install opens Setup and may close Darkwolf.",
                            );
                        }
                        Err(e) => self.display(&format!("Download failed. {e}")),
                    }
                }
                Event::Launched(result) => {
                    self.busy = false;
                    match result {
                        Ok(()) => {
                            unsafe {
                                DestroyWindow(window);
                            }
                            return;
                        }
                        Err(e) => {
                            self.file = None;
                            self.display(&format!("Installation could not start. {e}"));
                        }
                    }
                }
            }
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_TIMER => {
            APP.with(|a| {
                if let Some(app) = a.borrow_mut().as_mut() {
                    app.poll(hwnd);
                }
            });
            0
        }
        WM_COMMAND => {
            APP.with(|a| {
                if let Some(app) = a.borrow_mut().as_mut() {
                    match w & 0xffff {
                        101 => app.check(),
                        102 => app.download(),
                        103 => app.install(),
                        _ => {}
                    }
                }
            });
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}

unsafe fn control(
    parent: HWND,
    class: &str,
    text: &str,
    style: u32,
    id: usize,
    bounds: (i32, i32, i32, i32),
) -> HWND {
    let (x, y, width, height) = bounds;
    let hwnd = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        width,
        height,
        parent,
        id as _,
        null_mut(),
        null_mut::<c_void>(),
    );
    if !hwnd.is_null() {
        SendMessageW(
            hwnd,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
    }
    hwnd
}

pub fn run() {
    unsafe {
        let instance = GetModuleHandleW(null_mut());
        let class = wide("DarkwolfUpdateWindow");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(null_mut(), IDI_APPLICATION),
            ..std::mem::zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return;
        }
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            wide("Darkwolf Updates").as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            580,
            245,
            null_mut(),
            null_mut(),
            instance,
            null_mut(),
        );
        if window.is_null() {
            return;
        }
        control(
            window,
            "STATIC",
            &format!("Darkwolf {CURRENT_VERSION} · Windows x64"),
            0,
            0,
            (24, 20, 510, 25),
        );
        let status = control(window, "STATIC", "", 0, 0, (24, 58, 510, 64));
        let check = control(
            window,
            "BUTTON",
            "Check again",
            WS_TABSTOP,
            101,
            (24, 140, 145, 30),
        );
        let download = control(
            window,
            "BUTTON",
            "Download",
            WS_TABSTOP,
            102,
            (187, 140, 145, 30),
        );
        let install = control(
            window,
            "BUTTON",
            "Install…",
            WS_TABSTOP,
            103,
            (350, 140, 145, 30),
        );
        let (tx, rx) = mpsc::channel();
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                status,
                check,
                download,
                install,
                tx,
                rx,
                update: None,
                file: None,
                busy: false,
            });
            a.borrow_mut().as_mut().unwrap().check();
        });
        SetTimer(window, 1, 150, None);
        ShowWindow(window, SW_SHOW);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        APP.with(|a| *a.borrow_mut() = None);
    }
}
