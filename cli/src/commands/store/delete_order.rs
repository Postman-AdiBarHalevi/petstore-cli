use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
    #[arg(long = "order-id", help = "ID of the order that needs to be deleted")]
    order_id: Option<i64>,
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
    let params = input::Params::parse(args.params.as_deref(), &["orderId"])?;
    input::require(&[(
        "--order-id",
        params.has("orderId") || args.order_id.is_some(),
    )])?;
    let order_id = params
        .scalar("orderId", args.order_id)?
        .ok_or_else(|| input::missing_parameter("orderId", "--order-id"))?;
    crate::error::sending("DELETE");
    let response = client.store_delete_order(order_id).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
