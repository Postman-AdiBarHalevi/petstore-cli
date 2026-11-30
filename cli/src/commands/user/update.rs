use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
pub struct Args {
    #[arg(long = "username", help = "name that need to be deleted")]
    username: Option<String>,
    #[arg(
        long = "body",
        visible_alias = "json",
        value_name = "JSON",
        help = "Update an existent user in the store"
    )]
    body: Option<String>,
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
    let username = input::path_segment(
        "username",
        &params
            .scalar("username", args.username)?
            .ok_or_else(|| input::missing_parameter("username", "--username"))?,
    )?;
    let body: Option<serde_json::Value> = input::typed_json("body/--json", args.body, true, "{\"$ref\":\"#/$defs/m1\",\"$defs\":{\"m1\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"username\":{\"type\":\"string\"},\"firstName\":{\"type\":\"string\"},\"lastName\":{\"type\":\"string\"},\"email\":{\"type\":\"string\"},\"password\":{\"type\":\"string\"},\"phone\":{\"type\":\"string\"},\"userStatus\":{\"type\":\"integer\"}}}}}")?;
    let response = client.user_update(&username, body.as_ref()).await?;
    Ok(crate::Output::Json(response))
}
