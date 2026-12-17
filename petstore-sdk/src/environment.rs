use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Environment {
    #[serde(rename = "default")]
    #[default]
    Default,
}

impl Environment {
    pub fn url(&self) -> &'static str {
        match self {
            Environment::Default => "https://swagger/api/v3",
        }
    }
}
