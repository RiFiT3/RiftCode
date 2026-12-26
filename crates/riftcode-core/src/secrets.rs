use crate::config::ProviderConfig;

const SERVICE_NAME: &str = "dev.rifit3.riftcode";

/// Store a provider API key in the OS native credential store
/// (Keychain on macOS, Credential Manager on Windows, Secret Service on Linux).
pub fn set_api_key(provider_id: &str, api_key: &str) -> Result<(), String> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return delete_api_key(provider_id);
    }
    let entry = keyring::Entry::new(SERVICE_NAME, provider_id)
        .map_err(|e| format!("keyring entry error: {e}"))?;
    entry
        .set_password(trimmed)
        .map_err(|e| format!("failed to store key in OS keyring: {e}"))
}

/// Read a provider API key from the OS keyring, falling back to the provider's env var.
pub fn get_api_key(provider: &ProviderConfig) -> Option<String> {
    if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, &provider.id)
        && let Ok(secret) = entry.get_password()
        && !secret.trim().is_empty()
    {
        return Some(secret);
    }
    if let Some(env_name) = &provider.api_key_env
        && let Ok(val) = std::env::var(env_name)
        && !val.trim().is_empty()
    {
        return Some(val);
    }
    None
}

/// Check where a provider's key is currently sourced without returning the secret itself.
pub fn api_key_status(provider: &ProviderConfig) -> KeyStatus {
    if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, &provider.id)
        && let Ok(secret) = entry.get_password()
        && !secret.trim().is_empty()
    {
        return KeyStatus::Keyring;
    }
    if let Some(env_name) = &provider.api_key_env
        && let Ok(val) = std::env::var(env_name)
        && !val.trim().is_empty()
    {
        return KeyStatus::EnvVar(env_name.clone());
    }
    KeyStatus::Missing
}

/// Remove a provider API key from the OS keyring.
pub fn delete_api_key(provider_id: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE_NAME, provider_id)
        .map_err(|e| format!("keyring entry error: {e}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("failed to delete key from OS keyring: {e}")),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyStatus {
    Keyring,
    EnvVar(String),
    Missing,
}

impl KeyStatus {
    pub fn label(&self) -> String {
        match self {
            KeyStatus::Keyring => "Stored in OS keyring".to_string(),
            KeyStatus::EnvVar(var) => format!("Using ${var}"),
            KeyStatus::Missing => "Not configured".to_string(),
        }
    }

    pub fn is_present(&self) -> bool {
        !matches!(self, KeyStatus::Missing)
    }
}
