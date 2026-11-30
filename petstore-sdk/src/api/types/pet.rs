pub use crate::prelude::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct Pet {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(default)]
    #[serde(with = "crate::core::number_serializers::int::option")]
    pub id: Option<i64>,
    #[serde(default)]
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<Category>,
    #[serde(rename = "photoUrls")]
    #[serde(default)]
    pub photo_urls: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<Tag>>,
    /// pet status in the store
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<PetStatus>,
}

impl Pet {
    pub fn builder() -> PetBuilder {
        <PetBuilder as Default>::default()
    }
}

#[derive(Clone, PartialEq, Default, Debug)]
#[non_exhaustive]
pub struct PetBuilder {
    id: Option<i64>,
    name: Option<String>,
    category: Option<Category>,
    photo_urls: Option<Vec<String>>,
    tags: Option<Vec<Tag>>,
    status: Option<PetStatus>,
}

impl PetBuilder {
    pub fn id(mut self, value: i64) -> Self {
        self.id = Some(value);
        self
    }

    pub fn name(mut self, value: impl Into<String>) -> Self {
        self.name = Some(value.into());
        self
    }

    pub fn category(mut self, value: Category) -> Self {
        self.category = Some(value);
        self
    }

    pub fn photo_urls(mut self, value: Vec<String>) -> Self {
        self.photo_urls = Some(value);
        self
    }

    pub fn tags(mut self, value: Vec<Tag>) -> Self {
        self.tags = Some(value);
        self
    }

    pub fn status(mut self, value: PetStatus) -> Self {
        self.status = Some(value);
        self
    }

    /// Consumes the builder and constructs a [`Pet`].
    /// This method will fail if any of the following fields are not set:
    /// - [`name`](PetBuilder::name)
    /// - [`photo_urls`](PetBuilder::photo_urls)
    pub fn build(self) -> Result<Pet, BuildError> {
        Ok(Pet {
            id: self.id,
            name: self.name.ok_or_else(|| BuildError::missing_field("name"))?,
            category: self.category,
            photo_urls: self
                .photo_urls
                .ok_or_else(|| BuildError::missing_field("photo_urls"))?,
            tags: self.tags,
            status: self.status,
        })
    }
}
