mod application;
mod event_loop;
mod project;
mod task;
mod widgets;

use application::{TodoApp, load_projects};

use terminal::Session;

#[tokio::main]
pub async fn run(config_file: Option<&str>) -> anyhow::Result<()> {
    let config = blinools_config::parse_config(config_file)?.wetopla;
    let data_directory = blinools_config::state_dir("wetopla")?;
    let projects = load_projects(&data_directory)?;

    let mut session = Session::enter()?;
    Ok(TodoApp::new(data_directory, projects, config, &mut session)
        .run()
        .await?)
}
