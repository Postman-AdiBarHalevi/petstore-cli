use clap::Subcommand;

use crate::error::CliError;
use crate::layout::Layout;

pub mod custom;
mod pet;
mod store;
mod user;

#[derive(Subcommand)]
pub enum Command {
    #[command(
        name = "pet",
        about = "Operations on 'pet'",
        subcommand_required = true,
        arg_required_else_help = true
    )]
    Pet {
        #[command(subcommand)]
        command: pet::Command,
    },
    #[command(
        name = "store",
        about = "Operations on 'store'",
        subcommand_required = true,
        arg_required_else_help = true
    )]
    Store {
        #[command(subcommand)]
        command: store::Command,
    },
    #[command(
        name = "user",
        about = "Operations on 'user'",
        subcommand_required = true,
        arg_required_else_help = true
    )]
    User {
        #[command(subcommand)]
        command: user::Command,
    },
}

impl Command {
    pub async fn run(self, client: &impl crate::Api) -> Result<crate::Output, CliError> {
        match self {
            Self::Pet { command } => command.run(client).await,
            Self::Store { command } => command.run(client).await,
            Self::User { command } => command.run(client).await,
        }
    }

    /// The sets of credentials the command can use: it needs all of one set.
    pub fn credentials(&self) -> &'static [&'static [crate::Credential]] {
        match self {
            Self::Pet { command } => command.credentials(),
            Self::Store { command } => command.credentials(),
            Self::User { command } => command.credentials(),
        }
    }

    /// What the command tells the printer about its result: its output fields, the ones `--properties` named, and
    /// its table columns.
    pub fn layout(&self) -> Layout {
        match self {
            Self::Pet { command } => command.layout(),
            Self::Store { command } => command.layout(),
            Self::User { command } => command.layout(),
        }
    }

    /// Whether the command sends one request and prints its response, which `--format http` shows.
    pub fn sends_one_request(&self) -> bool {
        match self {
            Self::Pet { command } => command.sends_one_request(),
            Self::Store { command } => command.sends_one_request(),
            Self::User { command } => command.sends_one_request(),
        }
    }
}
