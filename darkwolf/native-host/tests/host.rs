use darkwolf_native_probe::{read_frame, write_frame, MAX_FRAME, ORIGIN};
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn host(origin: &str) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_darkwolf-native-probe"))
        .arg(origin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn executable_exchanges_framed_messages() {
    let mut child = host(ORIGIN);
    let mut input = child.stdin.take().unwrap();
    write_frame(
        &mut input,
        &json!({"version":1,"op":"ping","nonce":"test-1"}),
    )
    .unwrap();
    write_frame(
        &mut input,
        &json!({"version":1,"op":"status","nonce":"test-1"}),
    )
    .unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    let mut bytes = output.stdout.as_slice();
    let pong: Value = serde_json::from_slice(&read_frame(&mut bytes).unwrap().unwrap()).unwrap();
    let status: Value = serde_json::from_slice(&read_frame(&mut bytes).unwrap().unwrap()).unwrap();
    assert_eq!(pong["op"], "pong");
    assert_eq!(pong["nonce"], "test-1");
    assert_eq!(status["host"], "darkwolf-native-probe");
    assert_eq!(status["capabilities"], json!(["ping", "status"]));
    assert!(read_frame(&mut bytes).unwrap().is_none());
}

#[test]
fn executable_rejects_wrong_origin_and_oversized_input() {
    let output = host("chrome-extension://aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/")
        .wait_with_output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());

    let mut child = host(ORIGIN);
    let mut input = child.stdin.take().unwrap();
    input
        .write_all(&((MAX_FRAME + 1) as u32).to_ne_bytes())
        .unwrap();
    drop(input);
    let output = child.wait_with_output().unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
}
