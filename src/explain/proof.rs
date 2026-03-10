use serde::{Serialize, Deserialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct SafetyCertificate {
    pub function: String,
    pub rules_checked: Vec<String>,
    pub status: String,
}

impl SafetyCertificate {
    pub fn new(function: &str, rules_checked: Vec<&str>) -> Self {
        SafetyCertificate {
            function: function.to_string(),
            rules_checked: rules_checked.into_iter().map(|s| s.to_string()).collect(),
            status: "safe".to_string(),
        }
    }
}
