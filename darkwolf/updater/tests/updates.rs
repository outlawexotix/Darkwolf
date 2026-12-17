use darkwolf_updater::{install_arguments, select_update, stage_installer, Update, Version};
use serde_json::{json, Value};
use std::path::Path;

fn release(tag: &str, size: u64, digest: Value) -> Value {
    json!({"tag_name": tag, "draft": false, "assets": [{
        "name": format!("Darkwolf-{}-windows-x64-setup.exe", tag.trim_start_matches('v')),
        "size": size, "state": "uploaded", "digest": digest
    }]})
}

#[test]
fn selects_newest_preview_or_stable_without_downgrading() {
    let digest = format!("sha256:{}", "A".repeat(64));
    let mut draft = release("v9.0.0", 10, json!(digest));
    draft["draft"] = json!(true);
    let releases = json!([
        release("v0.1.2", 12, json!(digest)),
        draft,
        release("v0.1.10", 20, json!(digest)),
        release("v0.2.0-beta", 20, json!(digest))
    ]);
    let bytes = serde_json::to_vec(&releases).unwrap();
    let update = select_update(&bytes, Version(0, 1, 1)).unwrap().unwrap();
    assert_eq!(update.version, Version(0, 1, 10));
    assert_eq!(update.sha256, "a".repeat(64));
    assert!(select_update(&bytes, Version(0, 1, 10)).unwrap().is_none());
    assert!(select_update(&bytes, Version(1, 0, 0)).unwrap().is_none());
}

#[test]
fn rejects_ambiguous_or_unverifiable_assets() {
    for release in [
        release("v1.0.0", 0, json!(null)),
        release("v1.0.0", 1, json!("sha256:123")),
        release(
            "v1.0.0",
            1_500_000_001,
            json!(format!("sha256:{}", "0".repeat(64))),
        ),
    ] {
        assert!(select_update(&serde_json::to_vec(&[release]).unwrap(), Version(0, 1, 0)).is_err());
    }
    let mut duplicate = release("v1.0.0", 1, json!(format!("sha256:{}", "0".repeat(64))));
    let asset = duplicate["assets"][0].clone();
    duplicate["assets"].as_array_mut().unwrap().push(asset);
    assert!(select_update(&serde_json::to_vec(&[duplicate]).unwrap(), Version(0, 1, 0)).is_err());
    for tag in ["v01.0.0", "1.0.0", "v1.0.0/evil", "v1.0", "v1.0.0-beta"] {
        assert!(select_update(
            &serde_json::to_vec(&[release(tag, 1, json!(null))]).unwrap(),
            Version(0, 0, 0)
        )
        .is_err());
    }
}

#[test]
fn installer_arguments_keep_the_install_directory_as_one_argument() {
    let args = install_arguments(Path::new("D:/My Darkwolf"));
    assert_eq!(args.len(), 2);
    assert_eq!(args[0], "/SP-");
    assert_eq!(args[1], "/DIR=D:/My Darkwolf");
}

#[cfg(windows)]
#[test]
fn staging_verifies_bytes_and_removes_only_its_own_partial_files() {
    let dir = std::env::temp_dir().join(format!(
        "darkwolf-update-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let update = Update {
        version: Version(1, 0, 0),
        size: 3,
        sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
    };
    let file = dir.join("installer.exe");
    stage_installer(&b"abc"[..], &update, &file, |_| {}).unwrap();
    assert!(stage_installer(&b"abc"[..], &update, &file, |_| {}).is_err());
    assert_eq!(std::fs::read(&file).unwrap(), b"abc");
    for (name, data) in [
        ("short", &b"ab"[..]),
        ("long", &b"abcd"[..]),
        ("bad-hash", &b"xyz"[..]),
    ] {
        let path = dir.join(name);
        assert!(stage_installer(data, &update, &path, |_| {}).is_err());
        assert!(!path.exists());
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[cfg(windows)]
#[test]
#[ignore = "downloads the current public installer from GitHub"]
fn live_public_release_download() {
    use darkwolf_updater::{windows, RELEASES_API};
    use std::io::Read;
    let mut json = Vec::new();
    windows::get(RELEASES_API)
        .unwrap()
        .take(2 * 1024 * 1024 + 1)
        .read_to_end(&mut json)
        .unwrap();
    assert!(json.len() <= 2 * 1024 * 1024);
    let update = select_update(&json, Version(0, 0, 0)).unwrap().unwrap();
    let dir = std::env::temp_dir().join(format!(
        "darkwolf-live-update-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join(update.filename());
    let result = stage_installer(windows::get(&update.url()).unwrap(), &update, &file, |_| {});
    if result.is_ok() {
        println!("Verified {} ({} bytes)", update.filename(), update.size);
    }
    std::fs::remove_dir_all(dir).unwrap();
    result.unwrap();
}
