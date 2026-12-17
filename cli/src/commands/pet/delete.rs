use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
    #[arg(long = "pet-id", help = "Pet id to delete")]
    pet_id: Option<i64>,
    #[arg(
        long = "api-key-2",
        help = "--api-key is reserved by the CLI, so this parameter is --api-key-2"
    )]
    api_key_2: Option<String>,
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
    let params = input::Params::parse(args.params.as_deref(), &["petId", "api_key"])?;
    input::require(&[("--pet-id", params.has("petId") || args.pet_id.is_some())])?;
    let pet_id = params
        .scalar("petId", args.pet_id)?
        .ok_or_else(|| input::missing_parameter("petId", "--pet-id"))?;
    let api_key_2 = input::header_value(params.scalar("api_key", args.api_key_2)?)?;
    crate::error::sending("DELETE");
    let response = client.pet_delete(pet_id, api_key_2).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
