use serde::{Serialize, Deserialize};

// For parsing Json
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct JsonCommand {
    pub command: String,
    pub value: Option<String>,
}

// Cobot State client to server
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct CobotState {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub status: String,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Controller {
    pub id: String,
    pub command: String,
    pub reasoning: Option<String>
}