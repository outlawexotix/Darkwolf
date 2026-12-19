use serde_json::{json, Value};
use std::{
    fs,
    io::{BufRead, BufReader},
    process::{Command, Stdio},
};
use url::Url;

#[test]
fn signed_out_and_cancelled_login_do_not_create_credentials() {
    let path = std::env::temp_dir().join(format!("darkwolf-google-cli-{}", rand::random::<u64>()));
    fs::create_dir(&path).unwrap();
    let config = path.join("client.json");
    fs::write(
        &config,
        serde_json::to_vec(&json!({"installed": {
            "project_id":"sample-project", "client_id":"123-test.apps.googleusercontent.com",
            "client_secret":"test-secret", "auth_uri":"https://accounts.google.com/o/oauth2/auth",
            "token_uri":"https://oauth2.googleapis.com/token"
        }}))
        .unwrap(),
    )
    .unwrap();
    let exe = env!("CARGO_BIN_EXE_darkwolf-google-auth");
    let run = |operation: &str| {
        let output = Command::new(exe)
            .args([operation, "--state-dir"])
            .arg(&path)
            .output()
            .unwrap();
        let result: Value = serde_json::from_slice(&output.stdout).unwrap();
        (output.status.success(), result)
    };
    assert_eq!(run("status").1["state"], "signed_out");
    assert!(!run("token").0);
    let mut login = Command::new(exe)
        .args(["login", "--state-dir"])
        .arg(&path)
        .arg("--client-config")
        .arg(&config)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(login.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let response: Value = serde_json::from_str(&line).unwrap();
    let url = Url::parse(response["authorization_url"].as_str().unwrap()).unwrap();
    assert_eq!(url.host_str(), Some("accounts.google.com"));
    assert!(!url.as_str().contains("test-secret"));
    login.kill().unwrap();
    login.wait().unwrap();
    assert_eq!(run("status").1["state"], "signed_out");
    assert_eq!(run("logout").1["revoked"], true);
    fs::remove_dir_all(path).unwrap();
}
