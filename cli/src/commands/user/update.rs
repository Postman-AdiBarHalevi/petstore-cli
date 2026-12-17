use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
    #[arg(long = "username", help = "name that needs to be updated")]
    username: Option<String>,
    #[arg(
        long = "body",
        visible_alias = "json",
        value_name = "JSON",
        help = "Update an existent user in the store"
    )]
    body: Option<String>,
    #[arg(long = "id", value_name = "INTEGER")]
    id: Option<String>,
    #[arg(long = "username-2", value_name = "TEXT")]
    username_2: Option<String>,
    #[arg(long = "first-name", value_name = "TEXT")]
    first_name: Option<String>,
    #[arg(long = "last-name", value_name = "TEXT")]
    last_name: Option<String>,
    #[arg(long = "email", value_name = "TEXT")]
    email: Option<String>,
    #[arg(long = "password", value_name = "TEXT")]
    password: Option<String>,
    #[arg(long = "phone", value_name = "TEXT")]
    phone: Option<String>,
    #[arg(long = "user-status", value_name = "INTEGER", help = "User Status")]
    user_status: Option<String>,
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
    let merged_body = input::merge_body(
        "body/--json",
        args.body,
        true,
        vec![
            ("id", "integer", false, args.id.iter().cloned().collect()),
            (
                "username",
                "text",
                false,
                args.username_2.iter().cloned().collect(),
            ),
            (
                "firstName",
                "text",
                false,
                args.first_name.iter().cloned().collect(),
            ),
            (
                "lastName",
                "text",
                false,
                args.last_name.iter().cloned().collect(),
            ),
            ("email", "text", false, args.email.iter().cloned().collect()),
            (
                "password",
                "text",
                false,
                args.password.iter().cloned().collect(),
            ),
            ("phone", "text", false, args.phone.iter().cloned().collect()),
            (
                "userStatus",
                "integer",
                false,
                args.user_status.iter().cloned().collect(),
            ),
        ],
        &[],
        false,
        input::unmet(&[(
            "--username",
            params.has("username") || args.username.is_some(),
        )]),
    )?;
    let username = input::path_segment(
        "username",
        &params
            .scalar("username", args.username)?
            .ok_or_else(|| input::missing_parameter("username", "--username"))?,
    )?;
    let body: Option<serde_json::Value> = input::typed_json("body/--json", merged_body, true, "{\"$ref\":\"#/$defs/m1\",\"$defs\":{\"m1\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"username\":{\"type\":\"string\"},\"firstName\":{\"type\":\"string\"},\"lastName\":{\"type\":\"string\"},\"email\":{\"type\":\"string\"},\"password\":{\"type\":\"string\"},\"phone\":{\"type\":\"string\"},\"userStatus\":{\"type\":\"integer\"}}}}}")?;
    crate::error::sending("PUT");
    let response = client.user_update(&username, body.as_ref()).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
