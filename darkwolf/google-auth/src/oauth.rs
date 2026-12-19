use crate::{random_bytes, store::Record, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::Path,
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;
use zeroize::Zeroize;

const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN: &str = "https://oauth2.googleapis.com/token";
const REVOKE: &str = "https://oauth2.googleapis.com/revoke";
const SCOPE: &str = "https://www.googleapis.com/auth/generative-language.retriever";

#[derive(Deserialize)]
struct Download {
    installed: Config,
}
#[derive(Deserialize)]
pub struct Config {
    project_id: String,
    client_id: String,
    client_secret: String,
    auth_uri: String,
    token_uri: String,
}
impl Drop for Config {
    fn drop(&mut self) {
        self.client_secret.zeroize();
    }
}

fn valid_project(s: &str) -> bool {
    (6..=30).contains(&s.len())
        && s.as_bytes()[0].is_ascii_lowercase()
        && s.as_bytes()[s.len() - 1].is_ascii_alphanumeric()
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
impl Config {
    pub fn read(path: &Path) -> Result<Self> {
        if !path.is_absolute() {
            return Err("Client configuration path must be absolute.");
        }
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|f| f.take(65537).read_to_end(&mut bytes))
            .map_err(|_| "Cannot read the Google desktop client configuration.")?;
        if bytes.len() > 65536 {
            bytes.zeroize();
            return Err("Invalid Google desktop client configuration.");
        }
        let parsed = serde_json::from_slice::<Download>(&bytes);
        bytes.zeroize();
        let config = parsed
            .map_err(|_| "Invalid Google desktop client configuration.")?
            .installed;
        let client_prefix = config.client_id.strip_suffix(".apps.googleusercontent.com");
        if !valid_project(&config.project_id)
            || !client_prefix.is_some_and(|s| {
                !s.is_empty()
                    && s.len() <= 200
                    && s.bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            })
            || config.client_secret.is_empty()
            || config.client_secret.len() > 1024
            || !matches!(
                config.auth_uri.as_str(),
                "https://accounts.google.com/o/oauth2/auth" | AUTHORIZE
            )
            || config.token_uri != TOKEN
        {
            return Err("Invalid Google desktop client configuration.");
        }
        Ok(config)
    }
}
fn client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| "Cannot initialize secure networking.")
}
fn now() -> Result<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .map_err(|_| "Invalid system clock.")
}
fn secret() -> Result<String> {
    Ok(URL_SAFE_NO_PAD.encode(random_bytes(32)?))
}
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    refresh_token: Option<String>,
    expires_in: u64,
    token_type: String,
    scope: Option<String>,
}
fn exchange(fields: &[(&str, &str)]) -> Result<Token> {
    let response = client()?
        .post(TOKEN)
        .form(fields)
        .send()
        .map_err(|_| "Google token exchange failed.")?;
    if !response.status().is_success() {
        return Err("Google token exchange was denied. Sign in again.");
    }
    let token: Token = response
        .json()
        .map_err(|_| "Invalid Google token response.")?;
    if token.access_token.is_empty()
        || !token.token_type.eq_ignore_ascii_case("bearer")
        || token.expires_in == 0
        || token
            .scope
            .as_ref()
            .is_some_and(|s| !s.split_whitespace().any(|v| v == SCOPE))
    {
        return Err("Google did not grant the required Gemini permission.");
    }
    Ok(token)
}

// Reject duplicate parameters and validate state before handling either codes or errors.
fn callback(target: &str, expected: &str) -> Result<Option<String>> {
    if !target.starts_with("/?") {
        return Err("Invalid Google callback.");
    }
    let url =
        Url::parse(&format!("http://127.0.0.1{target}")).map_err(|_| "Invalid Google callback.")?;
    if url.path() != "/" {
        return Err("Invalid Google callback.");
    }
    let mut params = std::collections::HashMap::new();
    for (key, value) in url.query_pairs() {
        if params
            .insert(key.into_owned(), value.into_owned())
            .is_some()
        {
            return Err("Invalid Google callback.");
        }
    }
    if params.get("state").map(String::as_str) != Some(expected) {
        return Err("Invalid Google callback state.");
    }
    if params.contains_key("error") {
        return Err("Google sign-in was declined.");
    }
    Ok(params.remove("code").filter(|s| !s.is_empty()))
}
fn reply(stream: &mut TcpStream, success: bool) {
    let body = if success {
        "Sign-in completed. You can close this tab."
    } else {
        "Sign-in failed. Return to Darkwolf."
    };
    let status = if success { "200 OK" } else { "400 Bad Request" };
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len());
}

pub struct Attempt {
    listener: TcpListener,
    redirect: String,
    state: String,
    verifier: String,
    pub url: String,
}
impl Drop for Attempt {
    fn drop(&mut self) {
        self.state.zeroize();
        self.verifier.zeroize();
    }
}
impl Attempt {
    pub fn start(config: &Config) -> Result<Self> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|_| "Cannot start the Google callback.")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Cannot configure the Google callback.")?;
        let redirect = format!(
            "http://{}/",
            listener
                .local_addr()
                .map_err(|_| "Cannot locate callback.")?
        );
        let state = secret()?;
        let verifier = secret()?;
        let mut url = Url::parse(AUTHORIZE).map_err(|_| "Invalid Google endpoint.")?;
        url.query_pairs_mut().extend_pairs([
            ("client_id", config.client_id.as_str()),
            ("redirect_uri", redirect.as_str()),
            ("response_type", "code"),
            ("scope", SCOPE),
            ("state", state.as_str()),
            ("access_type", "offline"),
            ("prompt", "consent"),
            ("code_challenge_method", "S256"),
            ("code_challenge", challenge(&verifier).as_str()),
        ]);
        Ok(Self {
            listener,
            redirect,
            state,
            verifier,
            url: url.into(),
        })
    }
    pub fn finish(self, config: Config, store: &crate::store::Store) -> Result<Record> {
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            if Instant::now() >= deadline {
                return Err("Google sign-in timed out.");
            }
            match self.listener.accept() {
                Ok((mut stream, peer)) if peer.ip().is_loopback() => {
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                    let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                    let mut line = String::new();
                    let n = BufReader::new((&stream).take(16385))
                        .read_line(&mut line)
                        .unwrap_or(0);
                    let mut parts = line.split_whitespace();
                    if n == 0 || n > 16384 || parts.next() != Some("GET") {
                        reply(&mut stream, false);
                        continue;
                    }
                    let target = parts.next().unwrap_or("");
                    let code = match callback(target, &self.state) {
                        Ok(Some(code)) => code,
                        Err("Google sign-in was declined.") => {
                            reply(&mut stream, false);
                            return Err("Google sign-in was declined.");
                        }
                        _ => {
                            reply(&mut stream, false);
                            continue;
                        }
                    };
                    let result = (|| {
                        let token = exchange(&[
                            ("grant_type", "authorization_code"),
                            ("client_id", &config.client_id),
                            ("client_secret", &config.client_secret),
                            ("code", &code),
                            ("code_verifier", &self.verifier),
                            ("redirect_uri", &self.redirect),
                        ])?;
                        let refresh_token = token
                            .refresh_token
                            .filter(|s| !s.is_empty())
                            .ok_or("No Google refresh token was returned.")?;
                        let record = Record {
                            session_id: crate::store::hex_id()?,
                            project_id: config.project_id.clone(),
                            client_id: config.client_id.clone(),
                            client_secret: config.client_secret.clone(),
                            access_token: token.access_token,
                            refresh_token,
                            expires_at: now()?.saturating_add(token.expires_in),
                        };
                        store.save(&record)?;
                        Ok(record)
                    })();
                    reply(&mut stream, result.is_ok());
                    return result;
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100))
                }
                Err(_) => return Err("Google callback failed."),
            }
        }
    }
}

pub fn refresh(record: &mut Record) -> Result<bool> {
    if record.expires_at > now()?.saturating_add(60) {
        return Ok(false);
    }
    let token = exchange(&[
        ("grant_type", "refresh_token"),
        ("client_id", &record.client_id),
        ("client_secret", &record.client_secret),
        ("refresh_token", &record.refresh_token),
    ])?;
    record.access_token.zeroize();
    record.access_token = token.access_token;
    if let Some(refresh_token) = token.refresh_token.filter(|s| !s.is_empty()) {
        record.refresh_token.zeroize();
        record.refresh_token = refresh_token;
    }
    record.expires_at = now()?.saturating_add(token.expires_in);
    Ok(true)
}
pub fn revoke(record: &Record) -> bool {
    client()
        .and_then(|c| {
            c.post(REVOKE)
                .form(&[("token", &record.refresh_token)])
                .send()
                .map_err(|_| "Google revocation failed.")
        })
        .is_ok_and(|r| r.status().is_success())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            project_id: "sample-project".into(),
            client_id: "123-test.apps.googleusercontent.com".into(),
            client_secret: "test-secret".into(),
            auth_uri: AUTHORIZE.into(),
            token_uri: TOKEN.into(),
        }
    }

    #[test]
    fn authorization_uses_pkce_and_loopback() {
        let attempt = Attempt::start(&config()).unwrap();
        let url = Url::parse(&attempt.url).unwrap();
        assert_eq!(
            url.origin().ascii_serialization(),
            "https://accounts.google.com"
        );
        let pairs: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(pairs["code_challenge_method"], "S256");
        assert_eq!(pairs["code_challenge"], challenge(&attempt.verifier));
        assert_eq!(pairs["state"], attempt.state);
        assert_eq!(pairs["redirect_uri"], attempt.redirect);
        assert!(attempt.redirect.starts_with("http://127.0.0.1:"));
        assert_eq!(pairs["scope"], SCOPE);
        assert!(!attempt.url.contains("test-secret"));
    }

    #[test]
    fn callbacks_reject_wrong_state_and_duplicates() {
        assert_eq!(
            callback("/?code=ok&state=expected", "expected")
                .unwrap()
                .as_deref(),
            Some("ok")
        );
        assert!(callback("/?code=ok&state=other", "expected").is_err());
        assert!(callback("/?code=a&code=b&state=expected", "expected").is_err());
        assert!(callback("/?error=access_denied&state=expected", "expected").is_err());
        assert!(callback("/other?code=ok&state=expected", "expected").is_err());
    }

    #[test]
    fn project_ids_cannot_inject_headers_or_paths() {
        assert!(valid_project("sample-project"));
        for project in [
            "abc",
            "sample\r\nx-injected: 1",
            "../project",
            "Sample-project",
            "sample-",
        ] {
            assert!(!valid_project(project));
        }
    }

    #[test]
    fn downloaded_config_cannot_change_endpoints() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("darkwolf-google-config-{}.json", secret().unwrap()));
        let value = serde_json::json!({"installed": { "project_id":"sample-project",
            "client_id":"123-test.apps.googleusercontent.com", "client_secret":"test-secret",
            "auth_uri":"https://accounts.google.com/o/oauth2/auth", "token_uri":TOKEN }});
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(Config::read(&path).is_ok());
        let mut invalid = value;
        invalid["installed"]["token_uri"] = "https://example.com/token".into();
        std::fs::write(&path, serde_json::to_vec(&invalid).unwrap()).unwrap();
        assert!(Config::read(&path).is_err());
        std::fs::remove_file(path).unwrap();
    }
}
