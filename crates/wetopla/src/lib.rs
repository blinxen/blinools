mod application;
mod buffer;
mod event_loop;
mod project;
mod task;
mod terminal;
mod utils;
mod widgets;

use application::{TodoApp, load_projects};

fn set_panic_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = terminal::restore_terminal();
        hook(info);
    }));
}

#[tokio::main]
pub async fn run(config_file: Option<&str>) -> anyhow::Result<()> {
    let config = blinools_config::parse_config(config_file)?.wetopla;
    let data_directory = blinools_config::state_dir("wetopla")?;
    let projects = load_projects(&data_directory)?;

    set_panic_hook();
    let result = match terminal::prepare_terminal() {
        Ok(()) => {
            let mut app = TodoApp::new(data_directory, projects, config);
            app.run().await
        }
        Err(error) => Err(error),
    };
    let cleanup = terminal::restore_terminal();
    Ok(result.and(cleanup)?)
}
