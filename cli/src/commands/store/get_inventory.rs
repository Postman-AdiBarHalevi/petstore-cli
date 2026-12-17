use clap::Args as ClapArgs;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

#[derive(ClapArgs)]
#[command(after_help = "Docs: http://swagger.io")]
pub struct Args {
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
    input::params_object(args.params.as_deref(), &[])?;
    crate::error::sending("GET");
    let response = client.store_get_inventory().await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
