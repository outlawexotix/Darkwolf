//! Google installed-app OAuth for the Gemini API. Stdout is a private JSON pipe.
mod oauth;
mod store;

use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
};

type Result<T> = std::result::Result<T, &'static str>;

fn random_bytes(size: usize) -> Result<Vec<u8>> {
    let mut bytes = vec![0; size];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| "Secure random generation failed.")?;
    Ok(bytes)
}

fn emit(value: Value) -> Result<()> {
    let mut out = io::stdout().lock();
    serde_json::to_writer(&mut out, &value).map_err(|_| "Cannot write sign-in response.")?;
    out.write_all(b"\n")
        .and_then(|_| out.flush())
        .map_err(|_| "Cannot write sign-in response.")
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() < 3 || args[1] != "--state-dir" {
        return Err("Invalid sign-in command.");
    }
    let command = args[0].to_str().ok_or("Invalid sign-in command.")?;
    if (command == "login" && (args.len() != 5 || args[3] != "--client-config"))
        || (command != "login" && args.len() != 3)
    {
        return Err("Invalid sign-in command.");
    }
    let store = store::Store::new(&PathBuf::from(&args[2]))?;
    match command {
        "status" => {
            let record = store.load()?;
            emit(
                json!({"ok":true,"state":if record.is_some() {"signed_in"} else {"signed_out"},
                        "project_id":record.as_ref().map(|r| &r.project_id),
                        "session_id":record.as_ref().map(|r| &r.session_id)}),
            )
        }
        "login" => {
            let _lock = store.lock()?;
            if store.load()?.is_some() {
                return Err("Sign out of the current Google account before signing in again.");
            }
            let config = oauth::Config::read(&PathBuf::from(&args[4]))?;
            let attempt = oauth::Attempt::start(&config)?;
            emit(json!({"ok":true,"authorization_url":attempt.url}))?;
            let record = attempt.finish(config, &store)?;
            emit(
                json!({"ok":true,"state":"signed_in","project_id":record.project_id,"session_id":record.session_id}),
            )
        }
        "token" => {
            let _lock = store.lock()?;
            let mut record = store.load()?.ok_or("Sign in to Google first.")?;
            if oauth::refresh(&mut record)? {
                store.save(&record)?;
            }
            emit(
                json!({"ok":true,"access_token":record.access_token,"project_id":record.project_id,"session_id":record.session_id}),
            )
        }
        "logout" => {
            let _lock = store.lock()?;
            let revoked = match store.load()? {
                Some(record) => {
                    let revoked = oauth::revoke(&record);
                    store.clear()?;
                    revoked
                }
                None => true,
            };
            emit(json!({"ok":true,"state":"signed_out","revoked":revoked}))
        }
        _ => Err("Invalid sign-in command."),
    }
}

fn main() {
    if let Err(error) = run() {
        let _ = emit(json!({"ok":false,"error":error}));
        std::process::exit(1);
    }
}
