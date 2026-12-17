//! Windows HTTPS and SHA-256 using the system trust store and CNG.
use std::ffi::c_void;
use std::io::{self, Read};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;
use windows_sys::Win32::Security::Cryptography::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
fn error(operation: &str) -> String {
    format!("{operation}: {}", io::Error::last_os_error())
}

struct Handle(*mut c_void);
impl Handle {
    fn new(raw: *mut c_void, operation: &str) -> Result<Self, String> {
        if raw.is_null() {
            Err(error(operation))
        } else {
            Ok(Self(raw))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

// Only fixed GitHub hosts are allowed, including GitHub's release CDN redirects.
fn split_url(url: &str) -> Result<(&str, &str), String> {
    let tail = url
        .strip_prefix("https://")
        .ok_or("Update URL must use HTTPS.")?;
    if !url.is_ascii() || url.bytes().any(|c| c <= b' ' || c == b'\\' || c == b'#') {
        return Err("Invalid update URL.".into());
    }
    let slash = tail.find('/').ok_or("Invalid update URL.")?;
    let (host, path) = tail.split_at(slash);
    if ![
        "api.github.com",
        "github.com",
        "release-assets.githubusercontent.com",
        "objects.githubusercontent.com",
        "github-releases.githubusercontent.com",
    ]
    .iter()
    .any(|allowed| host.eq_ignore_ascii_case(allowed))
    {
        return Err("Update URL points outside GitHub's release service.".into());
    }
    Ok((host, path))
}

pub struct Response {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

pub fn get(url: &str) -> Result<Response, String> {
    let agent = wide("Darkwolf-Updater/0.1");
    let session = Handle::new(
        unsafe {
            WinHttpOpen(
                agent.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                WINHTTP_FLAG_SECURE_DEFAULTS,
            )
        },
        "Open HTTPS session",
    )?;
    if unsafe { WinHttpSetTimeouts(session.0, 15000, 15000, 30000, 60000) } == 0 {
        return Err(error("Set HTTPS timeouts"));
    }
    let mut current = url.to_owned();
    for _ in 0..6 {
        let (host, path) = split_url(&current)?;
        let connection = Handle::new(
            unsafe { WinHttpConnect(session.0, wide(host).as_ptr(), 443, 0) },
            "Connect to GitHub",
        )?;
        let request = Handle::new(
            unsafe {
                WinHttpOpenRequest(
                    connection.0,
                    wide("GET").as_ptr(),
                    wide(path).as_ptr(),
                    null(),
                    null(),
                    null(),
                    WINHTTP_FLAG_SECURE,
                )
            },
            "Open HTTPS request",
        )?;
        let never = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        if unsafe {
            WinHttpSetOption(
                request.0,
                WINHTTP_OPTION_REDIRECT_POLICY,
                (&never as *const u32).cast(),
                std::mem::size_of_val(&never) as u32,
            )
        } == 0
        {
            return Err(error("Disable automatic redirects"));
        }
        let headers = if host.eq_ignore_ascii_case("api.github.com") {
            wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n")
        } else {
            wide("")
        };
        if unsafe { WinHttpSendRequest(request.0, headers.as_ptr(), u32::MAX, null(), 0, 0, 0) }
            == 0
            || unsafe { WinHttpReceiveResponse(request.0, null_mut()) } == 0
        {
            return Err(error("Request GitHub release"));
        }
        let mut status = 0u32;
        let mut size = std::mem::size_of_val(&status) as u32;
        if unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut size,
                null_mut(),
            )
        } == 0
        {
            return Err(error("Read HTTPS status"));
        }
        if status == 200 {
            return Ok(Response {
                request,
                _connection: connection,
                _session: session,
            });
        }
        if !(300..400).contains(&status) {
            return Err(format!("GitHub returned HTTP {status}."));
        }
        let mut bytes = 0u32;
        unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                null_mut(),
                &mut bytes,
                null_mut(),
            );
        }
        if bytes == 0 || bytes > 65536 || bytes & 1 != 0 {
            return Err("Invalid GitHub redirect.".into());
        }
        let mut buffer = vec![0u16; (bytes / 2 + 1) as usize];
        if unsafe {
            WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_LOCATION,
                null(),
                buffer.as_mut_ptr().cast(),
                &mut bytes,
                null_mut(),
            )
        } == 0
        {
            return Err(error("Read GitHub redirect"));
        }
        let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        current = String::from_utf16(&buffer[..end]).map_err(|_| "Invalid GitHub redirect.")?;
        split_url(&current)?;
    }
    Err("Too many GitHub redirects.".into())
}

impl Read for Response {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let mut read = 0;
        let size = buffer.len().min(u32::MAX as usize) as u32;
        if unsafe { WinHttpReadData(self.request.0, buffer.as_mut_ptr().cast(), size, &mut read) }
            == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(read as usize)
    }
}

pub fn sha256(mut source: impl Read) -> Result<String, String> {
    struct Hash {
        algorithm: BCRYPT_ALG_HANDLE,
        hash: BCRYPT_HASH_HANDLE,
    }
    impl Drop for Hash {
        fn drop(&mut self) {
            unsafe {
                if !self.hash.is_null() {
                    BCryptDestroyHash(self.hash);
                }
                if !self.algorithm.is_null() {
                    BCryptCloseAlgorithmProvider(self.algorithm, 0);
                }
            }
        }
    }
    let mut state = Hash {
        algorithm: null_mut(),
        hash: null_mut(),
    };
    if unsafe {
        BCryptOpenAlgorithmProvider(&mut state.algorithm, BCRYPT_SHA256_ALGORITHM, null(), 0)
    } < 0
        || unsafe {
            BCryptCreateHash(
                state.algorithm,
                &mut state.hash,
                null_mut(),
                0,
                null(),
                0,
                0,
            )
        } < 0
    {
        return Err("Cannot initialize Windows SHA-256.".into());
    }
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = source
            .read(&mut buffer)
            .map_err(|e| format!("Cannot read installer: {e}"))?;
        if count == 0 {
            break;
        }
        if unsafe { BCryptHashData(state.hash, buffer.as_ptr(), count as u32, 0) } < 0 {
            return Err("Cannot hash installer.".into());
        }
    }
    let mut digest = [0u8; 32];
    if unsafe { BCryptFinishHash(state.hash, digest.as_mut_ptr(), digest.len() as u32, 0) } < 0 {
        return Err("Cannot finish SHA-256.".into());
    }
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricts_redirect_hosts_and_scheme() {
        assert!(split_url("https://release-assets.githubusercontent.com/a?token=1").is_ok());
        for url in [
            "http://github.com/a",
            "https://github.com.evil.test/a",
            "https://github.com@evil.test/a",
            "https://github.com:443/a",
            "https://github.com/\\evil",
            "https://github.com/a#x",
        ] {
            assert!(split_url(url).is_err(), "{url}");
        }
    }
    #[test]
    fn hashes_known_value() {
        assert_eq!(
            sha256(&b"abc"[..]).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
