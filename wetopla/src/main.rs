mod application;
mod buffer;
mod event_loop;
mod project;
mod task;
mod terminal;
mod utils;
mod widgets;

use application::TodoApp;

fn set_panic_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = terminal::restore_terminal();
        hook(info);
    }));
}

#[tokio::main]
async fn main() -> Result<(), std::io::Error> {
    set_panic_hook();
    let result = match terminal::prepare_terminal() {
        Ok(()) => {
            let mut app = TodoApp::new();
            app.import_projects();
            app.run().await
        }
        Err(error) => Err(error),
    };
    let cleanup = terminal::restore_terminal();
    result.and(cleanup)
}
