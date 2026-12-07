//! API keys in the OS keyring (libsecret on Linux Mint). Keys never reach the WebView.

const SERVICE: &str = "com.hina.pet";

fn entry(provider_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(SERVICE, provider_id).map_err(|e| e.to_string())
}

pub fn get(provider_id: &str) -> Option<String> {
    entry(provider_id).ok()?.get_password().ok().filter(|k| !k.is_empty())
}

pub fn set(provider_id: &str, key: &str) -> Result<(), String> {
    let e = entry(provider_id)?;
    if key.trim().is_empty() {
        match e.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(err.to_string()),
        }
    } else {
        e.set_password(key.trim()).map_err(|err| format!("keyring unavailable: {err}"))
    }
}

pub fn has(provider_id: &str) -> bool {
    get(provider_id).is_some()
}

