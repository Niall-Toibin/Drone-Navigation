use serde::{Serialize, Deserialize};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct JsonCommand {
    pub command: String,
    pub value: Option<String>,
}
