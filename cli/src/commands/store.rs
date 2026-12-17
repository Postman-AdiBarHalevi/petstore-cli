use clap::Subcommand;

use crate::error::CliError;
use crate::layout::Layout;

mod delete_order;
mod get_inventory;
mod get_order_by_id;
mod place_order;

#[derive(Subcommand)]
pub enum Command {
    #[command(name = "get-inventory", about = "Returns pet inventories by status")]
    GetInventory(get_inventory::Args),
    #[command(name = "place-order", about = "Place an order for a pet")]
    PlaceOrder(place_order::Args),
    #[command(name = "get-order-by-id", about = "Find purchase order by ID")]
    GetOrderById(get_order_by_id::Args),
    #[command(name = "delete-order", about = "Delete purchase order by ID")]
    DeleteOrder(delete_order::Args),
}

impl Command {
    pub async fn run(self, client: &impl crate::Api) -> Result<crate::Output, CliError> {
        match self {
            Self::GetInventory(args) => get_inventory::run(args, client).await,
            Self::PlaceOrder(args) => place_order::run(args, client).await,
            Self::GetOrderById(args) => get_order_by_id::run(args, client).await,
            Self::DeleteOrder(args) => delete_order::run(args, client).await,
        }
    }

    /// The sets of credentials the command can use: it needs all of one set.
    pub fn credentials(&self) -> &'static [&'static [crate::Credential]] {
        match self {
            Self::GetInventory(_) => &[&[crate::Credential::ApiKey]],
            Self::PlaceOrder(_) => &[],
            Self::GetOrderById(_) => &[],
            Self::DeleteOrder(_) => &[],
        }
    }

    /// What the command tells the printer about its result: its output fields, the ones `--properties` named, and
    /// its table columns.
    pub fn layout(&self) -> Layout {
        match self {
            Self::GetInventory(args) => get_inventory::layout(args),
            Self::PlaceOrder(args) => place_order::layout(args),
            Self::GetOrderById(args) => get_order_by_id::layout(args),
            Self::DeleteOrder(args) => delete_order::layout(args),
        }
    }

    /// Whether the command sends one request and prints its response, which `--format http` shows.
    pub fn sends_one_request(&self) -> bool {
        match self {
            Self::GetInventory(_) => true,
            Self::PlaceOrder(_) => true,
            Self::GetOrderById(_) => true,
            Self::DeleteOrder(_) => true,
        }
    }
}
