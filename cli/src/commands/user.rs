use clap::Subcommand;

use crate::error::CliError;
use crate::layout::Layout;

mod create;
mod create_users_with_list_input;
mod delete;
mod get_user_by_name;
mod login;
mod logout;
mod update;

#[derive(Subcommand)]
pub enum Command {
    #[command(name = "create", about = "Create user")]
    Create(create::Args),
    #[command(
        name = "create-users-with-list-input",
        about = "Creates list of users with given input array"
    )]
    CreateUsersWithListInput(create_users_with_list_input::Args),
    #[command(name = "login", about = "Logs user into the system")]
    Login(login::Args),
    #[command(name = "logout", about = "Logs out current logged in user session")]
    Logout(logout::Args),
    #[command(name = "get-user-by-name", about = "Get user by user name")]
    GetUserByName(get_user_by_name::Args),
    #[command(name = "update", about = "Update user")]
    Update(update::Args),
    #[command(name = "delete", about = "Delete user")]
    Delete(delete::Args),
}

impl Command {
    pub async fn run(self, client: &impl crate::Api) -> Result<crate::Output, CliError> {
        match self {
            Self::Create(args) => create::run(args, client).await,
            Self::CreateUsersWithListInput(args) => {
                create_users_with_list_input::run(args, client).await
            }
            Self::Login(args) => login::run(args, client).await,
            Self::Logout(args) => logout::run(args, client).await,
            Self::GetUserByName(args) => get_user_by_name::run(args, client).await,
            Self::Update(args) => update::run(args, client).await,
            Self::Delete(args) => delete::run(args, client).await,
        }
    }

    /// The sets of credentials the command can use: it needs all of one set.
    pub fn credentials(&self) -> &'static [&'static [crate::Credential]] {
        match self {
            Self::Create(_) => &[],
            Self::CreateUsersWithListInput(_) => &[],
            Self::Login(_) => &[],
            Self::Logout(_) => &[],
            Self::GetUserByName(_) => &[],
            Self::Update(_) => &[],
            Self::Delete(_) => &[],
        }
    }

    /// What the command tells the printer about its result: its output fields, the ones `--properties` named, and
    /// its table columns.
    pub fn layout(&self) -> Layout {
        match self {
            Self::Create(args) => create::layout(args),
            Self::CreateUsersWithListInput(args) => create_users_with_list_input::layout(args),
            Self::Login(args) => login::layout(args),
            Self::Logout(args) => logout::layout(args),
            Self::GetUserByName(args) => get_user_by_name::layout(args),
            Self::Update(args) => update::layout(args),
            Self::Delete(args) => delete::layout(args),
        }
    }

    /// Whether the command sends one request and prints its response, which `--format http` shows.
    pub fn sends_one_request(&self) -> bool {
        match self {
            Self::Create(_) => true,
            Self::CreateUsersWithListInput(_) => true,
            Self::Login(_) => true,
            Self::Logout(_) => true,
            Self::GetUserByName(_) => true,
            Self::Update(_) => true,
            Self::Delete(_) => true,
        }
    }
}
