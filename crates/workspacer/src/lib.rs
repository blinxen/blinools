mod app;
mod workspaces;

use anyhow::Context;
use app::App;
use crossterm::cursor::SetCursorStyle;
use crossterm::event::{self, Event, KeyEvent};

use terminal::Session;

pub fn run(config_file: Option<&str>) -> anyhow::Result<()> {
    let mut config = blinools_config::parse_config(config_file)?.workspacer;
    let workspace_list = config
        .workspaces
        .take()
        .context("set workspacer.workspaces in blinools.toml")?;
    let mut session = Session::enter()?;
    session.cursor_style(SetCursorStyle::BlinkingBar)?;
    let mut app = App::new(config, workspace_list, &mut session);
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
    session.suspend()?;

    Ok(())
}
