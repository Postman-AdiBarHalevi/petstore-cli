use clap::Args as ClapArgs;

use petstore_sdk::LoginUserQueryRequest;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
    #[arg(long = "username", help = "The user name for login")]
    username: Option<String>,
    #[arg(long = "password", help = "The password for login in clear text")]
    password: Option<String>,
    #[arg(
        long = "params",
        value_name = "JSON",
        help = "Additional parameters as JSON (overrides individual flags)"
    )]
    params: Option<String>,
}

/// What the command tells the printer about its result.
pub fn layout(_args: &Args) -> Layout {
    Layout::default()
}

pub async fn run(args: Args, client: &impl crate::Api) -> Result<crate::Output, CliError> {
    let params = input::Params::parse(args.params.as_deref(), &["username", "password"])?;
    let request = LoginUserQueryRequest {
        username: params.scalar("username", args.username)?,
        password: params.scalar("password", args.password)?,
    };
    crate::error::sending("GET");
    let response = client.user_login(&request).await?;
    crate::error::sent();
    Ok(crate::Output::Text(response))
}
