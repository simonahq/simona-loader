use keyring::Entry as CredentialEntry;
use loader_api::{
    EndpointConfig,
    obf::{hex_encode, zeroize_string},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const MAX_SAVED_BYTES: usize = 4096;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedSession {
    pub nick: String,
    pub token: String,
}

impl Drop for SavedSession {
    fn drop(&mut self) {
        zeroize_string(&mut self.nick);
        zeroize_string(&mut self.token);
    }
}

fn entry() -> Result<CredentialEntry, &'static str> {
    let endpoint = EndpointConfig::resolve();
    endpoint.validate()?;
    let account = hex_encode(&Sha256::digest(endpoint.origin().as_bytes()));
    CredentialEntry::new(&loader_api::obf!("loader-session"), &account)
        .map_err(|_| "Credential store unavailable")
}

pub fn save_in(entry: &CredentialEntry, nick: &str, token: &str) -> Result<(), &'static str> {
    if !loader_api::identifier(nick) || !loader_api::valid_hex_len(token, 64) {
        return Err("Invalid remembered session");
    }
    let payload = SavedSession {
        nick: nick.into(),
        token: token.into(),
    };
    let mut encoded = serde_json::to_string(&payload).map_err(|_| "Session encoding failed")?;
    let result = entry
        .set_password(&encoded)
        .map_err(|_| "Could not save session in the system credential store");
    zeroize_string(&mut encoded);
    result
}

pub fn load_in(entry: &CredentialEntry) -> Result<Option<SavedSession>, &'static str> {
    let mut raw = match entry.get_password() {
        Ok(value) => value,
        Err(keyring::Error::NoEntry) => return Ok(None),
        Err(_) => return Err("Could not read the system credential store"),
    };
    let parsed = if raw.len() <= MAX_SAVED_BYTES {
        serde_json::from_str::<SavedSession>(&raw).ok()
    } else {
        None
    };
    zeroize_string(&mut raw);
    let valid = parsed
        .filter(|s| loader_api::identifier(&s.nick) && loader_api::valid_hex_len(&s.token, 64));
    if valid.is_none() {
        clear_in(entry)?;
        return Err("Invalid remembered session was removed");
    }
    Ok(valid)
}

pub fn clear_in(entry: &CredentialEntry) -> Result<(), &'static str> {
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err("Could not remove session from the credential store"),
    }
}

pub fn save(nick: &str, token: &str) -> Result<(), &'static str> {
    save_in(&entry()?, nick, token)
}

pub fn load() -> Result<Option<SavedSession>, &'static str> {
    load_in(&entry()?)
}

pub fn clear() -> Result<(), &'static str> {
    clear_in(&entry()?)
}
