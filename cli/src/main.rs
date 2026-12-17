use clap::error::ErrorKind;
use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use serde_json::Value;

use petstore_sdk::{ClientConfig, PetstoreClient};

use error::CliError;

mod api;
mod auth;
mod builtin;
mod commands;
mod config;
mod custom_command;
mod error;
mod hooks;
mod http;
mod input;
mod output;
mod router;
mod tooling;

// The shared modules keep their short paths, `crate::printer`, which the commands and the code written by hand use.
#[allow(unused_imports)]
use self::{
    auth::credentials,
    builtin::{completion_setup, docs},
    config::{dotenv, user_dirs},
    http::{network, transport},
    output::{help, layout, printer, response},
    tooling::{debug, dry_run, log},
};

pub use api::Api;

const BASE_URL: debug::Argument = debug::Argument {
    id: "base_url",
    flag: "--base-url",
    variable: "PETSTORE_BASE_URL",
};

pub type Client = PetstoreClient;

pub enum Output {
    Json(Value),
    Text(String),
}

impl Output {
    /// The JSON of a result that is JSON, or the result as it is.
    pub fn into_json(self) -> Result<Value, Self> {
        match self {
            Output::Json(value) => Ok(value),
            other => Err(other),
        }
    }
}

pub use auth::Credential;

#[derive(Parser)]
#[command(
    name = "petstore",
    about = "Command line client for the petstore API",
    version,
    subcommand_required = true,
    arg_required_else_help = true
)]
struct Cli {
    /// Base URL of the API
    #[arg(long, global = true, value_name = "URL", env = "PETSTORE_BASE_URL")]
    base_url: Option<String>,
    /// Access token
    #[arg(long, global = true, env = "PETSTORE_TOKEN", hide_env_values = true)]
    token: Option<String>,
    /// API key
    #[arg(long, global = true, env = "PETSTORE_API_KEY", hide_env_values = true)]
    api_key: Option<String>,
    /// Output format. Without it: a table on a terminal, JSON when piped
    #[arg(
        long,
        global = true,
        value_enum,
        ignore_case = true,
        value_name = "FORMAT"
    )]
    format: Option<printer::Format>,
    /// Print a table, as on a terminal, even when piped
    #[arg(long, global = true, conflicts_with = "format")]
    human: bool,
    /// Print nothing when the command succeeds
    #[arg(short, long, global = true)]
    quiet: bool,
    /// JMESPath expression that selects the part of the response to print
    #[arg(long, global = true, value_name = "JMESPATH")]
    query: Option<String>,
    /// Text added after the user agent of the SDK
    #[arg(
        long,
        global = true,
        value_name = "TEXT",
        env = "PETSTORE_USER_AGENT_SUFFIX"
    )]
    user_agent_suffix: Option<String>,
    /// How many times a failed request is tried again, as far as it is safe to repeat it (also set by PETSTORE_RETRIES, or by a profile)
    #[arg(
        long,
        global = true,
        value_name = "N",
        allow_hyphen_values = true,
        conflicts_with = "no_retry"
    )]
    retries: Option<String>,
    /// Never try a failed request again
    #[arg(long, global = true)]
    no_retry: bool,
    /// Write what the CLI decided to standard error, never a secret
    #[arg(long, global = true)]
    debug: bool,
    /// Print the request the command would send, without sending it
    #[arg(long, global = true)]
    dry_run: bool,
    /// Missing when the line names a custom command, which `custom_command::take` has taken out of the matches
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List the exit codes and what they mean
    Errors,
    /// Store, remove and check the credentials of the CLI
    #[command(name = "auth")]
    Auth(auth::Args),
    /// Boxed, as the flags of the largest command make it much larger than the other variants
    #[command(flatten)]
    Api(Box<commands::Command>),
}

fn main() {
    // The `.env` file is read before the runtime starts: `set_var` is not safe once other threads run.
    let dotenv = dotenv::load();
    dotenv::warn(&dotenv.ignored);
    dry_run::without_proxies();
    let result = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(CliError::other)
        .and_then(|runtime| runtime.block_on(start(dotenv.set)));
    if let Err(error) = result {
        fail(error);
    }
}

/// Prints the error on standard error, as a line for a person with `--format table` and as a JSON object otherwise,
/// and exits with the code of its kind. A hook for the errors (`Hooks::format_error`) may write any part of that.
fn fail(error: CliError) -> ! {
    let formatted = error.formatted();
    match printer::style().format {
        printer::Format::Table => {
            eprintln!("{}", formatted.human.unwrap_or_else(|| error.to_human()))
        }
        _ => eprintln!("{}", formatted.json.unwrap_or_else(|| error.to_json())),
    }
    std::process::exit(formatted.exit_code.unwrap_or_else(|| error.exit_code()))
}

async fn start(dotenv_set: Vec<String>) -> Result<(), CliError> {
    let custom: Vec<custom_command::CustomCommand> = commands::custom::all();
    let edits: Vec<custom_command::CommandEdit> = commands::custom::edits();
    let hooks = commands::custom::hooks();
    hooks.install_error_format();
    hooks.install_signals();
    hooks.install_texts()?;
    let grafted = custom_command::graft(Cli::command(), &custom);
    // The tree the person sees, with the new names. The tree that clap parses keeps the names the derive knows and takes
    // the new ones as aliases, so that `Cli::from_arg_matches` still finds its variants.
    let generated = custom_command::apply_edits(grafted.clone(), &edits)?;
    let command =
        custom_command::edit_builtins(builtin::add(generated.clone()), &generated, &edits);
    custom_command::check_names(&command, &edits)?;
    custom_command::check_flags(&custom)?;
    let parsing = builtin::add(custom_command::parse_form(grafted, &edits));
    let args = router::apply(&hooks, &command, std::env::args_os().collect())?;
    let typed_line: Vec<String> = args
        .iter()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    if builtin::answer(&command, &parsing, &custom_command::paths(&custom), &args)? {
        return Ok(());
    }
    hooks.validate(&command)?;
    let line = input::without_blank_flags(args, &["--base-url"]);
    let (cli, chosen, matches) = command
        .try_get_matches_from(line.clone())
        .and_then(|_| parsing.try_get_matches_from(line))
        .and_then(|mut matches| {
            let mut chosen = custom_command::take(&custom, &mut matches);
            custom_command::resolve(&edits, commands::custom::preview_warnings(), &mut chosen);
            input::drop_empty(&mut matches, &["base_url"]);
            Cli::from_arg_matches(&matches).map(|cli| (cli, chosen, matches))
        })
        .unwrap_or_else(|error| match error.kind() {
            ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => error.exit(),
            // A group typed without its command shows what it holds: help text, not an error message, so it stays raw.
            ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand => {
                eprint!("{error}");
                std::process::exit(CliError::EXIT_CODE_VALIDATION)
            }
            _ => {
                // The error of a line that does not parse is printed in the format that line asks for.
                printer::set_style(printer::Style::new(
                    printer::format_of_args(&typed_line),
                    false,
                ));
                fail(CliError::Validation(error.to_string()))
            }
        });
    let offer_completion = hooks.allows(hooks::Feature::CompletionOffer, &chosen.path);
    let mut cli = cli;
    if let Some((custom, _)) = &chosen.custom {
        if let Some(flag) = Cli::typed_off(&matches, custom.off_flags()) {
            let name = chosen.path.join(" ");
            let message = if custom.declares(&flag) {
                format!("`{flag}` goes after the name of the command: `{name} {flag}`")
            } else {
                format!("`{flag}` does not apply to `{name}`")
            };
            return Err(CliError::Validation(message));
        }
        cli.turn_off(custom.off_flags());
    }
    if let Some((custom, _)) = &chosen.custom {
        cli.turn_off(custom.off_flags());
    }
    let debug = debug::Debug::new(
        cli.debug || log::filter_asks_for_debug(),
        matches,
        dotenv_set,
        log::Log::from_environment(),
    );
    if !cli.dry_run && offer_completion {
        completion_setup::offer();
    }
    run(cli, chosen, &hooks, &debug).await
}

async fn run(
    mut cli: Cli,
    chosen: custom_command::Chosen<'_>,
    hooks: &hooks::Hooks,
    debug: &debug::Debug,
) -> Result<(), CliError> {
    printer::set_style(cli.style());
    debug.command(&chosen.path);
    if let Some(warning) = &chosen.warning {
        eprintln!("{warning}");
    }
    response::require(cli.sends_one_request())?;
    if let Some(Command::Errors) = &cli.command {
        error::print_exit_codes(cli.format());
        return Ok(());
    }
    match cli.command.take() {
        Some(Command::Auth(args)) => {
            if cli.dry_run {
                return Err(CliError::Validation("--dry-run does not apply to the credential commands: they change what is stored".to_string()));
            }
            return auth::run(args, &mut cli, debug).await;
        }
        command => cli.command = command,
    }
    printer::set_query(cli.query.as_deref())?;
    if let Some(Command::Api(command)) = &cli.command {
        cli.use_stored(command.credentials())?;
    }
    if let Some((custom, _)) = &chosen.custom {
        cli.use_stored(custom.stored_for())?;
    }
    if let Some(Command::Api(command)) = &cli.command {
        cli.debug_credentials(debug, command.credentials());
    }
    if let Some((custom, _)) = &chosen.custom {
        cli.debug_credentials(debug, custom.stored_for());
    }
    if let Some(Command::Api(command)) = &cli.command {
        cli.debug_missing_credentials(debug, command.credentials());
    }
    if let Some((custom, _)) = &chosen.custom {
        cli.debug_missing_credentials(debug, custom.required());
    }
    let catcher = dry_run::start(cli.dry_run).await?;
    let secrets: Vec<String> = cli.secrets();
    let client = std::sync::Arc::new(create_client(&cli, debug, catcher.as_ref())?);
    if let Some(Command::Api(command)) = &cli.command {
        cli.require_credentials(command.credentials())?;
    }
    if let Some((custom, _)) = &chosen.custom {
        cli.require_credentials(custom.required())?;
    }
    let (mut result, layout) = match chosen.custom {
        Some((custom, matches)) => {
            let layout = custom.layout(&matches);
            (custom.run(client.clone(), matches).await, layout)
        }
        None => {
            let Some(Command::Api(command)) = cli.command else {
                return Ok(());
            };
            let layout = command.layout();
            (command.run(&*client).await, layout)
        }
    };
    if let Some(request) = dry_run::caught(catcher.as_ref(), &mut result, &secrets).await {
        let layout = layout::Layout::default();
        printer::print_value(&printer::project(request, &layout)?, &layout);
        return Ok(());
    }
    let head = response::take();
    let (output, hook_head) = match result {
        Ok(output) => {
            let output = hooks.transform(client.clone(), output, &chosen.path).await;
            (output, response::take())
        }
        Err(error) => (
            hooks.recover(client.clone(), error, &chosen.path).await,
            None,
        ),
    };
    response::print(head, hook_head, &output);
    match output? {
        Output::Json(Value::Null) => {}
        Output::Json(value) => printer::print_value(&printer::project(value, &layout)?, &layout),
        Output::Text(text) => printer::print_text(&text),
    }
    Ok(())
}

impl Cli {
    /// The format of `--format`, or the table of `--human`.
    fn format(&self) -> Option<printer::Format> {
        self.format.or(self.human.then_some(printer::Format::Table))
    }

    /// Whether the command sends one request and prints its response, which `--format http` shows.
    fn sends_one_request(&self) -> bool {
        matches!(&self.command, Some(Command::Api(command)) if command.sends_one_request())
    }

    /// A dry run prints JSON unless the format is given, as a table makes little of a request, and prints with `--quiet`, as it
    /// prints nothing else.
    fn style(&self) -> printer::Style {
        let dry_run = self.dry_run.then_some(printer::Format::Json);
        printer::Style::new(self.format().or(dry_run), self.quiet && !self.dry_run)
    }

    /// Forgets what the flags, the variables and the profile gave for the flags a custom command turns off, so that no
    /// later step reads them.
    fn turn_off(&mut self, off: &[&str]) {
        for flag in off {
            match *flag {
                "base-url" => {
                    self.base_url = None;
                }
                "token" => {
                    self.token = None;
                }
                "api-key" => {
                    self.api_key = None;
                }
                "format" => {
                    self.format = None;
                }
                "human" => {
                    self.human = false;
                }
                "quiet" => {
                    self.quiet = false;
                }
                "query" => {
                    self.query = None;
                }
                "user-agent-suffix" => {
                    self.user_agent_suffix = None;
                }
                "credentials" => {
                    self.token = None;
                    self.api_key = None;
                }
                _ => {}
            }
        }
    }

    /// The first flag of those turned off that the line typed on the global flag: before the name of the command, or after it when
    /// the command declares no flag of its own with that name.
    fn typed_off(matches: &clap::ArgMatches, off: &[&str]) -> Option<String> {
        for flag in off {
            let ids: &[(&str, &str)] = match *flag {
                "base-url" => &[("base_url", "--base-url")],
                "token" => &[("token", "--token")],
                "api-key" => &[("api_key", "--api-key")],
                "format" => &[("format", "--format")],
                "human" => &[("human", "--human")],
                "quiet" => &[("quiet", "--quiet")],
                "query" => &[("query", "--query")],
                "user-agent-suffix" => &[("user_agent_suffix", "--user-agent-suffix")],
                "credentials" => &[("token", "--token"), ("api_key", "--api-key")],
                _ => &[],
            };
            let typed = ids.iter().find(|(id, _)| {
                matches.try_contains_id(id).unwrap_or(false)
                    && matches.value_source(id) == Some(clap::parser::ValueSource::CommandLine)
            });
            if let Some((_, text)) = typed {
                return Some(text.to_string());
            }
        }
        None
    }
}

impl Cli {
    /// The values of a credential that the flags and the environment give, or `None` unless all of them are there.
    fn credential(&self, credential: Credential) -> Option<Vec<&str>> {
        match credential {
            Credential::Token => Some(vec![self.token.as_deref()?]),
            Credential::ApiKey => Some(vec![self.api_key.as_deref()?]),
        }
    }

    /// The values of the credentials, which a dry run must not print. Only a dry run needs them.
    fn secrets(&self) -> Vec<String> {
        if !self.dry_run {
            return Vec::new();
        }
        Credential::ALL
            .iter()
            .filter_map(|credential| self.credential(*credential))
            .flatten()
            .map(str::to_string)
            .collect()
    }

    fn set_credential(&mut self, credential: Credential, values: Vec<String>) {
        let mut values = values.into_iter();
        match credential {
            Credential::Token => self.token = values.next(),
            Credential::ApiKey => self.api_key = values.next(),
        }
    }

    /// Tells `debug` where each credential the command can use came from: its flag, its variable, the `.env` file or the
    /// stored login. Never its value.
    fn debug_credentials(&self, debug: &debug::Debug, needed: &[&[Credential]]) {
        let mut told = Vec::new();
        for credential in needed.iter().flat_map(|set| set.iter().copied()) {
            if self.credential(credential).is_none() || told.contains(&credential) {
                continue;
            }
            told.push(credential);
            let arguments = credential.arguments();
            match arguments
                .iter()
                .map(|argument| debug.source_of(argument))
                .collect::<Option<Vec<_>>>()
            {
                Some(sources) => {
                    for (argument, source) in arguments.iter().zip(sources) {
                        debug.credential(argument.name(), source);
                    }
                }
                None => debug.credential(credential.name(), debug::Source::StoredLogin),
            }
        }
    }

    /// Fills in from the credential store each credential that the commands can use and the flags and the environment
    /// leave out. The store is not opened when nothing is missing.
    fn use_stored(&mut self, needed: &[&[Credential]]) -> Result<(), CliError> {
        let mut missing = Vec::new();
        for credential in needed.iter().flat_map(|set| set.iter().copied()) {
            if self.credential(credential).is_none() && !missing.contains(&credential) {
                missing.push(credential);
            }
        }
        if missing.is_empty() {
            return Ok(());
        }
        for (credential, values) in auth::load(&missing)? {
            self.set_credential(credential, values);
        }
        Ok(())
    }

    /// Tells `debug` which credentials nothing gave, when none of the sets the command can use is complete: the same case
    /// that stops the command, so a set the user left out on purpose is not reported.
    fn debug_missing_credentials(&self, debug: &debug::Debug, needed: &[&[Credential]]) {
        if needed.iter().any(|set| {
            set.iter()
                .all(|credential| self.credential(*credential).is_some())
        }) {
            return;
        }
        let mut told = Vec::new();
        for credential in needed.iter().flat_map(|set| set.iter().copied()) {
            if self.credential(credential).is_none() && !told.contains(&credential) {
                told.push(credential);
                debug.missing_credential(credential.name(), credential.setting());
            }
        }
    }

    /// Stops a command that has none of the sets of credentials it can use, all of one set, before it sends anything.
    fn require_credentials(&self, needed: &[&[Credential]]) -> Result<(), CliError> {
        if self.dry_run
            || needed.is_empty()
            || needed.iter().any(|set| {
                set.iter()
                    .all(|credential| self.credential(*credential).is_some())
            })
        {
            return Ok(());
        }
        let sets: Vec<String> = needed
            .iter()
            .map(|set| {
                set.iter()
                    .map(|credential| credential.setting())
                    .collect::<Vec<_>>()
                    .join(" together with ")
            })
            .collect();
        let message = format!("missing credentials: set {}", sets.join(", or "));
        Err(CliError::Auth(message))
    }
}

fn create_client(
    cli: &Cli,
    debug: &debug::Debug,
    catcher: Option<&dry_run::Catcher>,
) -> Result<Client, CliError> {
    let mut config = ClientConfig::default();
    if let Some(url) = &cli.base_url {
        input::reject_dangerous_chars(url, "--base-url")?;
        config.base_url = url.clone();
    }
    debug.base_url(
        "base url",
        &config.base_url,
        debug.source_of(&BASE_URL).unwrap_or(debug::Source::Default),
    );
    let flags = network::Flags {
        user_agent_suffix: cli.user_agent_suffix.as_deref(),
        retries: cli.retries.as_deref(),
        no_retry: cli.no_retry,
    };
    network::apply(&mut config, &flags, debug)?;
    response::observe(&mut config);
    if catcher.is_none() {
        transport::apply(&mut config, debug)?;
    }
    if cli.token.is_some() {
        config.access_token = cli.token.clone();
    }
    if cli.api_key.is_some() {
        config.api_key = cli.api_key.clone();
    }
    if let Some(catcher) = catcher {
        dry_run::redirect(&mut config, catcher);
    }
    Ok(Client::new(config)?)
}
