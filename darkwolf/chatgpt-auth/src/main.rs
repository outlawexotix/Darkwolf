//! One-shot native sign-in helper. Stdout is a private, line-delimited JSON
//! channel to the browser. It can contain access tokens and authorization URLs.
mod auth;
mod storage;

use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
};

type Result<T> = std::result::Result<T, &'static str>;

fn random_bytes(n: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; n];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| "Secure random generation failed.")?;
    Ok(bytes)
}
fn random_id() -> Result<String> {
    let mut b = random_bytes(16)?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    Ok(format!("{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0],b[1],b[2],b[3],b[4],b[5],b[6],b[7],b[8],b[9],b[10],b[11],b[12],b[13],b[14],b[15]))
}
fn emit(value: Value) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &value).map_err(|_| "Cannot write sign-in response.")?;
    out.write_all(b"\n")
        .and_then(|_| out.flush())
        .map_err(|_| "Cannot write sign-in response.")
}
fn status(vault: Option<&storage::Vault>) -> Result<()> {
    let active = vault.and_then(|v| v.active());
    let signed_in = active.is_some_and(|r| r.credentials.is_some());
    let accounts: Vec<_> = vault
        .into_iter()
        .flat_map(|v| v.accounts.iter())
        .map(|r| json!({"id":r.client_id, "email":r.email, "signed_in":r.credentials.is_some()}))
        .collect();
    emit(
        json!({"ok":true, "state":if signed_in { "signed_in" } else { "signed_out" },
        "email":active.and_then(|r| r.email.as_ref()), "active_id":vault.and_then(|v| v.active_id.as_ref()),
        "accounts":accounts}),
    )
}
fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if (args.len() != 3 && args.len() != 5)
        || args[1] != "--state-dir"
        || (args.len() == 5 && (args[0] != "select" || args[3] != "--account"))
    {
        return Err("Invalid sign-in command.");
    }
    let command = args[0].to_str().ok_or("Invalid sign-in command.")?;
    let dir = PathBuf::from(&args[2]);
    let store = storage::Store::new(&dir)?;
    match command {
        "status" => {
            let record = store.load()?;
            status(record.as_ref())
        }
        "login" | "add" => {
            let _lock = store.lock()?;
            let vault = match store.load()? {
                Some(vault) => vault,
                None => {
                    let vault = auth::new_vault()?;
                    store.save(&vault)?;
                    vault
                }
            };
            let add = command == "add";
            let record = if add {
                auth::new_record()
            } else {
                vault.active().cloned().unwrap_or_else(auth::new_record)
            };
            let attempt = auth::Attempt::start(&vault.host_id, &record)?;
            emit(json!({"ok":true, "authorization_url":attempt.url}))?;
            let email = attempt.finish(&store, vault, record, add)?;
            emit(json!({"ok":true, "state":"signed_in", "email":email}))
        }
        "select" => {
            if args.len() != 5 {
                return Err("An account ID is required.");
            }
            let id = args[4].to_str().ok_or("Invalid account ID.")?;
            let _lock = store.lock()?;
            let vault = store.load()?.ok_or("No saved accounts.")?;
            let record = vault
                .accounts
                .iter()
                .find(|r| r.client_id.as_deref() == Some(id))
                .cloned()
                .ok_or("Unknown account ID.")?;
            let attempt = auth::Attempt::start(&vault.host_id, &record)?;
            emit(json!({"ok":true, "authorization_url":attempt.url}))?;
            let email = attempt.finish(&store, vault, record, false)?;
            emit(json!({"ok":true, "state":"signed_in", "email":email}))
        }
        "token" => {
            let _lock = store.lock()?;
            let record = store.load()?.ok_or("Sign in to ChatGPT first.")?;
            let active_id = record
                .active_id
                .clone()
                .ok_or("Sign in to ChatGPT first.")?;
            let token = auth::access_token(&store, record)?;
            emit(json!({"ok":true, "access_token":token, "active_id":active_id}))
        }
        "logout" => {
            let _lock = store.lock()?;
            let revoked = match store.load()? {
                Some(record) => auth::logout(&store, record)?,
                None => true,
            };
            emit(json!({"ok":true, "state":"signed_out", "revoked":revoked}))
        }
        _ => Err("Invalid sign-in command."),
    }
}
fn main() {
    if let Err(error) = run() {
        let _ = emit(json!({"ok":false, "error":error}));
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    #[test]
    fn random_values_have_expected_format() {
        let id = random_id().unwrap();
        assert_eq!(id.len(), 36);
        assert_eq!(&id[14..15], "4");
        assert!(matches!(&id[19..20], "8" | "9" | "a" | "b"));
        assert_eq!(URL_SAFE_NO_PAD.encode(random_bytes(32).unwrap()).len(), 43);
        assert_ne!(random_id().unwrap(), id);
    }
}
