use std::path::PathBuf;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub command: String,
    pub edit_command: String,
    pub workspaces: Option<PathBuf>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            command: String::from("/usr/bin/vim"),
            edit_command: String::from("/usr/bin/vim"),
            workspaces: None,
        }
    }
}
