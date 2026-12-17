use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
    #[arg(long = "username", help = "The name that needs to be deleted")]
    username: Option<String>,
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
    let params = input::Params::parse(args.params.as_deref(), &["username"])?;
    input::require(&[(
        "--username",
        params.has("username") || args.username.is_some(),
    )])?;
    let username = input::path_segment(
        "username",
        &params
            .scalar("username", args.username)?
            .ok_or_else(|| input::missing_parameter("username", "--username"))?,
    )?;
    crate::error::sending("DELETE");
    let response = client.user_delete(&username).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
