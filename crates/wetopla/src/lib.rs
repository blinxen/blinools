mod application;
mod event_loop;
mod project;
mod task;
mod task_store;
mod widgets;

use anyhow::Context;
use application::TodoApp;
use project::ProjectContainer;
use task_store::TaskStore;

use terminal::Session;

#[tokio::main]
pub async fn run(config_file: Option<&str>) -> anyhow::Result<()> {
    let config = blinools_config::parse_config(config_file)?.wetopla;
    let state_dir = blinools_config::state_dir("wetopla")?;
    blinools_config::create_dir(&state_dir).context("creating the Wetopla state directory")?;
    let mut task_store = TaskStore::open(&state_dir).await?;
    let projects = ProjectContainer::new(task_store.projects().await?);

    let mut session = Session::enter()?;
    Ok(
        TodoApp::new(projects, task_store, config, &mut session, state_dir)
            .run()
            .await?,
    )
}
