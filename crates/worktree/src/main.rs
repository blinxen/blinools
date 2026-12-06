use blinools_config::Options;
use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;

#[derive(Parser)]
#[command(
    version,
    about = "Common git worktree operations used during development."
)]
struct Cli {
    #[command(subcommand)]
    command: worktree::Command,

    #[command(flatten)]
    options: Options,
}

fn main() -> anyhow::Result<()> {
    CompleteEnv::with_factory(Cli::command).complete();

    let args = Cli::parse();
    args.options.init_logging();
    worktree::run(args.command, args.options.config_file())
}
