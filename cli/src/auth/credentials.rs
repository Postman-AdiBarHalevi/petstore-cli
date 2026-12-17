//! Where the CLI keeps credentials between runs. They go to the OS keyring (the macOS Keychain, the Windows Credential
//! Manager, the Linux secret service). A file is used only when the user opts in with `PETSTORE_CREDENTIAL_STORE=file`: when
//! the keyring is missing the CLI says so and does not write a secret to disk on its own.
//!
//! The store keeps one opaque string for each account and never looks inside it. No credential is printed or logged,
//! and no error carries one.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::error::CliError;
use crate::user_dirs;

/// The name the OS keyring files the credentials under.
const SERVICE: &str = "petstore";
/// `keyring` (the default) or `file`.
const STORE_SETTING: &str = "PETSTORE_CREDENTIAL_STORE";
const FILE_NAME: &str = "credentials.json";

/// The one interface the credentials go through. Deleting what is not there is not an error.
pub trait CredentialStore {
    /// What the store is called in a message: `keyring` or `file`.
    fn label(&self) -> &'static str;
    /// Where a message says a credential went: the label, and for the file the folder that holds it.
    fn place(&self) -> String {
        self.label().to_string()
    }
    fn get(&self, account: &str) -> Result<Option<String>, CliError>;
    fn set(&self, account: &str, secret: &str) -> Result<(), CliError>;
    fn delete(&self, account: &str) -> Result<(), CliError>;
}

/// Opens the store the user asked for: the OS keyring, or the file when `PETSTORE_CREDENTIAL_STORE=file`.
pub fn open() -> Result<Box<dyn CredentialStore>, CliError> {
    open_unscoped()
}

/// The store as it is, whatever profile the run has: for what files accounts under a slot of its own.
pub fn open_unscoped() -> Result<Box<dyn CredentialStore>, CliError> {
    let setting = std::env::var(STORE_SETTING).ok();
    choose(
        setting.as_deref(),
        os_keyring,
        user_dirs::config().map(|dir| dir.join(SERVICE)),
    )
}

/// The keyring is only asked for when the setting does not choose the file: asking can pop up an unlock prompt.
fn choose(
    setting: Option<&str>,
    keyring: impl FnOnce() -> Result<Box<dyn CredentialStore>, String>,
    directory: Option<PathBuf>,
) -> Result<Box<dyn CredentialStore>, CliError> {
    match setting.filter(|setting| !setting.is_empty()) {
        None | Some("keyring") => keyring().map_err(|reason| {
            CliError::Auth(format!(
                "The OS keyring is not available ({reason}). To keep credentials in a file that only you can read, set {STORE_SETTING}=file."
            ))
        }),
        Some("file") => {
            let directory = directory.ok_or_else(|| CliError::other("cannot tell where to keep the credentials file: the home folder is unknown"))?;
            Ok(Box::new(FileStore::new(directory.join(FILE_NAME))))
        }
        Some(other) => Err(CliError::Validation(format!("{STORE_SETTING} must be 'keyring' or 'file', not '{other}'"))),
    }
}

/// The OS keyring, through the `keyring` crate.
#[cfg(not(target_env = "musl"))]
struct OsKeyring {
    service: String,
}

#[cfg(not(target_env = "musl"))]
impl OsKeyring {
    fn new(service: &str) -> Self {
        Self {
            service: service.to_string(),
        }
    }

    /// Reads an entry that is not there, which fails only where there is no keyring (no secret service on the bus).
    /// Where there is one, this read can make the keyring ask for the user's permission (a Keychain prompt on macOS),
    /// so it is only done when the keyring is going to be used.
    fn probe(&self) -> Result<(), String> {
        match self.entry("probe").and_then(|entry| entry.get_password()) {
            Ok(_) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }

    fn entry(&self, account: &str) -> keyring::Result<keyring::Entry> {
        keyring::Entry::new(&self.service, account)
    }

    fn failed(action: &str, error: keyring::Error) -> CliError {
        CliError::Auth(format!(
            "The OS keyring could not {action} the credential: {error}"
        ))
    }
}

#[cfg(not(target_env = "musl"))]
impl CredentialStore for OsKeyring {
    fn label(&self) -> &'static str {
        "keyring"
    }

    fn get(&self, account: &str) -> Result<Option<String>, CliError> {
        match self.entry(account).and_then(|entry| entry.get_password()) {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(Self::failed("read", error)),
        }
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), CliError> {
        self.entry(account)
            .and_then(|entry| entry.set_password(secret))
            .map_err(|error| Self::failed("save", error))
    }

    fn delete(&self, account: &str) -> Result<(), CliError> {
        match self
            .entry(account)
            .and_then(|entry| entry.delete_credential())
        {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(Self::failed("delete", error)),
        }
    }
}

#[cfg(not(target_env = "musl"))]
fn os_keyring() -> Result<Box<dyn CredentialStore>, String> {
    let keyring = OsKeyring::new(SERVICE);
    keyring.probe()?;
    Ok(Box::new(keyring))
}

/// A static musl build cannot link the secret service, so it has no keyring: the file is the only choice.
#[cfg(target_env = "musl")]
fn os_keyring() -> Result<Box<dyn CredentialStore>, String> {
    Err("this build has no keyring support".to_string())
}

/// The credentials in one JSON file, `{"<account>": "<secret>"}`, readable by its owner only (mode 0600 in a folder of
/// mode 0700). Windows has no such modes: the file sits in the profile of the user, which others cannot read.
struct FileStore {
    path: PathBuf,
}

impl FileStore {
    fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn failed(&self, action: &str, error: impl std::fmt::Display) -> CliError {
        CliError::Auth(format!(
            "Cannot {action} the credentials file {}: {error}",
            self.path.display()
        ))
    }

    /// A file that does not parse is an error and is never overwritten: it may hold credentials worth recovering.
    fn read(&self) -> Result<BTreeMap<String, String>, CliError> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(BTreeMap::new())
            }
            Err(error) => return Err(self.failed("read", error)),
        };
        if text.trim().is_empty() {
            return Ok(BTreeMap::new());
        }
        // The parse error is left out: it can quote a value of the file.
        serde_json::from_str(&text).map_err(|_| {
            self.failed(
                "read",
                "it is not a JSON object of accounts and secrets, fix or delete it",
            )
        })
    }

    fn write(&self, credentials: &BTreeMap<String, String>) -> Result<(), CliError> {
        let json = serde_json::to_string_pretty(credentials)
            .map_err(|error| self.failed("write", error))?;
        write_private(&self.path, json.as_bytes()).map_err(|error| self.failed("write", error))
    }
}

impl CredentialStore for FileStore {
    fn label(&self) -> &'static str {
        "file"
    }

    fn place(&self) -> String {
        format!(
            "file ({})",
            self.path.parent().unwrap_or(&self.path).display()
        )
    }

    fn get(&self, account: &str) -> Result<Option<String>, CliError> {
        Ok(self.read()?.remove(account))
    }

    fn set(&self, account: &str, secret: &str) -> Result<(), CliError> {
        let mut credentials = self.read()?;
        credentials.insert(account.to_string(), secret.to_string());
        self.write(&credentials)
    }

    fn delete(&self, account: &str) -> Result<(), CliError> {
        let mut credentials = self.read()?;
        if credentials.remove(account).is_some() {
            self.write(&credentials)?;
        }
        Ok(())
    }
}

/// Writes the file in one step: a temporary file of mode 0600 that replaces it, so that a crash leaves the old file, a
/// secret is never readable by others, and a file that was left open to others is replaced by a private one.
fn write_private(path: &Path, contents: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    if let Some(directory) = path.parent() {
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder.create(directory)?;
    }
    // Named after the process and a counter, so that two writes in one process never share a temporary file. One left
    // by a process that died is removed first.
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(FILE_NAME);
    let temporary = path.with_file_name(format!(
        "{name}.tmp-{}-{}",
        std::process::id(),
        WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_file(&temporary);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let result = options
        .open(&temporary)
        .and_then(|mut file| file.write_all(contents).and_then(|()| file.sync_all()))
        .and_then(|()| std::fs::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}
