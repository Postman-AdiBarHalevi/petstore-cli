use clap::Args as ClapArgs;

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
    after_help = "Output fields:\n  id  name  category  category.id  category.name  photoUrls  tags  status\n\nDocs: http://swagger.io"
)]
pub struct Args {
    #[arg(
        long = "body",
        visible_alias = "json",
        value_name = "JSON",
        help = "Update an existent pet in the store"
    )]
    body: Option<String>,
    #[arg(long = "id", value_name = "INTEGER")]
    id: Option<String>,
    #[arg(long = "name", value_name = "TEXT")]
    name: Option<String>,
    #[arg(long = "category", value_name = "JSON")]
    category: Option<String>,
    #[arg(long = "photo-urls", value_name = "TEXT")]
    photo_urls: Vec<String>,
    #[arg(long = "tags", value_name = "JSON")]
    tags: Option<String>,
    #[arg(long = "status", value_name = "TEXT", value_parser = ["available", "pending", "sold"], help = "pet status in the store")]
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
    input::params_object(args.params.as_deref(), &[])?;
    let merged_body = input::merge_body(
        "body/--json",
        args.body,
        true,
        vec![
            ("id", "integer", false, args.id.iter().cloned().collect()),
            ("name", "text", false, args.name.iter().cloned().collect()),
            (
                "category",
                "json",
                false,
                args.category.iter().cloned().collect(),
            ),
            ("photoUrls", "text", true, args.photo_urls.clone()),
            ("tags", "json", false, args.tags.iter().cloned().collect()),
            (
                "status",
                "text",
                false,
                args.status.iter().cloned().collect(),
            ),
        ],
        &[
            ("name", "--name", false),
            ("photoUrls", "--photo-urls", false),
        ],
        true,
        input::unmet(&[]),
    )?;
    let body: serde_json::Value = input::typed_json("body/--json", merged_body, true, "{\"$ref\":\"#/$defs/m1\",\"$defs\":{\"m2\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"name\":{\"type\":\"string\"}}},\"m3\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"name\":{\"type\":\"string\"}}},\"m1\":{\"type\":\"object\",\"properties\":{\"id\":{\"type\":\"integer\"},\"name\":{\"type\":\"string\"},\"category\":{\"$ref\":\"#/$defs/m2\"},\"photoUrls\":{\"type\":\"array\",\"items\":{\"type\":\"string\"}},\"tags\":{\"type\":\"array\",\"items\":{\"$ref\":\"#/$defs/m3\"}},\"status\":{\"enum\":[\"available\",\"pending\",\"sold\"]}},\"required\":[\"name\",\"photoUrls\"]}}}")?
        .ok_or_else(|| input::missing("body/--json", true))?;
    crate::error::sending("PUT");
    let response = client.pet_update(&body).await?;
    crate::error::sent();
    Ok(crate::Output::Text(response))
}
