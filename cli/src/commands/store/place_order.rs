use clap::Args as ClapArgs;

use petstore_sdk::Order;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

const FIELDS: &[&str] = &["id", "petId", "quantity", "shipDate", "status", "complete"];

#[derive(ClapArgs)]
#[command(after_help = "Output fields:\n  id  petId  quantity  shipDate  status  complete")]
pub struct Args {
    #[arg(
        long = "body",
        visible_alias = "json",
        value_name = "JSON",
        help = "JSON request body (use `-` to read from stdin)"
    )]
    body: Option<String>,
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
    input::params_object(args.params.as_deref(), &[])?;
    let body: Option<Order> = input::typed_json("body/--json", args.body, true, "{\"$ref\":\"#/$defs/m1\",\"$defs\":{\"m1\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"petId\":{\"type\":\"integer\"},\"quantity\":{\"type\":\"integer\"},\"shipDate\":{\"type\":\"string\"},\"status\":{\"enum\":[\"placed\",\"approved\",\"delivered\"]},\"complete\":{\"type\":\"boolean\"}}}}}")?;
    let response = client.store_place_order(body.as_ref()).await?;
    Ok(crate::Output::Json(response))
}
