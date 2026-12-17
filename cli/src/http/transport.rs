//! How the CLI reaches the API, by variables: a proxy of its own, a file of extra certificates to trust, and no check of the
//! certificate. They go into the config of the SDK, which builds the client and has the operating system check the certificate
//! of a server when the connection is made. `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` work with no setting of
//! the CLI.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::sync::Once;

use petstore_sdk::core::TransportConfig;
use petstore_sdk::ClientConfig;
use reqwest::{Certificate, Url};

use crate::debug::{Debug, Source};
use crate::error::CliError;
use crate::network::variable_text;

const PROXY_VARIABLE: &str = "PETSTORE_PROXY";
const NO_PROXY_VARIABLE: &str = "PETSTORE_NO_PROXY";
const CA_BUNDLE_VARIABLE: &str = "PETSTORE_CA_BUNDLE";
const INSECURE_VARIABLE: &str = "PETSTORE_INSECURE";
const CERT_FILE_VARIABLE: &str = "SSL_CERT_FILE";

static WARNED: Once = Once::new();

/// Where a setting came from: a variable, or a layer of the settings.
enum Origin {
    Variable(&'static str),
}

impl Origin {
    fn source(&self, debug: &Debug) -> Source {
        match self {
            Self::Variable(variable) => debug.variable(*variable),
        }
    }

    /// How a refusal names it.
    fn name(&self) -> String {
        match self {
            Self::Variable(variable) => (*variable).to_string(),
        }
    }
}

/// A setting and where it came from.
struct Given<T> {
    value: T,
    origin: Origin,
}

struct Bundle {
    path: PathBuf,
    pem: Vec<u8>,
}

struct Transport {
    proxy: Option<Given<Url>>,
    no_proxy: Option<String>,
    bundle: Option<Given<Bundle>>,
    insecure: Option<Given<bool>>,
}

/// Puts the transport settings in the config. What is in effect goes to `debug`, each setting with where it came from. A
/// bad setting stops the command before it sends anything.
pub fn apply(config: &mut ClientConfig, debug: &Debug) -> Result<(), CliError> {
    let transport = Transport::read(None)?;
    transport.describe(debug);
    config.transport = transport.into_config();
    Ok(())
}

/// The transport settings of the profile, for a client the CLI builds itself (a feature download). Unlike `apply`, it
/// reports nothing to `--debug`.
#[allow(dead_code)] // the hand-written commands of `commands/custom` call it, and a new CLI has none yet
pub fn config(_profile: Option<&str>) -> Result<TransportConfig, CliError> {
    Transport::read(_profile).map(Transport::into_config)
}

impl Transport {
    fn read(profile: Option<&str>) -> Result<Self, CliError> {
        let (proxy_text, proxy_origin) = proxy_input(profile)?;
        let (bundle_text, bundle_origin) = bundle_input(profile)?;
        Ok(Self {
            proxy: proxy(proxy_text.as_deref(), proxy_origin)?,
            no_proxy: no_proxy(std::env::var_os(NO_PROXY_VARIABLE).as_deref())?,
            bundle: bundle(
                bundle_text.as_deref(),
                bundle_origin,
                std::env::var_os(CERT_FILE_VARIABLE).as_deref(),
            )?,
            insecure: insecure(std::env::var_os(INSECURE_VARIABLE).as_deref())?,
        })
    }

    fn insecure(&self) -> bool {
        self.insecure.as_ref().is_some_and(|given| given.value)
    }

    fn describe(&self, debug: &Debug) {
        match &self.proxy {
            Some(given) => {
                debug.base_url("proxy", given.value.as_str(), given.origin.source(debug))
            }
            None => debug.setting("proxy", "none", Source::Default),
        }
        match &self.bundle {
            Some(given) => debug.setting(
                "ca bundle",
                &given.value.path.display().to_string(),
                given.origin.source(debug),
            ),
            None => debug.setting("ca bundle", "none", Source::Default),
        }
        let source = self
            .insecure
            .as_ref()
            .map_or(Source::Default, |given| given.origin.source(debug));
        debug.setting(
            "insecure",
            if self.insecure() { "yes" } else { "no" },
            source,
        );
    }

    fn into_config(self) -> TransportConfig {
        let insecure = self.insecure();
        if insecure {
            let from = self.insecure.as_ref().map_or_else(
                || INSECURE_VARIABLE.to_string(),
                |given| given.origin.name(),
            );
            WARNED.call_once(|| {
                eprintln!("warning: {from} is on, so the certificate of the server is not checked")
            });
        }
        TransportConfig {
            proxy: self.proxy.map(|given| given.value.to_string()),
            no_proxy: self.no_proxy,
            extra_roots_pem: self
                .bundle
                .map(|given| vec![given.value.pem])
                .unwrap_or_default(),
            accept_invalid_certificates: insecure,
        }
    }
}

/// The text of the proxy and where it came from, the variable of the CLI being the one to name when there is none.
fn proxy_input(_profile: Option<&str>) -> Result<(Option<OsString>, Origin), CliError> {
    Ok((
        std::env::var_os(PROXY_VARIABLE),
        Origin::Variable(PROXY_VARIABLE),
    ))
}

/// The text of the bundle path and where it came from, the variable of the CLI being the one to name when there is none.
fn bundle_input(_profile: Option<&str>) -> Result<(Option<OsString>, Origin), CliError> {
    Ok((
        std::env::var_os(CA_BUNDLE_VARIABLE),
        Origin::Variable(CA_BUNDLE_VARIABLE),
    ))
}

/// The proxy of the text, or `None` when it is not set or is blank. A URL with a password in it is never repeated: a
/// refusal names where the proxy came from only.
fn proxy(value: Option<&OsStr>, origin: Origin) -> Result<Option<Given<Url>>, CliError> {
    let name = origin.name();
    let Some(text) = variable_text(&name, value)? else {
        return Ok(None);
    };
    let refused =
        || CliError::Validation(format!("{name} must be an http or https URL with a host"));
    let url = Url::parse(text)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
        .ok_or_else(refused)?;
    Ok(Some(Given { value: url, origin }))
}

/// The hosts that go direct, past the proxy of the CLI: the list of its own variable, else the one of `NO_PROXY`.
fn no_proxy(value: Option<&OsStr>) -> Result<Option<String>, CliError> {
    if let Some(list) = variable_text(NO_PROXY_VARIABLE, value)? {
        return Ok(Some(list.to_string()));
    }
    for standard in ["NO_PROXY", "no_proxy"] {
        if let Ok(Some(list)) = variable_text(standard, std::env::var_os(standard).as_deref()) {
            return Ok(Some(list.to_string()));
        }
    }
    Ok(None)
}

/// The certificates of the file the setting names, else of `SSL_CERT_FILE`, or `None` when neither is set. A file of the
/// CLI that cannot be read or holds no certificate is a refusal. `SSL_CERT_FILE` is set for other programs, so a stale one
/// is left out instead of stopping the CLI.
fn bundle(
    value: Option<&OsStr>,
    origin: Origin,
    standard: Option<&OsStr>,
) -> Result<Option<Given<Bundle>>, CliError> {
    if let Some(text) = variable_text(&origin.name(), value)? {
        return certificates(text, origin).map(Some);
    }
    let Ok(Some(text)) = variable_text(CERT_FILE_VARIABLE, standard) else {
        return Ok(None);
    };
    Ok(certificates(text, Origin::Variable(CERT_FILE_VARIABLE)).ok())
}

fn certificates(text: &str, origin: Origin) -> Result<Given<Bundle>, CliError> {
    let name = origin.name();
    let path = PathBuf::from(text);
    let pem = std::fs::read(&path).map_err(|error| {
        CliError::Validation(format!(
            "{name} names {}, which cannot be read: {error}",
            path.display()
        ))
    })?;
    if Certificate::from_pem_bundle(&pem).map_or(true, |certificates| certificates.is_empty()) {
        return Err(CliError::Validation(format!(
            "{name} names {}, which holds no certificate in PEM form",
            path.display()
        )));
    }
    Ok(Given {
        value: Bundle { path, pem },
        origin,
    })
}

/// Whether the certificate is left unchecked: `1`, `true` or `yes` say so, `0`, `false` or `no` say not, and `None` is a
/// variable that is not set or is blank.
fn insecure(value: Option<&OsStr>) -> Result<Option<Given<bool>>, CliError> {
    let Some(text) = variable_text(INSECURE_VARIABLE, value)? else {
        return Ok(None);
    };
    let on = match text.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" => true,
        "0" | "false" | "no" => false,
        _ => {
            return Err(CliError::Validation(format!(
                "{INSECURE_VARIABLE} must be 1, true, yes, 0, false or no, not {text:?}"
            )))
        }
    };
    Ok(Some(Given {
        value: on,
        origin: Origin::Variable(INSECURE_VARIABLE),
    }))
}
