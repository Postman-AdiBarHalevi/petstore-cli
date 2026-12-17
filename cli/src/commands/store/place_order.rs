use clap::Args as ClapArgs;

use petstore_sdk::Order;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

const FIELDS: &[&str] = &["id", "petId", "quantity", "shipDate", "status", "complete"];

#[derive(ClapArgs)]
#[command(
    after_help = "Output fields:\n  id  petId  quantity  shipDate  status  complete\n\nDocs: http://swagger.io"
)]
pub struct Args {
    #[arg(
        long = "body",
        visible_alias = "json",
        value_name = "JSON",
        help = "JSON request body (use `-` to read from stdin)"
    )]
    body: Option<String>,
    #[arg(long = "id", value_name = "INTEGER")]
    id: Option<String>,
    #[arg(long = "pet-id", value_name = "INTEGER")]
    pet_id: Option<String>,
    #[arg(long = "quantity", value_name = "INTEGER")]
    quantity: Option<String>,
    #[arg(long = "ship-date", value_name = "TEXT")]
    ship_date: Option<String>,
    #[arg(long = "status", value_name = "TEXT", value_parser = ["placed", "approved", "delivered"], help = "Order Status")]
    status: Option<String>,
    #[arg(long = "complete", value_name = "BOOL")]
    complete: Option<String>,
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
    let merged_body = input::merge_body(
        "body/--json",
        args.body,
        true,
        vec![
            ("id", "integer", false, args.id.iter().cloned().collect()),
            (
                "petId",
                "integer",
                false,
                args.pet_id.iter().cloned().collect(),
            ),
            (
                "quantity",
                "integer",
                false,
                args.quantity.iter().cloned().collect(),
            ),
            (
                "shipDate",
                "text",
                false,
                args.ship_date.iter().cloned().collect(),
            ),
            (
                "status",
                "text",
                false,
                args.status.iter().cloned().collect(),
            ),
            (
                "complete",
                "boolean",
                false,
                args.complete.iter().cloned().collect(),
            ),
        ],
        &[],
        false,
        input::unmet(&[]),
    )?;
    let body: Option<Order> = input::typed_json("body/--json", merged_body, true, "{\"$ref\":\"#/$defs/m1\",\"$defs\":{\"m1\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"petId\":{\"type\":\"integer\"},\"quantity\":{\"type\":\"integer\"},\"shipDate\":{\"type\":\"string\"},\"status\":{\"enum\":[\"placed\",\"approved\",\"delivered\"]},\"complete\":{\"type\":\"boolean\"}}}}}")?;
    crate::error::sending("POST");
    let response = client.store_place_order(body.as_ref()).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
