use clap::Args as ClapArgs;

use petstore_sdk::UpdatePetWithFormQueryRequest;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

const FIELDS: &[&str] = &[
    "id",
    "name",
    "category",
    "category.id",
    "category.name",
    "photoUrls",
    "tags",
    "status",
];

#[derive(ClapArgs)]
#[command(
    after_help = "Output fields:\n  id  name  category  category.id  category.name  photoUrls  tags  status"
)]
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
    let params = input::Params::parse(args.params.as_deref(), &["petId", "name", "status"])?;
    let pet_id = params
        .scalar("petId", args.pet_id)?
        .ok_or_else(|| input::missing_parameter("petId", "--pet-id"))?;
    let request = UpdatePetWithFormQueryRequest {
        name: params.scalar("name", args.name)?,
        status: params.scalar("status", args.status)?,
    };
    let response = client.pet_update_pet_with_form(pet_id, &request).await?;
    Ok(crate::Output::Json(response))
}
