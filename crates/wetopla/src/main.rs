use blinools_config::Options;
use clap::Parser;

#[derive(Parser)]
#[command(about = "Plan weekly tasks by project in an interactive terminal.")]
struct Cli {
    #[command(flatten)]
    options: Options,
}

fn main() -> anyhow::Result<()> {
    let args = Cli::parse();
    args.options.init_logging();
    wetopla::run(args.options.config_file())
}
