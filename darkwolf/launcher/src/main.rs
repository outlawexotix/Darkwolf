#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

fn has_profile_argument(args: &[OsString]) -> bool {
    args.iter().any(|arg| {
        let value = arg.to_string_lossy();
        value == "--user-data-dir" || value.starts_with("--user-data-dir=")
    })
}

fn browser_arguments(args: Vec<OsString>, profile: Option<&Path>) -> Vec<OsString> {
    let mut result = Vec::new();
    if !has_profile_argument(&args) {
        if let Some(profile) = profile {
            let mut option = OsString::from("--user-data-dir=");
            option.push(profile.as_os_str());
            result.push(option);
        }
    }
    result.push(OsString::from("--no-first-run"));
    result.push(OsString::from("--no-default-browser-check"));
    if args.is_empty() {
        result.push(OsString::from("chrome://darkwolf/"));
    }
    result.extend(args);
    result
}

fn launch() -> Result<(), String> {
    let executable = env::current_exe().map_err(|e| format!("Cannot locate Darkwolf. {e}"))?;
    let directory = executable
        .parent()
        .ok_or("Cannot locate the Darkwolf folder.")?;
    let browser = directory.join("chrome.exe");
    if !browser.is_file() {
        return Err(
            "The Darkwolf browser files are missing. Keep Darkwolf.exe beside chrome.exe.".into(),
        );
    }
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let profile: Option<PathBuf> = if has_profile_argument(&args) {
        None
    } else {
        Some(
            PathBuf::from(
                env::var_os(OsStr::new("LOCALAPPDATA"))
                    .ok_or("Windows Local AppData is unavailable.")?,
            )
            .join("Darkwolf")
            .join("User Data"),
        )
    };
    Command::new(browser)
        .args(browser_arguments(args, profile.as_deref()))
        .spawn()
        .map_err(|e| format!("Cannot start the Darkwolf browser. {e}"))?;
    Ok(())
}

#[cfg(target_os = "windows")]
fn show_error(message: &str) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            window: *mut std::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            flags: u32,
        ) -> i32;
    }
    let text: Vec<u16> = OsStr::new(message).encode_wide().chain(Some(0)).collect();
    let caption: Vec<u16> = OsStr::new("Darkwolf")
        .encode_wide()
        .chain(Some(0))
        .collect();
    unsafe {
        MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x10);
    }
}

#[cfg(not(target_os = "windows"))]
fn show_error(message: &str) {
    eprintln!("{message}");
}

fn main() {
    if let Err(message) = launch() {
        show_error(&message);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_workspace_with_a_separate_profile() {
        let args = browser_arguments(vec![], Some(Path::new("C:/Local/Darkwolf/User Data")));
        assert_eq!(
            args,
            [
                "--user-data-dir=C:/Local/Darkwolf/User Data",
                "--no-first-run",
                "--no-default-browser-check",
                "chrome://darkwolf/"
            ]
        );
    }

    #[test]
    fn forwards_explicit_arguments_and_preserves_profile_choice() {
        let args = vec![
            OsString::from("--user-data-dir=C:/Test"),
            OsString::from("https://example.com/"),
        ];
        let actual = browser_arguments(args, Some(Path::new("C:/Unused")));
        assert_eq!(
            actual,
            [
                "--no-first-run",
                "--no-default-browser-check",
                "--user-data-dir=C:/Test",
                "https://example.com/"
            ]
        );
    }
}
