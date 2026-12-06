use serde::Deserialize;

#[derive(Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub edit_command: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            edit_command: String::from("/usr/bin/vim"),
        }
    }
}
