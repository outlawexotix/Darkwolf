//! Windows-only, local-only byte pipe. All blocking I/O runs on a worker.
//! The pipe has a protected DACL containing only the current user SID.
use crate::gate::{valid_hex, Shared, MAX_FRAME};
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

type HandleValue = isize;
const INVALID_HANDLE: HandleValue = -1;
const IO_PENDING: u32 = 997;
const PIPE_CONNECTED: u32 = 535;
const OVERLAPPED_FLAG: u32 = 0x4000_0000;

#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

#[repr(C)]
struct Overlapped {
    internal: usize,
    internal_high: usize,
    offset: u32,
    offset_high: u32,
    event: HandleValue,
}

#[repr(C)]
struct TokenUser {
    sid: *mut c_void,
    attributes: u32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> HandleValue;
    fn CloseHandle(handle: HandleValue) -> i32;
    fn GetLastError() -> u32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
    fn CreateEventW(
        attrs: *const SecurityAttributes,
        manual: i32,
        initial: i32,
        name: *const u16,
    ) -> HandleValue;
    fn SetEvent(event: HandleValue) -> i32;
    fn WaitForSingleObject(handle: HandleValue, milliseconds: u32) -> u32;
    fn WaitForMultipleObjects(
        count: u32,
        handles: *const HandleValue,
        wait_all: i32,
        milliseconds: u32,
    ) -> u32;
    fn GetOverlappedResult(
        handle: HandleValue,
        overlapped: *mut Overlapped,
        transferred: *mut u32,
        wait: i32,
    ) -> i32;
    fn CancelIoEx(handle: HandleValue, overlapped: *mut Overlapped) -> i32;
    fn CreateNamedPipeW(
        name: *const u16,
        open_mode: u32,
        pipe_mode: u32,
        instances: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        attrs: *const SecurityAttributes,
    ) -> HandleValue;
    fn ConnectNamedPipe(pipe: HandleValue, overlapped: *mut Overlapped) -> i32;
    fn DisconnectNamedPipe(pipe: HandleValue) -> i32;
    fn ReadFile(
        file: HandleValue,
        buffer: *mut c_void,
        size: u32,
        transferred: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    fn WriteFile(
        file: HandleValue,
        buffer: *const c_void,
        size: u32,
        transferred: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    fn WaitNamedPipeW(name: *const u16, timeout: u32) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        attrs: *const SecurityAttributes,
        disposition: u32,
        flags: u32,
        template: HandleValue,
    ) -> HandleValue;
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(process: HandleValue, access: u32, token: *mut HandleValue) -> i32;
    fn GetTokenInformation(
        token: HandleValue,
        class: u32,
        info: *mut c_void,
        size: u32,
        needed: *mut u32,
    ) -> i32;
    fn ConvertSidToStringSidW(sid: *mut c_void, string: *mut *mut u16) -> i32;
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        descriptor: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
}

#[link(name = "bcrypt")]
extern "system" {
    fn BCryptGenRandom(algorithm: HandleValue, buffer: *mut u8, size: u32, flags: u32) -> i32;
}

struct Handle(HandleValue);
impl Handle {
    fn new(value: HandleValue) -> Option<Self> {
        if value == 0 || value == INVALID_HANDLE {
            None
        } else {
            Some(Self(value))
        }
    }
    fn event() -> Option<Self> {
        Self::new(unsafe { CreateEventW(null(), 1, 0, null()) })
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub(crate) fn random_hex(bytes: usize) -> Option<String> {
    if bytes == 0 || bytes > 64 {
        return None;
    }
    let mut data = vec![0u8; bytes];
    if unsafe { BCryptGenRandom(0, data.as_mut_ptr(), bytes as u32, 2) } < 0 {
        return None;
    }
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut result = String::with_capacity(bytes * 2);
    for byte in data {
        result.push(HEX[(byte >> 4) as usize] as char);
        result.push(HEX[(byte & 15) as usize] as char);
    }
    Some(result)
}

fn user_security_descriptor() -> Option<*mut c_void> {
    let mut token = 0;
    if unsafe { OpenProcessToken(GetCurrentProcess(), 8, &mut token) } == 0 {
        return None;
    }
    let token = Handle::new(token)?;
    let mut needed = 0;
    unsafe {
        GetTokenInformation(token.0, 1, null_mut(), 0, &mut needed);
    }
    if needed < std::mem::size_of::<TokenUser>() as u32 || needed > 65536 {
        return None;
    }
    let mut data = vec![0u8; needed as usize];
    if unsafe { GetTokenInformation(token.0, 1, data.as_mut_ptr().cast(), needed, &mut needed) }
        == 0
    {
        return None;
    }
    // The backing buffer remains alive until the SID has been converted.
    let user = unsafe { std::ptr::read_unaligned(data.as_ptr().cast::<TokenUser>()) };
    let mut sid_text = null_mut();
    if unsafe { ConvertSidToStringSidW(user.sid, &mut sid_text) } == 0 || sid_text.is_null() {
        return None;
    }
    let mut len = 0;
    while len < 256 && unsafe { *sid_text.add(len) } != 0 {
        len += 1;
    }
    let sid = if len < 256 {
        String::from_utf16(unsafe { std::slice::from_raw_parts(sid_text, len) }).ok()
    } else {
        None
    };
    unsafe {
        LocalFree(sid_text.cast());
    }
    let sid = sid?;
    // ConvertSidToStringSidW is trusted, but limit SDDL to SID syntax anyway.
    if !sid.starts_with("S-1-")
        || !sid
            .bytes()
            .all(|c| c.is_ascii_digit() || c == b'-' || c == b'S')
    {
        return None;
    }
    let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
    let mut descriptor = null_mut();
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            1,
            &mut descriptor,
            null_mut(),
        )
    } == 0
        || descriptor.is_null()
    {
        return None;
    }
    Some(descriptor)
}

// Cancel and drain pending I/O before the stack OVERLAPPED or buffer is freed.
fn operation<F>(
    handle: HandleValue,
    stop: HandleValue,
    timeout: u32,
    connect: bool,
    f: F,
) -> Option<usize>
where
    F: FnOnce(*mut Overlapped, *mut u32) -> i32,
{
    let event = Handle::event()?;
    let mut ov = Overlapped {
        internal: 0,
        internal_high: 0,
        offset: 0,
        offset_high: 0,
        event: event.0,
    };
    let mut transferred = 0;
    if f(&mut ov, &mut transferred) != 0 {
        if connect || unsafe { GetOverlappedResult(handle, &mut ov, &mut transferred, 0) } != 0 {
            return Some(transferred as usize);
        }
        return None;
    }
    let error = unsafe { GetLastError() };
    if connect && error == PIPE_CONNECTED {
        return Some(0);
    }
    if error != IO_PENDING {
        return None;
    }
    let handles = [stop, event.0];
    let wait = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, timeout) };
    if wait != 1 {
        unsafe {
            CancelIoEx(handle, &mut ov);
            GetOverlappedResult(handle, &mut ov, &mut transferred, 1);
        }
        return None;
    }
    if unsafe { GetOverlappedResult(handle, &mut ov, &mut transferred, 0) } == 0 {
        None
    } else {
        Some(transferred as usize)
    }
}

fn remaining(deadline: Instant) -> Option<u32> {
    let d = deadline.saturating_duration_since(Instant::now());
    if d.is_zero() {
        None
    } else {
        Some(d.as_millis().clamp(1, u32::MAX as u128 - 1) as u32)
    }
}

fn read_exact(
    pipe: HandleValue,
    stop: HandleValue,
    mut data: &mut [u8],
    deadline: Instant,
) -> Option<()> {
    while !data.is_empty() {
        let n = operation(
            pipe,
            stop,
            remaining(deadline)?,
            false,
            |ov, count| unsafe {
                ReadFile(pipe, data.as_mut_ptr().cast(), data.len() as u32, count, ov)
            },
        )?;
        if n == 0 || n > data.len() {
            return None;
        }
        data = &mut data[n..];
    }
    Some(())
}

fn write_all(
    pipe: HandleValue,
    stop: HandleValue,
    mut data: &[u8],
    deadline: Instant,
) -> Option<()> {
    while !data.is_empty() {
        let n = operation(
            pipe,
            stop,
            remaining(deadline)?,
            false,
            |ov, count| unsafe {
                WriteFile(pipe, data.as_ptr().cast(), data.len() as u32, count, ov)
            },
        )?;
        if n == 0 || n > data.len() {
            return None;
        }
        data = &data[n..];
    }
    Some(())
}

fn read_frame(pipe: HandleValue, stop: HandleValue, timeout: Duration) -> Option<Vec<u8>> {
    let deadline = Instant::now() + timeout;
    let mut size = [0; 4];
    read_exact(pipe, stop, &mut size, deadline)?;
    let size = u32::from_le_bytes(size) as usize;
    if size == 0 || size > MAX_FRAME {
        return None;
    }
    let mut data = vec![0; size];
    read_exact(pipe, stop, &mut data, deadline)?;
    Some(data)
}

fn write_frame(pipe: HandleValue, stop: HandleValue, data: &[u8]) -> Option<()> {
    if data.is_empty() || data.len() > MAX_FRAME {
        return None;
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    write_all(pipe, stop, &(data.len() as u32).to_le_bytes(), deadline)?;
    write_all(pipe, stop, data, deadline)
}

pub(crate) struct Server {
    stop: Handle,
    worker: JoinHandle<()>,
}

impl Server {
    pub(crate) fn start(shared: Arc<Shared>) -> Option<(Self, String)> {
        let name = format!(r"\\.\pipe\darkwolf-{}", random_hex(16)?);
        let token = random_hex(32)?;
        let descriptor =
            serde_json::json!({"version": 1, "pipe": name, "token": token}).to_string();
        let security = user_security_descriptor()?;
        let attrs = SecurityAttributes {
            length: std::mem::size_of::<SecurityAttributes>() as u32,
            descriptor: security,
            inherit: 0,
        };
        let name_wide = wide(&name);
        // FIRST_PIPE_INSTANCE and REJECT_REMOTE_CLIENTS prevent name sharing and remote access.
        let pipe = Handle::new(unsafe {
            CreateNamedPipeW(
                name_wide.as_ptr(),
                3 | OVERLAPPED_FLAG | 0x0008_0000,
                8,
                1,
                MAX_FRAME as u32,
                MAX_FRAME as u32,
                0,
                &attrs,
            )
        });
        unsafe {
            LocalFree(security);
        }
        let pipe = pipe?;
        let stop = Handle::event()?;
        let stop_value = stop.0;
        let worker = thread::Builder::new()
            .name("darkwolf-mcp-pipe".into())
            .spawn(move || {
                // Move the owning handle into the worker. Capturing just its
                // Copy-valued field would close it when start() returns.
                let pipe = pipe;
                loop {
                    let connected = operation(pipe.0, stop_value, u32::MAX, true, |ov, _| unsafe {
                        ConnectNamedPipe(pipe.0, ov)
                    });
                    if connected.is_none() {
                        if unsafe { WaitForSingleObject(stop_value, 0) } == 0 {
                            break;
                        }
                        // A client can connect and disconnect before ConnectNamedPipe.
                        unsafe {
                            DisconnectNamedPipe(pipe.0);
                        }
                        thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    if let Some(frame) = read_frame(pipe.0, stop_value, Duration::from_secs(3)) {
                        let accepted = shared.begin(&token, &frame) && shared.wait_result();
                        let reply = if accepted {
                            br#"{"status":"queued"}"#.as_slice()
                        } else {
                            br#"{"status":"rejected"}"#.as_slice()
                        };
                        if write_frame(pipe.0, stop_value, reply).is_some() {
                            // Do not disconnect before the peer has read the response.
                            let mut ack = [0u8; 1];
                            let _ = read_exact(
                                pipe.0,
                                stop_value,
                                &mut ack,
                                Instant::now() + Duration::from_secs(2),
                            );
                        }
                    }
                    unsafe {
                        DisconnectNamedPipe(pipe.0);
                    }
                }
            })
            .ok()?;
        Some((Self { stop, worker }, descriptor))
    }

    pub(crate) fn stop(self) {
        unsafe {
            SetEvent(self.stop.0);
        }
        let _ = self.worker.join();
    }
}

/// Connect only to a syntactically valid Darkwolf local pipe. Acknowledges the
/// response before closing so the server can safely reuse its sole instance.
pub(crate) fn exchange(name: &str, packet: &[u8]) -> Option<Vec<u8>> {
    let suffix = name.strip_prefix(r"\\.\pipe\darkwolf-")?;
    if !valid_hex(suffix, 32) || packet.is_empty() || packet.len() > MAX_FRAME {
        return None;
    }
    let name = wide(name);
    if unsafe { WaitNamedPipeW(name.as_ptr(), 1500) } == 0 {
        return None;
    }
    // SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION prevents impersonation.
    let pipe = Handle::new(unsafe {
        CreateFileW(
            name.as_ptr(),
            0xc000_0000,
            0,
            null(),
            3,
            OVERLAPPED_FLAG | 0x0010_0000 | 0x0001_0000,
            0,
        )
    })?;
    let stop = Handle::event()?;
    write_frame(pipe.0, stop.0, packet)?;
    let response = read_frame(pipe.0, stop.0, Duration::from_secs(65))?;
    write_all(
        pipe.0,
        stop.0,
        &[1],
        Instant::now() + Duration::from_secs(2),
    )?;
    Some(response)
}
