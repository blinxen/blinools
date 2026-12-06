use blinools_config::Options;
use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;

#[derive(Parser)]
#[command(version, about = "Create and manage Linux microVM sandboxes.")]
struct Cli {
    #[command(subcommand)]
    command: sandbox::Command,

    #[command(flatten)]
    options: Options,
}

fn main() -> anyhow::Result<()> {
    CompleteEnv::with_factory(Cli::command).complete();

    let args = Cli::parse();
    args.options.init_logging();
    sandbox::run(args.command, args.options.config_file())
}
