use crate::{random_id, Result};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, Zeroizing};

// The whole record is protected with user-scoped Windows DPAPI. Never derive
// Debug for records containing tokens.
#[derive(Serialize, Deserialize)]
pub struct Vault {
    pub host_id: String,
    pub active_id: Option<String>,
    pub accounts: Vec<Record>,
}
impl Vault {
    pub fn active(&self) -> Option<&Record> {
        let id = self.active_id.as_ref()?;
        self.accounts
            .iter()
            .find(|a| a.client_id.as_ref() == Some(id))
    }
    pub fn active_mut(&mut self) -> Option<&mut Record> {
        let id = self.active_id.as_ref()?;
        self.accounts
            .iter_mut()
            .find(|a| a.client_id.as_ref() == Some(id))
    }
    pub fn insert(&mut self, record: Record, add: bool) -> Result<()> {
        let id = record.client_id.clone().ok_or("No registered client ID.")?;
        if let Some(existing) = self
            .accounts
            .iter_mut()
            .find(|a| a.client_id.as_ref() == Some(&id))
        {
            if add {
                return Err("This registration is already saved.");
            }
            *existing = record;
        } else {
            self.accounts.push(record);
        }
        self.active_id = Some(id);
        Ok(())
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    pub client_id: Option<String>,
    pub subject: Option<String>,
    pub email: Option<String>,
    pub credentials: Option<Credentials>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Credentials {
    pub access_token: String,
    pub refresh_token: String,
    pub id_token: String,
    pub nonce: String,
    pub expires_at: u64,
    pub scopes: String,
}
impl Drop for Credentials {
    fn drop(&mut self) {
        self.access_token.zeroize();
        self.refresh_token.zeroize();
        self.id_token.zeroize();
        self.nonce.zeroize();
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
            file: dir.join("chatgpt-account.dpapi"),
            lock: dir.join("chatgpt-account.lock"),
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
    pub fn load(&self) -> Result<Option<Vault>> {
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
    pub fn save(&self, record: &Vault) -> Result<()> {
        let clear = Zeroizing::new(
            serde_json::to_vec(record).map_err(|_| "Cannot encode the sign-in record.")?,
        );
        let encrypted = protect(&clear, true)?;
        let tmp = self.file.with_extension(format!("{}.tmp", random_id()?));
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
    // DPAPI allocates `out.pbData` using LocalAlloc, released immediately below.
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
        let bytes = slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        bytes
    };
    Ok(result)
}

#[cfg(not(windows))]
fn protect(_: &[u8], _: bool) -> Result<Vec<u8>> {
    Err("ChatGPT sign-in requires Windows credential protection.")
}

#[cfg(test)]
mod vault_tests {
    use super::*;
    #[test]
    fn registrations_remain_separate_when_adding_and_signing_out() {
        let mut vault = crate::auth::new_vault().unwrap();
        let make = |id: &str| {
            let mut r = crate::auth::new_record();
            r.client_id = Some(id.into());
            r.subject = Some(format!("subject-{id}"));
            r.email = Some("same@example.com".into());
            r.credentials = Some(Credentials {
                access_token: format!("access-{id}"),
                refresh_token: format!("refresh-{id}"),
                id_token: format!("id-{id}"),
                nonce: "nonce".into(),
                expires_at: 100,
                scopes: "scope".into(),
            });
            r
        };
        vault.insert(make("one"), true).unwrap();
        vault.insert(make("two"), true).unwrap();
        assert!(vault.insert(make("one"), true).is_err());
        assert_eq!(vault.active_id.as_deref(), Some("two"));
        vault.active_mut().unwrap().credentials = None;
        assert!(vault.active().unwrap().credentials.is_none());
        vault.active_id = Some("one".into());
        assert_eq!(
            vault
                .active()
                .unwrap()
                .credentials
                .as_ref()
                .unwrap()
                .access_token,
            "access-one"
        );
        assert_eq!(vault.accounts.len(), 2);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_round_trip_and_exclusive_lock() {
        let dir = std::env::temp_dir().join(format!("darkwolf-auth-test-{}", random_id().unwrap()));
        fs::create_dir(&dir).unwrap();
        let store = Store::new(&dir).unwrap();
        let lock = store.lock().unwrap();
        assert!(store.lock().is_err());
        let mut vault = crate::auth::new_vault().unwrap();
        let mut record = crate::auth::new_record();
        record.client_id = Some("client-one".into());
        record.credentials = Some(Credentials {
            access_token: "test-access-secret".into(),
            refresh_token: "test-refresh-secret".into(),
            id_token: "test-id-secret".into(),
            nonce: "test-nonce".into(),
            expires_at: 123,
            scopes: "test".into(),
        });
        vault.insert(record, true).unwrap();
        store.save(&vault).unwrap();
        let ciphertext = fs::read(&store.file).unwrap();
        assert!(!ciphertext
            .windows(b"test-access-secret".len())
            .any(|w| w == b"test-access-secret"));
        let restored = store.load().unwrap().unwrap();
        assert_eq!(
            restored
                .active()
                .unwrap()
                .credentials
                .as_ref()
                .unwrap()
                .access_token,
            "test-access-secret"
        );
        store.save(&vault).unwrap();
        drop(lock);
        fs::remove_dir_all(dir).unwrap();
    }
}
