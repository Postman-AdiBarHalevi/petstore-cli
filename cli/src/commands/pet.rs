use clap::Subcommand;

use crate::error::CliError;
use crate::layout::Layout;

mod add;
mod delete;
mod find_pets_by_status;
mod find_pets_by_tags;
mod get_pet_by_id;
mod update;
mod update_pet_with_form;
mod upload_file;

#[derive(Subcommand)]
pub enum Command {
    #[command(name = "add", about = "Add a new pet to the store")]
    Add(add::Args),
    #[command(name = "update", about = "Update an existing pet")]
    Update(update::Args),
    #[command(name = "find-pets-by-status", about = "Finds Pets by status")]
    FindPetsByStatus(find_pets_by_status::Args),
    #[command(name = "find-pets-by-tags", about = "Finds Pets by tags")]
    FindPetsByTags(find_pets_by_tags::Args),
    #[command(name = "get-pet-by-id", about = "Find pet by ID")]
    GetPetById(get_pet_by_id::Args),
    #[command(
        name = "update-pet-with-form",
        about = "Updates a pet in the store with form data"
    )]
    UpdatePetWithForm(update_pet_with_form::Args),
    #[command(name = "delete", about = "Deletes a pet")]
    Delete(delete::Args),
    #[command(name = "upload-file", about = "uploads an image")]
    UploadFile(upload_file::Args),
}

impl Command {
    pub async fn run(self, client: &impl crate::Api) -> Result<crate::Output, CliError> {
        match self {
            Self::Add(args) => add::run(args, client).await,
            Self::Update(args) => update::run(args, client).await,
            Self::FindPetsByStatus(args) => find_pets_by_status::run(args, client).await,
            Self::FindPetsByTags(args) => find_pets_by_tags::run(args, client).await,
            Self::GetPetById(args) => get_pet_by_id::run(args, client).await,
            Self::UpdatePetWithForm(args) => update_pet_with_form::run(args, client).await,
            Self::Delete(args) => delete::run(args, client).await,
            Self::UploadFile(args) => upload_file::run(args, client).await,
        }
    }

    /// The sets of credentials the command can use: it needs all of one set.
    pub fn credentials(&self) -> &'static [&'static [crate::Credential]] {
        match self {
            Self::Add(_) => &[],
            Self::Update(_) => &[],
            Self::FindPetsByStatus(_) => &[],
            Self::FindPetsByTags(_) => &[],
            Self::GetPetById(_) => &[],
            Self::UpdatePetWithForm(_) => &[],
            Self::Delete(_) => &[],
            Self::UploadFile(_) => &[],
        }
    }

    /// What the command tells the printer about its result: its output fields, the ones `--properties` named, and
    /// its table columns.
    pub fn layout(&self) -> Layout {
        match self {
            Self::Add(args) => add::layout(args),
            Self::Update(args) => update::layout(args),
            Self::FindPetsByStatus(args) => find_pets_by_status::layout(args),
            Self::FindPetsByTags(args) => find_pets_by_tags::layout(args),
            Self::GetPetById(args) => get_pet_by_id::layout(args),
            Self::UpdatePetWithForm(args) => update_pet_with_form::layout(args),
            Self::Delete(args) => delete::layout(args),
            Self::UploadFile(args) => upload_file::layout(args),
        }
    }

    /// Whether the command sends one request and prints its response, which `--format http` shows.
    pub fn sends_one_request(&self) -> bool {
        match self {
            Self::Add(_) => true,
            Self::Update(_) => true,
            Self::FindPetsByStatus(_) => true,
            Self::FindPetsByTags(_) => true,
            Self::GetPetById(_) => true,
            Self::UpdatePetWithForm(_) => true,
            Self::Delete(_) => true,
            Self::UploadFile(_) => true,
        }
    }
}
