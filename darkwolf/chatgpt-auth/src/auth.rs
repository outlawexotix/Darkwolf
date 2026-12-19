use crate::{
    random_bytes, random_id,
    storage::{Credentials, Record, Store, Vault},
    Result,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use url::Url;

const AUTHORIZE: &str = "https://auth.openai.com/api/accounts/authorize";
const TOKEN: &str = "https://auth.openai.com/api/accounts/oauth/token";
const JWKS: &str = "https://auth.openai.com/.well-known/jwks.json";
const DISCOVERY: &str = "https://auth.openai.com/.well-known/openid-configuration";
const REVOKE: &str = "https://auth.openai.com/api/accounts/oauth/revoke";
const ISSUER: &str = "https://auth.openai.com";
const RESOURCE: &str = "https://api.openai.com/v1";
const SCOPES: &str =
    "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";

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
fn has_scope(scopes: &str, scope: &str) -> bool {
    scopes.split_whitespace().any(|s| s == scope)
}

fn authorization_url(
    host_id: &str,
    record: &Record,
    redirect: &str,
    state: &str,
    nonce: &str,
    verifier: &str,
) -> Result<String> {
    let mut url = Url::parse(AUTHORIZE).map_err(|_| "Invalid authorization endpoint.")?;
    {
        let mut q = url.query_pairs_mut();
        q.append_pair(
            "client_id",
            record
                .client_id
                .as_deref()
                .unwrap_or("dynamic_agent_client"),
        );
        if record.client_id.is_none() {
            q.append_pair("agent_name_hint", "Darkwolf");
        }
        q.append_pair("ext_agent_host_id", host_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", redirect)
            .append_pair("scope", SCOPES)
            .append_pair("resource", RESOURCE)
            .append_pair("state", state)
            .append_pair("nonce", nonce)
            .append_pair("code_challenge_method", "S256")
            .append_pair("code_challenge", &challenge(verifier));
        if let Some(c) = record.credentials.as_ref() {
            q.append_pair("id_token_hint", &c.id_token);
        }
    }
    Ok(url.into())
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    refresh_token: Option<String>,
    id_token: Option<String>,
    token_type: String,
    expires_in: u64,
    scope: Option<String>,
}
fn token_exchange(fields: &[(&str, &str)]) -> Result<TokenResponse> {
    let response = client()?
        .post(TOKEN)
        .form(fields)
        .send()
        .map_err(|_| "Token exchange failed.")?;
    if !response.status().is_success() {
        return Err("Token exchange was denied. Sign in again.");
    }
    let token: TokenResponse = response.json().map_err(|_| "Invalid token response.")?;
    if token.access_token.is_empty()
        || !token.token_type.eq_ignore_ascii_case("bearer")
        || token.expires_in == 0
    {
        return Err("Invalid token response.");
    }
    Ok(token)
}

#[derive(Deserialize)]
struct Claims {
    sub: String,
    email: Option<String>,
    nonce: Option<String>,
    aud: serde_json::Value,
    azp: Option<String>,
}
fn verify_id_token(token: &str, client_id: &str, nonce: &str) -> Result<Claims> {
    let header = decode_header(token).map_err(|_| "Invalid identity token.")?;
    if header.alg != Algorithm::RS256 {
        return Err("Invalid identity token algorithm.");
    }
    let kid = header.kid.ok_or("Identity token has no key ID.")?;
    let response = client()?
        .get(JWKS)
        .send()
        .map_err(|_| "Cannot verify identity token.")?;
    if !response.status().is_success() {
        return Err("Cannot verify identity token.");
    }
    let keys: JwkSet = response.json().map_err(|_| "Invalid identity keys.")?;
    let key = keys.find(&kid).ok_or("Identity signing key not found.")?;
    let key = DecodingKey::from_jwk(key).map_err(|_| "Invalid identity signing key.")?;
    let mut validation = Validation::new(Algorithm::RS256);
    validation.set_issuer(&[ISSUER]);
    validation.set_audience(&[client_id]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    let claims = decode::<Claims>(token, &key, &validation)
        .map_err(|_| "Identity token verification failed.")?
        .claims;
    let multiple_audiences = claims.aud.as_array().is_some_and(|a| a.len() > 1);
    if claims.sub.is_empty()
        || claims.nonce.as_deref() != Some(nonce)
        || claims.azp.as_deref().is_some_and(|azp| azp != client_id)
        || (multiple_audiences && claims.azp.as_deref() != Some(client_id))
    {
        return Err("Identity token does not match this sign-in.");
    }
    Ok(claims)
}

// A callback is accepted only when its state matches this attempt. Reject
// duplicate parameters so that parsing cannot disagree about the chosen value.
fn callback(
    target: &str,
    state: &str,
    existing_client: Option<&str>,
) -> Result<Option<(String, String)>> {
    let url = Url::parse(&format!("http://127.0.0.1{target}")).map_err(|_| "Invalid callback.")?;
    if url.path() != "/auth/callback" || !target.starts_with("/auth/callback?") {
        return Err("Invalid callback.");
    }
    let mut params = HashMap::new();
    for (key, value) in url.query_pairs() {
        if params
            .insert(key.into_owned(), value.into_owned())
            .is_some()
        {
            return Err("Duplicate callback parameter.");
        }
    }
    if params.get("state").map(String::as_str) != Some(state) {
        return Err("Invalid callback state.");
    }
    if params.contains_key("error") {
        return Err("Sign-in was declined or cancelled.");
    }
    let id = match (existing_client, params.get("client_id")) {
        (Some(expected), Some(actual)) if expected != actual => {
            return Err("Sign-in client mismatch.")
        }
        (Some(expected), _) => expected.to_owned(),
        (None, Some(actual)) if !actual.is_empty() && actual != "dynamic_agent_client" => {
            actual.clone()
        }
        _ => return Err("Registration did not return a client ID."),
    };
    let code = params
        .remove("code")
        .filter(|s| !s.is_empty())
        .ok_or("Sign-in returned no code.")?;
    Ok(Some((code, id)))
}

fn reply(stream: &mut TcpStream, success: bool) {
    let body = if success {
        "Sign-in completed. You can close this tab."
    } else {
        "Sign-in failed. Return to Darkwolf and try again."
    };
    let status = if success { "200 OK" } else { "400 Bad Request" };
    let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len());
}

pub struct Attempt {
    listener: TcpListener,
    state: String,
    nonce: String,
    verifier: String,
    redirect: String,
    pub url: String,
}
impl Attempt {
    pub fn start(host_id: &str, record: &Record) -> Result<Self> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|_| "Cannot start the sign-in callback.")?;
        listener
            .set_nonblocking(true)
            .map_err(|_| "Cannot configure the sign-in callback.")?;
        let redirect = format!(
            "http://{}/auth/callback",
            listener
                .local_addr()
                .map_err(|_| "Cannot locate callback.")?
        );
        let state = secret()?;
        let nonce = secret()?;
        let verifier = secret()?;
        let url = authorization_url(host_id, record, &redirect, &state, &nonce, &verifier)?;
        Ok(Self {
            listener,
            state,
            nonce,
            verifier,
            redirect,
            url,
        })
    }
    pub fn finish(
        self,
        store: &Store,
        mut vault: Vault,
        mut record: Record,
        add: bool,
    ) -> Result<Option<String>> {
        let deadline = Instant::now() + Duration::from_secs(300);
        loop {
            if Instant::now() >= deadline {
                return Err("Sign-in timed out.");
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
                    let method = parts.next();
                    let target = parts.next().unwrap_or("");
                    if n == 0 || n > 16384 || method != Some("GET") {
                        reply(&mut stream, false);
                        continue;
                    }
                    let (code, client_id) =
                        match callback(target, &self.state, record.client_id.as_deref()) {
                            Ok(Some(value)) => value,
                            Err("Sign-in was declined or cancelled.") => {
                                reply(&mut stream, false);
                                return Err("Sign-in was declined or cancelled.");
                            }
                            _ => {
                                reply(&mut stream, false);
                                continue;
                            }
                        };
                    let result = (|| {
                        let token = token_exchange(&[
                            ("grant_type", "authorization_code"),
                            ("client_id", &client_id),
                            ("code", &code),
                            ("code_verifier", &self.verifier),
                            ("redirect_uri", &self.redirect),
                            ("resource", RESOURCE),
                        ])?;
                        let scope = token
                            .scope
                            .ok_or("ChatGPT plan permission was not granted.")?;
                        if !has_scope(&scope, "chatgpt.tokens.use.direct")
                            || !has_scope(&scope, "offline_access")
                        {
                            return Err("ChatGPT plan permission was not granted.");
                        }
                        let id_token = token.id_token.ok_or("No identity token was returned.")?;
                        let claims = verify_id_token(&id_token, &client_id, &self.nonce)?;
                        if record
                            .subject
                            .as_deref()
                            .is_some_and(|sub| sub != claims.sub)
                        {
                            return Err(
                                "The signed-in account does not match the saved registration.",
                            );
                        }
                        let refresh_token = token
                            .refresh_token
                            .filter(|s| !s.is_empty())
                            .ok_or("No refresh token was returned.")?;
                        record.client_id = Some(client_id);
                        record.subject = Some(claims.sub);
                        record.email = claims.email;
                        record.credentials = Some(Credentials {
                            access_token: token.access_token,
                            refresh_token,
                            id_token,
                            nonce: self.nonce,
                            expires_at: now()?.saturating_add(token.expires_in),
                            scopes: scope,
                        });
                        let email = record.email.clone();
                        vault.insert(record, add)?;
                        store.save(&vault)?;
                        Ok(email)
                    })();
                    reply(&mut stream, result.is_ok());
                    return result;
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(100))
                }
                Err(_) => return Err("Sign-in callback failed."),
            }
        }
    }
}

pub fn access_token(store: &Store, mut vault: Vault) -> Result<String> {
    let record = vault.active_mut().ok_or("Sign in to ChatGPT first.")?;
    let client_id = record
        .client_id
        .as_deref()
        .ok_or("Sign in to ChatGPT first.")?;
    let c = record
        .credentials
        .as_mut()
        .ok_or("Sign in to ChatGPT first.")?;
    if !has_scope(&c.scopes, "chatgpt.tokens.use.direct") {
        return Err("ChatGPT plan permission was not granted.");
    }
    if c.expires_at <= now()?.saturating_add(60) {
        let token = token_exchange(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", &c.refresh_token),
            ("resource", RESOURCE),
        ])?;
        let refresh = token
            .refresh_token
            .filter(|s| !s.is_empty())
            .ok_or("No replacement refresh token was returned.")?;
        if let Some(scope) = token.scope {
            c.scopes = scope;
        }
        let plan_allowed = has_scope(&c.scopes, "chatgpt.tokens.use.direct");
        // The original verified ID token remains a login hint. The refreshed
        // access token is received only from the pinned HTTPS token endpoint.
        c.access_token = token.access_token;
        c.refresh_token = refresh;
        c.expires_at = now()?.saturating_add(token.expires_in);
        store.save(&vault)?;
        if !plan_allowed {
            return Err("ChatGPT plan permission was revoked.");
        }
    }
    Ok(vault
        .active()
        .unwrap()
        .credentials
        .as_ref()
        .unwrap()
        .access_token
        .clone())
}

pub fn logout(store: &Store, mut vault: Vault) -> Result<bool> {
    let Some(record) = vault.active_mut() else {
        return Ok(true);
    };
    let revoked = match (&record.client_id, &record.credentials) {
        (Some(id), Some(c)) => client()
            .and_then(|client| {
                #[derive(Deserialize)]
                struct Discovery {
                    revocation_endpoint: String,
                }
                let discovery: Discovery = client
                    .get(DISCOVERY)
                    .send()
                    .and_then(|r| r.error_for_status())
                    .and_then(|r| r.json())
                    .map_err(|_| "Cannot discover the revocation endpoint.")?;
                if discovery.revocation_endpoint != REVOKE {
                    return Err("Unexpected revocation endpoint.");
                }
                client
                    .post(discovery.revocation_endpoint)
                    .form(&[
                        ("token", c.refresh_token.as_str()),
                        ("token_type_hint", "refresh_token"),
                        ("client_id", id.as_str()),
                    ])
                    .send()
                    .map_err(|_| "Revocation failed.")
            })
            .map(|r| r.status().is_success())
            .unwrap_or(false),
        _ => true,
    };
    record.credentials = None;
    store.save(&vault)?;
    Ok(revoked)
}

pub fn new_record() -> Record {
    Record {
        client_id: None,
        subject: None,
        email: None,
        credentials: None,
    }
}
pub fn new_vault() -> Result<Vault> {
    Ok(Vault {
        host_id: format!("urn:uuid:{}", random_id()?),
        active_id: None,
        accounts: vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pkce_matches_rfc7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }
    #[test]
    fn callback_rejects_forgery_duplicates_and_client_mismatch() {
        assert!(callback("/auth/callback?state=bad&code=a&client_id=c", "good", None).is_err());
        assert!(callback(
            "/auth/callback?state=good&state=good&code=a&client_id=c",
            "good",
            None
        )
        .is_err());
        assert!(callback(
            "/auth/callback?state=good&code=a&client_id=b",
            "good",
            Some("c")
        )
        .is_err());
        assert!(callback("/auth/callback?state=good&code=a", "good", None).is_err());
        assert_eq!(
            callback("/auth/callback?state=good&code=a&client_id=c", "good", None).unwrap(),
            Some(("a".into(), "c".into()))
        );
        assert_eq!(
            callback("/auth/callback?state=good&code=a", "good", Some("c")).unwrap(),
            Some(("a".into(), "c".into()))
        );
    }
    #[test]
    fn registration_and_scopes_are_explicit() {
        let record = new_record();
        let vault = new_vault().unwrap();
        let url = Url::parse(
            &authorization_url(
                &vault.host_id,
                &record,
                "http://127.0.0.1:123/auth/callback",
                "state",
                "nonce",
                "verifier",
            )
            .unwrap(),
        )
        .unwrap();
        let q: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(q["client_id"], "dynamic_agent_client");
        assert_eq!(q["agent_name_hint"], "Darkwolf");
        assert_eq!(q["ext_agent_host_id"], vault.host_id);
        assert!(has_scope(&q["scope"], "chatgpt.tokens.use.direct"));
        assert!(!has_scope(
            "other_chatgpt.tokens.use.direct",
            "chatgpt.tokens.use.direct"
        ));
    }
}
