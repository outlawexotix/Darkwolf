use crate::{random_bytes, Result};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, Zeroizing};

// All fields are protected at rest with user-scoped DPAPI. Never derive Debug.
#[derive(Serialize, Deserialize)]
pub struct Record {
    pub session_id: String,
    pub project_id: String,
    pub client_id: String,
    pub client_secret: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at: u64,
}
impl Drop for Record {
    fn drop(&mut self) {
        self.client_secret.zeroize();
        self.access_token.zeroize();
        self.refresh_token.zeroize();
    }
}

pub struct Store {
    file: PathBuf,
    lock: PathBuf,
}
impl Store {
    pub fn new(dir: &Path) -> Result<Self> {
        if !dir.is_absolute() {
            return Err("State directory must be absolute.");
        }
        fs::create_dir_all(dir).map_err(|_| "Cannot create the sign-in directory.")?;
        Ok(Self {
            file: dir.join("google-account.dpapi"),
            lock: dir.join("google-account.lock"),
        })
    }
    pub fn lock(&self) -> Result<File> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.lock)
            .map_err(|_| "Cannot open the sign-in lock.")?;
        file.try_lock_exclusive()
            .map_err(|_| "Another sign-in operation is in progress.")?;
        Ok(file)
    }
    pub fn load(&self) -> Result<Option<Record>> {
        if !self.file.exists() {
            return Ok(None);
        }
        let bytes = fs::read(&self.file).map_err(|_| "Cannot read the sign-in record.")?;
        if bytes.len() > 1024 * 1024 {
            return Err("Invalid sign-in record.");
        }
        let clear = Zeroizing::new(protect(&bytes, false)?);
        serde_json::from_slice(&clear)
            .map(Some)
            .map_err(|_| "Invalid sign-in record.")
    }
    pub fn save(&self, record: &Record) -> Result<()> {
        let clear = Zeroizing::new(
            serde_json::to_vec(record).map_err(|_| "Cannot encode the sign-in record.")?,
        );
        let encrypted = protect(&clear, true)?;
        let tmp = self.file.with_extension(format!("{}.tmp", hex_id()?));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| "Cannot create the sign-in record.")?;
        let result = (|| {
            file.write_all(&encrypted)
                .and_then(|_| file.sync_all())
                .map_err(|_| "Cannot write the sign-in record.")?;
            drop(file);
            fs::rename(&tmp, &self.file).map_err(|_| "Cannot replace the sign-in record.")
        })();
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result
    }
    pub fn clear(&self) -> Result<()> {
        match fs::remove_file(&self.file) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err("Cannot remove the sign-in record."),
        }
    }
}
pub fn hex_id() -> Result<String> {
    Ok(random_bytes(16)?
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(windows)]
fn protect(input: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    use std::{
        ptr::{null, null_mut},
        slice,
    };
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        },
    };
    let size = u32::try_from(input.len()).map_err(|_| "Invalid sign-in record.")?;
    let data = CRYPT_INTEGER_BLOB {
        cbData: size,
        pbData: input.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &data,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &data,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        }
    };
    if ok == 0 || out.pbData.is_null() {
        return Err("Windows could not protect the sign-in record.");
    }
    let result = unsafe {
        let data = slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let bytes = data.to_vec();
        if !encrypt {
            data.zeroize();
        }
        LocalFree(out.pbData.cast());
        bytes
    };
    Ok(result)
}
#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>> {
    Err("Google sign-in requires Windows credential protection.")
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    #[test]
    fn encrypted_round_trip_and_lock() {
        let dir = std::env::temp_dir().join(format!("darkwolf-google-test-{}", hex_id().unwrap()));
        fs::create_dir(&dir).unwrap();
        let store = Store::new(&dir).unwrap();
        let lock = store.lock().unwrap();
        assert!(store.lock().is_err());
        let record = Record {
            session_id: hex_id().unwrap(),
            project_id: "sample-project".into(),
            client_id: "test".into(),
            client_secret: "secret".into(),
            access_token: "test-access-token".into(),
            refresh_token: "test-refresh-token".into(),
            expires_at: 42,
        };
        store.save(&record).unwrap();
        let bytes = fs::read(&store.file).unwrap();
        assert!(!bytes.windows(17).any(|w| w == b"test-access-token"));
        assert_eq!(
            store.load().unwrap().unwrap().access_token,
            "test-access-token"
        );
        store.save(&record).unwrap();
        store.clear().unwrap();
        assert!(store.load().unwrap().is_none());
        drop(lock);
        fs::remove_dir_all(dir).unwrap();
    }
}
