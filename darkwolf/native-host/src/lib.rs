use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{self, ErrorKind, Read, Write};

pub const ORIGIN: &str = "chrome-extension://hdgmomieeijnpappmdilcefjojmhkmnp/";
pub const MAX_FRAME: usize = 4096;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
enum Request {
    Ping { version: u8, nonce: String },
    Status { version: u8, nonce: String },
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, message)
}

/// Native messaging uses a four-byte native-endian length followed by UTF-8 JSON.
pub fn read_frame(reader: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut header = [0u8; 4];
    match reader.read_exact(&mut header[..1]) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::UnexpectedEof => return Ok(None),
        Err(error) => return Err(error),
    }
    reader.read_exact(&mut header[1..])?;
    let length = u32::from_ne_bytes(header) as usize;
    if length == 0 || length > MAX_FRAME {
        return Err(invalid("invalid frame length"));
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    Ok(Some(body))
}

pub fn response(body: &[u8]) -> io::Result<Value> {
    if body.is_empty() || body.len() > MAX_FRAME {
        return Err(invalid("invalid message size"));
    }
    let request: Request = serde_json::from_slice(body).map_err(|_| invalid("invalid request"))?;
    let (version, nonce, is_ping) = match request {
        Request::Ping { version, nonce } => (version, nonce, true),
        Request::Status { version, nonce } => (version, nonce, false),
    };
    if version != 1
        || nonce.is_empty()
        || nonce.len() > 64
        || !nonce
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err(invalid("invalid version or nonce"));
    }
    if is_ping {
        Ok(json!({"version": 1, "op": "pong", "nonce": nonce}))
    } else {
        Ok(json!({"version": 1, "op": "status", "nonce": nonce,
            "host": "darkwolf-native-probe", "capabilities": ["ping", "status"]}))
    }
}

pub fn write_frame(writer: &mut impl Write, value: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(value).map_err(|_| invalid("invalid response"))?;
    if body.is_empty() || body.len() > MAX_FRAME {
        return Err(invalid("invalid response size"));
    }
    writer.write_all(&(body.len() as u32).to_ne_bytes())?;
    writer.write_all(&body)?;
    writer.flush()
}

/// Chromium supplies the extension origin first and a window handle on Windows.
pub fn valid_arguments(args: &[String]) -> bool {
    if args.first().map(String::as_str) != Some(ORIGIN) {
        return false;
    }
    match &args[1..] {
        [] => true,
        [arg] => arg.strip_prefix("--parent-window=").is_some_and(|value| {
            !value.is_empty() && value.len() <= 20 && value.bytes().all(|c| c.is_ascii_digit())
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn ping_and_status_are_scoped() {
        let ping = response(br#"{"version":1,"op":"ping","nonce":"a-1"}"#).unwrap();
        assert_eq!(ping, json!({"version":1,"op":"pong","nonce":"a-1"}));
        let status = response(br#"{"version":1,"op":"status","nonce":"a-1"}"#).unwrap();
        assert_eq!(status["capabilities"], json!(["ping", "status"]));
    }

    #[test]
    fn rejects_malformed_unknown_and_oversized_requests() {
        for body in [
            r#"{"version":1,"op":"shell","nonce":"a"}"#,
            r#"{"version":1,"op":"ping","nonce":"a","path":"x"}"#,
            r#"{"version":1,"op":"ping","nonce":"a","nonce":"b"}"#,
            r#"{"version":2,"op":"ping","nonce":"a"}"#,
            r#"{"version":1,"op":"ping","nonce":""}"#,
            r#"{"version":1,"op":"ping","nonce":"with space"}"#,
            "not json",
        ] {
            assert!(response(body.as_bytes()).is_err(), "{body}");
        }
        assert!(response(&vec![b'x'; MAX_FRAME + 1]).is_err());
    }

    #[test]
    fn framing_handles_multiple_messages_and_eof() {
        let mut bytes = Vec::new();
        let value = json!({"version":1,"op":"ping","nonce":"a"});
        write_frame(&mut bytes, &value).unwrap();
        write_frame(&mut bytes, &value).unwrap();
        let mut reader = Cursor::new(bytes);
        for _ in 0..2 {
            assert_eq!(
                serde_json::from_slice::<Value>(&read_frame(&mut reader).unwrap().unwrap())
                    .unwrap(),
                value
            );
        }
        assert!(read_frame(&mut reader).unwrap().is_none());
    }

    #[test]
    fn framing_rejects_invalid_lengths_and_truncation() {
        for length in [0u32, (MAX_FRAME + 1) as u32, u32::MAX] {
            assert!(read_frame(&mut Cursor::new(length.to_ne_bytes())).is_err());
        }
        assert!(read_frame(&mut Cursor::new([1, 0])).is_err());
        let mut truncated = 3u32.to_ne_bytes().to_vec();
        truncated.push(b'{');
        assert!(read_frame(&mut Cursor::new(truncated)).is_err());
    }

    #[test]
    fn origin_must_match_exactly() {
        assert!(valid_arguments(&[ORIGIN.into()]));
        assert!(valid_arguments(&[
            ORIGIN.into(),
            "--parent-window=0".into()
        ]));
        assert!(!valid_arguments(&[]));
        assert!(!valid_arguments(&["chrome-extension://other/".into()]));
        assert!(!valid_arguments(&[
            ORIGIN.into(),
            "--parent-window=bad".into()
        ]));
        assert!(!valid_arguments(&[ORIGIN.into(), "--anything".into()]));
    }
}
