use blinools_config::Options;
use clap::Parser;

#[derive(Parser)]
#[command(about = "Find and open workspaces in an interactive terminal.")]
struct Cli {
    #[command(flatten)]
    options: Options,
}

fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    args.options.init_logging();
    workspacer::run(args.options.config_file())
}
