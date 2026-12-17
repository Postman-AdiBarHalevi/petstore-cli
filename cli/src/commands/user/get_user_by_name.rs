use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

const FIELDS: &[&str] = &[
    "id",
    "username",
    "firstName",
    "lastName",
    "email",
    "password",
    "phone",
    "userStatus",
];

#[derive(ClapArgs)]
#[command(
    after_help = "Output fields:\n  id  username  firstName  lastName  email  password  phone  userStatus\n\nDocs: http://swagger.io"
)]
pub struct Args {
    #[arg(long = "username", help = "The name that needs to be fetched.")]
    username: Option<String>,
    #[arg(
        long = "params",
        value_name = "JSON",
        help = "Additional parameters as JSON (overrides individual flags)"
    )]
    params: Option<String>,
    #[arg(long = "properties", value_name = "FIELDS", value_delimiter = ',', value_parser = clap::builder::PossibleValuesParser::new(FIELDS.iter().copied()), hide_possible_values = true, help = "Fields to print, comma-separated (see the output fields)")]
    properties: Vec<String>,
}

/// What the command tells the printer about its result.
pub fn layout(args: &Args) -> Layout {
    Layout {
        fields: FIELDS,
        properties: args.properties.clone(),
        ..Layout::default()
    }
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
    crate::error::sending("GET");
    let response = client.user_get_user_by_name(&username).await?;
    crate::error::sent();
    Ok(crate::Output::Text(response))
}
