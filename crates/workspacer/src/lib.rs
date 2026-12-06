mod app;
mod buffer;
mod terminal;
mod utils;
mod workspaces;

use anyhow::Context;
use app::App;
use crossterm::event::{self, Event, KeyEvent};

fn set_panic_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        terminal::restore_terminal().expect("Could no restore terminal");
        hook(info);
    }));
}

pub fn run(config_file: Option<&str>) -> anyhow::Result<()> {
    let mut config = blinools_config::parse_config(config_file)?.workspacer;
    let workspace_list = config
        .workspaces
        .take()
        .context("set workspacer.workspaces in blinools.toml")?;
    set_panic_hook();
    terminal::prepare_terminal()?;
    let mut app = App::new(config, workspace_list);
    loop {
        if app.quit {
            break;
        }

        app.render()?;
        if let Event::Key(KeyEvent {
            code, modifiers, ..
        }) = event::read()?
        {
            app.handle_key_event(code, modifiers)?;
        }
    }
    terminal::restore_terminal()?;

    Ok(())
}
