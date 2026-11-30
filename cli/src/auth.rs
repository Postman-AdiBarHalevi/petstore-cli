//! The credentials of the CLI and the `auth` command. `login` keeps a credential in the credential store, `logout` removes
//! it, and `status` says where each credential comes from. A flag or an environment variable always wins over a stored
//! credential, and no credential is printed or logged.

use std::io::{BufRead, IsTerminal};

use clap::{Args as ClapArgs, Subcommand, ValueEnum};
use serde_json::{json, Map, Value};

use crate::credentials::{self, CredentialStore};
use crate::debug;
use crate::error::CliError;
use crate::printer::{self, colorize};
use crate::{Cli, Client};

const NAME: &str = "petstore";
/// The word that runs this command: `auth`, unless the API has a command of that name.
const AUTH: &str = "auth";

/// The part of the OAuth credential that is the client ID.
const CLIENT_ID_PART: &str = "client_id";

/// A credential of the flags and environment variables, and what `login` stores. A command that needs credentials
/// needs all of one of the sets it lists.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Credential {
    /// The access token, sent as the bearer token
    Token,
    /// The API key
    ApiKey,
}

impl Credential {
    pub const ALL: &'static [Credential] = &[Self::Token, Self::ApiKey];

    /// The word of `--scheme`, and the name of the entry in the credential store.
    pub fn name(self) -> &'static str {
        match self {
            Self::Token => "token",
            Self::ApiKey => "api-key",
        }
    }

    /// What a message calls it.
    fn label(self) -> &'static str {
        match self {
            Self::Token => "access token",
            Self::ApiKey => "API key",
        }
    }

    /// The values of a credential that has several, which `--with-token` reads one to a line. Empty for a single value.
    fn parts(self) -> &'static [&'static str] {
        &[]
    }

    /// Whether it has a client ID, which `--oauth-client-id` gives.
    fn has_client_id(self) -> bool {
        self.parts().first() == Some(&CLIENT_ID_PART)
    }

    /// What the user sets to provide it.
    pub fn setting(self) -> &'static str {
        match self {
            Self::Token => "PETSTORE_TOKEN or --token",
            Self::ApiKey => "PETSTORE_API_KEY or --api-key",
        }
    }

    /// The flag and the variable of each value, which `--debug` tells the source of.
    pub fn arguments(self) -> &'static [debug::Argument] {
        match self {
            Self::Token => &[debug::Argument {
                id: "token",
                flag: "--token",
                variable: "PETSTORE_TOKEN",
            }],
            Self::ApiKey => &[debug::Argument {
                id: "api_key",
                flag: "--api-key",
                variable: "PETSTORE_API_KEY",
            }],
        }
    }
}

#[derive(ClapArgs, Clone)]
#[command(subcommand_required = true, arg_required_else_help = true)]
pub struct Args {
    #[command(subcommand)]
    command: AuthCommand,
}

#[derive(Subcommand, Clone)]
enum AuthCommand {
    /// Store a credential, so that later runs use it
    Login(Login),
    /// Remove stored credentials
    Logout(Logout),
    /// Show where each credential comes from
    Status,
}

#[derive(ClapArgs, Clone)]
struct Login {
    /// Read the credential from standard input, one value to a line
    #[arg(long, conflicts_with = "from_env")]
    with_token: bool,
    /// Store the credential that the flags and the environment give
    #[arg(long)]
    from_env: bool,
    /// Which credential to store, when the CLI takes several
    #[arg(long, value_enum, value_name = "SCHEME")]
    scheme: Option<Credential>,
    /// Store the credential without checking it with a request of the API
    #[arg(long)]
    no_verify: bool,
}

#[derive(ClapArgs, Clone)]
struct Logout {
    /// Which credential to remove. Without it every stored credential goes
    #[arg(long, value_enum, value_name = "SCHEME")]
    scheme: Option<Credential>,
}

pub async fn run(args: Args, cli: &mut Cli, debug: &debug::Debug) -> Result<(), CliError> {
    match args.command {
        AuthCommand::Login(login) => login.run(cli, debug).await,
        AuthCommand::Logout(logout) => logout.run(cli),
        AuthCommand::Status => status(cli),
    }
}

/// The credentials in the store, among `wanted`. A CLI with no keyring and no opt-in to the file has nothing stored.
pub fn load(wanted: &[Credential]) -> Result<Vec<(Credential, Vec<String>)>, CliError> {
    let Some(store) = open_store()? else {
        return Ok(Vec::new());
    };
    let mut found = Vec::new();
    for credential in wanted {
        if let Some(values) = stored(store.as_ref(), *credential)? {
            found.push((*credential, values));
        }
    }
    Ok(found)
}

/// The store, or `None` when there is no keyring and the user did not opt in to the file: the command then says which
/// credential is missing, which says more than a complaint about the keyring.
fn open_store() -> Result<Option<Box<dyn CredentialStore>>, CliError> {
    match credentials::open() {
        Ok(store) => Ok(Some(store)),
        Err(CliError::Auth(_)) => Ok(None),
        Err(error) => Err(error),
    }
}

fn stored(
    store: &dyn CredentialStore,
    credential: Credential,
) -> Result<Option<Vec<String>>, CliError> {
    store
        .get(credential.name())?
        .map(|text| decode(credential, &text))
        .transpose()
}

/// Whether the store has the credential, without reading it: a value that cannot be read can still be removed.
fn holds(store: &dyn CredentialStore, credential: Credential) -> Result<bool, CliError> {
    Ok(store.get(credential.name())?.is_some())
}

/// A single value is kept as it is, several as a JSON object of their names.
pub fn encode(credential: Credential, values: &[String]) -> String {
    let parts = credential.parts();
    if parts.is_empty() {
        return values.first().cloned().unwrap_or_default();
    }
    debug_assert_eq!(parts.len(), values.len());
    let object: Map<String, Value> = parts
        .iter()
        .zip(values)
        .map(|(part, value)| (part.to_string(), Value::String(value.clone())))
        .collect();
    Value::Object(object).to_string()
}

fn decode(credential: Credential, text: &str) -> Result<Vec<String>, CliError> {
    let parts = credential.parts();
    if parts.is_empty() {
        return Ok(vec![text.to_string()]);
    }
    let object: Option<Map<String, Value>> = serde_json::from_str(text).ok();
    parts
        .iter()
        .map(|part| object.as_ref()?.get(*part)?.as_str().map(String::from))
        .collect::<Option<Vec<String>>>()
        .ok_or_else(|| {
            CliError::Auth(format!(
                "The stored {} cannot be read: run `{NAME} {AUTH} login` again",
                credential.label()
            ))
        })
}

/// The credential the user means: the one `--scheme` names, or the only one the CLI takes.
fn pick(scheme: Option<Credential>, all: &[Credential]) -> Result<Credential, CliError> {
    match (scheme, all) {
        (Some(credential), _) => Ok(credential),
        (None, [only]) => Ok(*only),
        (None, _) => Err(CliError::Validation(format!(
            "this CLI takes several credentials ({}): choose one with --scheme",
            all.iter()
                .map(|credential| credential.name())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// A line for a person on standard error, which `--quiet` silences.
fn say(text: &str) {
    if !printer::style().quiet {
        eprintln!("{text}");
    }
}

fn warn(text: &str) {
    say(&format!("{} {text}", colorize("Warning:", "33")));
}

impl Login {
    async fn run(self, cli: &mut Cli, debug: &debug::Debug) -> Result<(), CliError> {
        if !self.with_token && !self.from_env {
            return Err(CliError::Validation(format!(
                "choose how to sign in: `{NAME} {AUTH} login --with-token` reads the credential from standard input, `{NAME} {AUTH} login --from-env` stores the one in the environment"
            )));
        }
        let how = Capture {
            scheme: self.scheme,
            from_env: self.from_env,
            no_verify: self.no_verify,
            client_id: None,
        };
        capture(cli, debug, &how).await
    }
}

/// What a credential that is stored from standard input or from the environment is asked for, by `auth login` and by the
/// creation of a profile.
pub struct Capture {
    pub scheme: Option<Credential>,
    pub from_env: bool,
    pub no_verify: bool,
    /// The OAuth client ID, when the line gives it, so that standard input holds only the client secret.
    pub client_id: Option<String>,
}

/// Reads the credential from the environment or from standard input, checks it with the API, and stores it.
pub async fn capture(cli: &mut Cli, debug: &debug::Debug, how: &Capture) -> Result<(), CliError> {
    // A client ID on the line is the one of the OAuth credential, so it chooses that credential when `--scheme` does not.
    let with_client_id = Credential::ALL
        .iter()
        .copied()
        .find(|credential| credential.has_client_id());
    let credential = pick(
        how.scheme
            .or(with_client_id.filter(|_| how.client_id.is_some())),
        Credential::ALL,
    )?;
    if how.client_id.is_some() && !credential.has_client_id() {
        return Err(CliError::Validation(format!(
            "the {} has no client ID: --oauth-client-id goes with the OAuth credential",
            credential.label()
        )));
    }
    let given = cli.credential(credential);
    let is_set = given.is_some();
    let values: Vec<String> = if how.from_env {
        let given = given.ok_or_else(|| {
            CliError::Validation(format!(
                "--from-env: the {} is not set: set {}",
                credential.label(),
                credential.setting()
            ))
        })?;
        given.into_iter().map(String::from).collect()
    } else {
        let stdin = std::io::stdin();
        read_values(
            credential,
            how.client_id.as_deref(),
            &mut stdin.lock(),
            stdin.is_terminal(),
        )?
    };
    if !how.no_verify {
        verify(cli, debug, credential, &values).await?;
    }
    let store = credentials::open()?;
    store.set(credential.name(), &encode(credential, &values))?;
    say(&format!(
        "Stored the {} in the {} store.",
        credential.label(),
        store.label()
    ));
    if is_set {
        warn(&format!(
            "{} is set and is used before the stored {}. Unset it to use the one you just stored.",
            credential.setting(),
            credential.label()
        ));
    }
    Ok(())
}

/// Reads the values of a credential from `input`, one to a line. A terminal is told what to type. The client ID that the
/// line gave is not read again, and is trimmed like a line is.
fn read_values(
    credential: Credential,
    client_id: Option<&str>,
    input: &mut impl BufRead,
    prompt: bool,
) -> Result<Vec<String>, CliError> {
    let names = match credential.parts() {
        [] => vec![credential.label()],
        parts => parts.to_vec(),
    };
    names
        .into_iter()
        .map(|name| {
            if let (CLIENT_ID_PART, Some(given)) = (name, client_id) {
                return match given.trim() {
                    "" => Err(CliError::Validation(
                        "--oauth-client-id is empty".to_string(),
                    )),
                    id => Ok(id.to_string()),
                };
            }
            if prompt {
                eprint!("{name}: ");
            }
            let mut line = String::new();
            input.read_line(&mut line).map_err(|error| {
                CliError::Auth(format!(
                    "cannot read the {name} from standard input: {error}"
                ))
            })?;
            match line.trim() {
                "" => Err(CliError::Auth(format!(
                    "no {name} on standard input: pipe it in, or type it and press Enter"
                ))),
                value => Ok(value.to_string()),
            }
        })
        .collect()
}

/// Checks the credential with a request of the API, as the commands would send it. Nothing is stored for a credential
/// the API rejects.
async fn verify(
    cli: &mut Cli,
    debug: &debug::Debug,
    credential: Credential,
    values: &[String],
) -> Result<(), CliError> {
    cli.set_credential(credential, values.to_vec());
    let client = crate::create_client(cli, debug, None)?;
    let Some(answer) = check(&client, credential).await else {
        say("Not verified: no request of the API takes only this credential.");
        return Ok(());
    };
    if judge(answer, credential)? {
        say(&format!(
            "Verified the {} with the API.",
            credential.label()
        ));
    } else {
        say(&format!(
            "The API knows the {} but does not allow the request that checks it.",
            credential.label()
        ));
    }
    Ok(())
}

/// A request of the API that takes only this credential and changes nothing, or `None` when it has none.
async fn check(client: &Client, credential: Credential) -> Option<Result<(), CliError>> {
    match credential {
        Credential::Token => None,
        Credential::ApiKey => Some(crate::Api::store_get_inventory(client).await.map(drop)),
    }
}

/// What the answer to the check says about the credential: whether the API served the request. A 403 is no rejection:
/// the API knows the credential and does not allow this request, as for a key limited to some requests.
fn judge(answer: Result<(), CliError>, credential: Credential) -> Result<bool, CliError> {
    match answer {
        Err(CliError::Api { code: 401, .. }) => Err(CliError::Auth(format!(
            "the API rejected the {}. Nothing was stored",
            credential.label()
        ))),
        Err(CliError::Api { code: 403, .. }) => Ok(false),
        Ok(()) => Ok(true),
        Err(error) => Err(error),
    }
}

impl Logout {
    fn run(self, cli: &Cli) -> Result<(), CliError> {
        let wanted = match self.scheme {
            Some(credential) => vec![credential],
            None => Credential::ALL.to_vec(),
        };
        let store = open_store()?;
        let mut removed = false;
        for credential in wanted {
            match store.as_deref() {
                Some(store) if holds(store, credential)? => {
                    store.delete(credential.name())?;
                    say(&format!("Removed the stored {}.", credential.label()));
                    removed = true;
                }
                _ if self.scheme.is_some() => say(&format!("No stored {}.", credential.label())),
                _ => {}
            }
            if cli.credential(credential).is_some() {
                warn(&format!(
                    "{} is still set, so the {} is still used.",
                    credential.setting(),
                    credential.label()
                ));
            }
        }
        if !removed && self.scheme.is_none() {
            say("No stored credentials.");
        }
        Ok(())
    }
}

/// Where a credential comes from. The flag or the variable is used before the stored credential, which is then shadowed.
fn describe(
    credential: Credential,
    given: bool,
    stored: Option<bool>,
    backend: Option<&str>,
) -> Value {
    let entry = match backend {
        Some(backend) => format!("{backend} entry {NAME}:{}", credential.name()),
        None => "credential store".to_string(),
    };
    let state = match stored {
        Some(true) if given => "shadowed",
        Some(true) => "active",
        Some(false) => "missing",
        None => "unavailable",
    };
    json!({
        "scheme": credential.name(),
        "logged_in": given || stored == Some(true),
        "sources": [
            { "state": if given { "active" } else { "missing" }, "source": credential.setting() },
            { "state": state, "source": entry },
        ],
    })
}

/// The status as text for a person: what each source holds, and how to log in where nothing does.
fn status_text(status: &Value) -> String {
    let mut lines = vec![format!(
        "{NAME}: credentials are kept in the {} store",
        status["backend"].as_str().unwrap_or("unavailable")
    )];
    for scheme in status["schemes"].as_array().into_iter().flatten() {
        let name = scheme["scheme"].as_str().unwrap_or_default();
        let logged_in = scheme["logged_in"].as_bool().unwrap_or(false);
        lines.push(format!(
            "  {name}: {}",
            if logged_in {
                "logged in"
            } else {
                "not logged in"
            }
        ));
        for source in scheme["sources"].as_array().into_iter().flatten() {
            lines.push(format!(
                "    {:<11} {}",
                source["state"].as_str().unwrap_or_default(),
                source["source"].as_str().unwrap_or_default()
            ));
        }
        if !logged_in {
            lines.push(format!(
                "    log in with `{NAME} {AUTH} login --with-token --scheme {name}`"
            ));
        }
    }
    lines.join("\n")
}

fn status(cli: &Cli) -> Result<(), CliError> {
    let store = open_store()?;
    let store = store.as_deref();
    let backend = store.map(|store| store.label());
    let mut schemes = Vec::new();
    for credential in Credential::ALL {
        let kept = store.map(|store| holds(store, *credential)).transpose()?;
        schemes.push(describe(
            *credential,
            cli.credential(*credential).is_some(),
            kept,
            backend,
        ));
    }
    let status = json!({ "cli": NAME, "backend": backend, "schemes": schemes });
    if printer::style().format == printer::Format::Table {
        printer::print_text(&status_text(&status));
    } else {
        printer::print_value(&status, &crate::layout::Layout::default());
    }
    Ok(())
}
