use clap::Args as ClapArgs;

use petstore_sdk::FindPetsByStatusQueryRequest;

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

const STATUS_VALUES: &[&str] = &["available", "pending", "sold"];

#[derive(ClapArgs)]
#[command(
    after_help = "Output fields:\n  id  name  category  category.id  category.name  photoUrls  tags  status\n\nDocs: http://swagger.io"
)]
pub struct Args {
    #[arg(long = "status", value_parser = clap::builder::PossibleValuesParser::new(STATUS_VALUES.iter().copied()), help = "Status values that need to be considered for filter")]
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
    let params = input::Params::parse(args.params.as_deref(), &["status"])?;
    let request = FindPetsByStatusQueryRequest {
        status: input::choice(
            "status",
            params.scalar("status", args.status)?,
            STATUS_VALUES,
        )?
        .map(|word| input::variant("status", word))
        .transpose()?,
    };
    crate::error::sending("GET");
    let response = client.pet_find_pets_by_status(&request).await?;
    crate::error::sent();
    Ok(crate::Output::Text(response))
}
