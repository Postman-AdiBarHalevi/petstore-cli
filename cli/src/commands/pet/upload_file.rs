use clap::Args as ClapArgs;

use petstore_sdk::UploadFileRequest;

use crate::error::CliError;
use crate::input;
use crate::layout::Layout;

const FIELDS: &[&str] = &["code", "type", "message"];

#[derive(ClapArgs)]
#[command(after_help = "Output fields:\n  code  type  message\n\nDocs: http://swagger.io")]
pub struct Args {
    #[arg(long = "pet-id", help = "ID of pet to update")]
    pet_id: Option<i64>,
    #[arg(long = "additional-metadata", help = "Additional Metadata")]
    additional_metadata: Option<String>,
    #[arg(
        long = "file",
        value_name = "PATH|@PATH|-",
        help = "Request body (Content-Type: application/octet-stream). Accepts:\n  PATH, @PATH     read the file\n  -, @-           read standard input\n  \\@PATH          read a file whose name starts with @\n  @file://PATH    read the file, which must be UTF-8\n  @data://PATH    send the file base64-encoded"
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
    let params = input::Params::parse(args.params.as_deref(), &["petId", "additionalMetadata"])?;
    input::require(&[("--pet-id", params.has("petId") || args.pet_id.is_some())])?;
    let pet_id = params
        .scalar("petId", args.pet_id)?
        .ok_or_else(|| input::missing_parameter("petId", "--pet-id"))?;
    let request = UploadFileRequest {
        additional_metadata: params.scalar("additionalMetadata", args.additional_metadata)?,
        body: args
            .body
            .as_deref()
            .map(|source| input::body_bytes("file", source))
            .transpose()?,
    };
    crate::error::sending("POST");
    let response = client.pet_upload_file(pet_id, &request).await?;
    crate::error::sent();
    Ok(crate::Output::Json(response))
}
