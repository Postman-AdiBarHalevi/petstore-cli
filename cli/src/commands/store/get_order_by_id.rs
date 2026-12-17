use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

const FIELDS: &[&str] = &["id", "petId", "quantity", "shipDate", "status", "complete"];

#[derive(ClapArgs)]
#[command(
    after_help = "Output fields:\n  id  petId  quantity  shipDate  status  complete\n\nDocs: http://swagger.io"
)]
pub struct Args {
    #[arg(long = "order-id", help = "ID of order that needs to be fetched")]
    order_id: Option<i64>,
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
    let params = input::Params::parse(args.params.as_deref(), &["orderId"])?;
    input::require(&[(
        "--order-id",
        params.has("orderId") || args.order_id.is_some(),
    )])?;
    let order_id = params
        .scalar("orderId", args.order_id)?
        .ok_or_else(|| input::missing_parameter("orderId", "--order-id"))?;
    crate::error::sending("GET");
    let response = client.store_get_order_by_id(order_id).await?;
    crate::error::sent();
    Ok(crate::Output::Text(response))
}
