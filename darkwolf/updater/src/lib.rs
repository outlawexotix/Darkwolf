//! Release selection and verified installer staging for the Darkwolf preview channel.
use serde::Deserialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const RELEASES_API: &str =
    "https://api.github.com/repos/outlawexotix/Darkwolf/releases?per_page=20";
const MAX_INSTALLER_BYTES: u64 = 1_500_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let mut parts = s.split('.');
        let mut number = || {
            let part = parts.next()?;
            if part.is_empty()
                || (part.len() > 1 && part.starts_with('0'))
                || !part.bytes().all(|c| c.is_ascii_digit())
            {
                return None;
            }
            part.parse::<u32>().ok()
        };
        let result = Self(number()?, number()?, number()?);
        if parts.next().is_some() {
            None
        } else {
            Some(result)
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    state: String,
    digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Update {
    pub version: Version,
    pub size: u64,
    pub sha256: String,
}

impl Update {
    pub fn filename(&self) -> String {
        format!("Darkwolf-{}-windows-x64-setup.exe", self.version)
    }
    pub fn url(&self) -> String {
        format!(
            "https://github.com/outlawexotix/Darkwolf/releases/download/v{}/{}",
            self.version,
            self.filename()
        )
    }
}

pub fn select_update(json: &[u8], installed: Version) -> Result<Option<Update>, String> {
    let releases: Vec<Release> =
        serde_json::from_slice(json).map_err(|_| "Invalid GitHub release response.")?;
    let newest = releases
        .into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| {
            let version = Version::parse(r.tag_name.strip_prefix('v')?)?;
            Some((version, r))
        })
        .max_by_key(|(version, _)| *version);
    let Some((version, release)) = newest else {
        return Err("No compatible Darkwolf releases were found.".into());
    };
    if version <= installed {
        return Ok(None);
    }
    let name = format!("Darkwolf-{version}-windows-x64-setup.exe");
    let mut matches = release
        .assets
        .into_iter()
        .filter(|a| a.name == name && a.state == "uploaded");
    let asset = matches
        .next()
        .ok_or("The release has no Windows x64 installer.")?;
    if matches.next().is_some() || asset.size == 0 || asset.size > MAX_INSTALLER_BYTES {
        return Err("The release installer metadata is invalid.".into());
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .filter(|s| s.len() == 64 && s.bytes().all(|c| c.is_ascii_hexdigit()))
        .ok_or("The release has no valid GitHub SHA-256 digest.")?;
    Ok(Some(Update {
        version,
        size: asset.size,
        sha256: digest.to_ascii_lowercase(),
    }))
}

/// Stream to a newly created file, enforcing the published length. Remove incomplete files.
pub fn stage_installer(
    mut source: impl Read,
    update: &Update,
    destination: &Path,
    mut progress: impl FnMut(u64),
) -> Result<(), String> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(destination)
        .map_err(|e| format!("Cannot create download: {e}"))?;
    let result = (|| -> io::Result<()> {
        let mut total = 0u64;
        let mut buffer = [0u8; 64 * 1024];
        loop {
            let count = source.read(&mut buffer)?;
            if count == 0 {
                break;
            }
            total = total
                .checked_add(count as u64)
                .ok_or_else(|| io::Error::other("Download too large"))?;
            if total > update.size {
                return Err(io::Error::other("Download exceeds published size"));
            }
            file.write_all(&buffer[..count])?;
            progress(total);
        }
        if total != update.size {
            return Err(io::Error::other("Download was incomplete"));
        }
        file.sync_all()
    })();
    drop(file);
    if let Err(e) = result {
        let _ = fs::remove_file(destination);
        return Err(format!("Download failed: {e}"));
    }
    if let Err(e) = verify_installer(destination, update) {
        let _ = fs::remove_file(destination);
        return Err(e);
    }
    Ok(())
}

#[cfg(windows)]
pub fn verify_installer(path: &Path, update: &Update) -> Result<(), String> {
    let file = fs::File::open(path).map_err(|e| format!("Cannot open installer: {e}"))?;
    if file.metadata().map_err(|e| e.to_string())?.len() != update.size {
        return Err("Installer size does not match the release.".into());
    }
    let digest = windows::sha256(file)?;
    if digest != update.sha256 {
        return Err("Installer SHA-256 verification failed.".into());
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn verify_installer(_: &Path, _: &Update) -> Result<(), String> {
    Err("Installer verification requires Windows.".into())
}

pub fn install_arguments(directory: &Path) -> Vec<std::ffi::OsString> {
    let mut dir = std::ffi::OsString::from("/DIR=");
    dir.push(directory);
    vec!["/SP-".into(), dir]
}

pub fn download_path(directory: &Path, update: &Update, nonce: u128) -> PathBuf {
    directory.join(format!("{}-{nonce}.exe", update.version))
}

#[cfg(windows)]
pub mod windows;
