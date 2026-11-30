//! Reads a `.env` file when the CLI starts, so that a credential can stay beside the project that uses it. The file is
//! the first `.env` found from the working directory upwards.

/// The variables a `.env` file may not set, because each one redirects traffic, weakens transport security or names a
/// program to run. A CLI is often run in a folder that someone else wrote, and the file there is not a trusted source.
const DENIED: &[&str] = &[
    "PAGER",
    "PATH",
    "LESSOPEN",
    "LESSCLOSE",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "LD_AUDIT",
    "DYLD_INSERT_LIBRARIES",
    "DYLD_LIBRARY_PATH",
    "DYLD_FALLBACK_LIBRARY_PATH",
    "DYLD_FRAMEWORK_PATH",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "SSL_CERT_FILE",
    "SSL_CERT_DIR",
    "SSLKEYLOGFILE",
    "CURL_CA_BUNDLE",
    "REQUESTS_CA_BUNDLE",
    "PETSTORE_BASE_URL",
    "PETSTORE_COMPLETE",
    "PETSTORE_CREDENTIAL_STORE",
    "PETSTORE_LOG_FILE",
    "PETSTORE_PAGER",
    "PETSTORE_PROXY",
    "PETSTORE_NO_PROXY",
    "PETSTORE_INSECURE",
    "PETSTORE_INSECURE_SKIP_VERIFY",
    "PETSTORE_CA_BUNDLE",
    "PETSTORE_EXTRA_CA_CERTS",
    "PETSTORE_ALLOW_CROSS_HOST_REDIRECTS",
    "PETSTORE_ALLOW_CROSS_HOST_PAGINATION",
];

/// Without regard to case: Windows names are case-insensitive, and libraries read `https_proxy` as well as `HTTPS_PROXY`.
fn is_denied(key: &str) -> bool {
    DENIED.iter().any(|name| name.eq_ignore_ascii_case(key))
}

/// What a `.env` file did, in file order.
#[derive(Default)]
pub struct Loaded {
    /// The variables the file set.
    pub set: Vec<String>,
    /// The keys of the file that are denied.
    pub ignored: Vec<String>,
}

/// Sets each variable of the file that the environment does not have, so that a variable of the real environment wins.
/// A missing or unreadable file changes nothing.
pub fn load() -> Loaded {
    let Ok(entries) = dotenvy::dotenv_iter() else {
        return Loaded::default();
    };
    let mut loaded = Loaded::default();
    for (key, value) in entries.flatten() {
        if is_denied(&key) {
            loaded.ignored.push(key);
        } else if std::env::var_os(&key).is_none() {
            // Safe in edition 2021, as the file is read before the runtime starts; edition 2024 needs an `unsafe` block here.
            std::env::set_var(&key, value);
            loaded.set.push(key);
        }
    }
    loaded
}

/// Tells on standard error which keys of the file were left out.
pub fn warn(ignored: &[String]) {
    for key in ignored {
        eprintln!(
            "warning: ignoring {key} from .env: it decides where requests go or what runs, so a .env file is not a trusted source for it; export it from your shell instead"
        );
    }
}
