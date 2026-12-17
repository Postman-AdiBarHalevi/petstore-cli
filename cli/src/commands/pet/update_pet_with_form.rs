use clap::Args as ClapArgs;

use petstore_sdk::UpdatePetWithFormQueryRequest;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
    #[arg(long = "pet-id", help = "ID of pet that needs to be updated")]
    pet_id: Option<i64>,
    #[arg(long = "name", help = "Name of pet that needs to be updated")]
    name: Option<String>,
    #[arg(long = "status", help = "Status of pet that needs to be updated")]
    status: Option<String>,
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
    let params = input::Params::parse(args.params.as_deref(), &["petId", "name", "status"])?;
    input::require(&[("--pet-id", params.has("petId") || args.pet_id.is_some())])?;
    let pet_id = params
        .scalar("petId", args.pet_id)?
        .ok_or_else(|| input::missing_parameter("petId", "--pet-id"))?;
    let request = UpdatePetWithFormQueryRequest {
        name: params.scalar("name", args.name)?,
        status: params.scalar("status", args.status)?,
    };
    crate::error::sending("POST");
    let response = client.pet_update_pet_with_form(pet_id, &request).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
