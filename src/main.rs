#[cfg(feature = "man")]
mod man;

use anyhow::Context;
use blinools_config::Options;
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::{CompleteEnv, Shell, env::Shells};

#[derive(Parser)]
#[command(
    name = "blinools",
    about = "Run blinxen's command-line utilities.",
    after_long_help = "Examples:\n  blinools worktree wip fix-login\n  blinools sandbox create\n  blinools --config ./sandbox.toml sandbox create work\n  blinools completions bash",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[command(flatten)]
    options: Options,
}

#[derive(Subcommand)]
enum Commands {
    /// Common git worktree operations used during development.
    #[command(
        after_long_help = "Examples:\n  blinools worktree wip fix-login\n  blinools worktree review fix-login"
    )]
    Worktree {
        #[command(subcommand)]
        command: worktree::Command,
    },

    /// Create and manage Linux microVM sandboxes.
    ///
    /// All sandbox commands require an interactive terminal on standard input.
    /// To create a sandbox, set kernel, rootfs, memory_mb and cpus in the configuration.
    #[command(
        after_long_help = "Examples:\n  blinools sandbox ps\n  blinools sandbox create work\n  blinools sandbox shutdown work"
    )]
    Sandbox {
        #[command(subcommand)]
        command: sandbox::Command,
    },

    /// Plan weekly tasks by project in an interactive terminal.
    Wetopla,

    /// Find and open workspaces in an interactive terminal.
    Workspacer,

    /// Generate shell completion registration scripts.
    ///
    /// Source the output in the selected shell to enable dynamic completion.
    #[command(
        after_long_help = "Examples:\n  source <(blinools completions bash)\n  source <(blinools completions zsh)\n  blinools completions fish | source"
    )]
    Completions {
        #[arg(value_enum)]
        shell: Shell,
    },

    #[cfg(feature = "man")]
    #[command(hide = true)]
    Man { directory: std::path::PathBuf },
}

fn main() -> Result<(), anyhow::Error> {
    CompleteEnv::with_factory(Cli::command).complete();

    let args = Cli::parse();
    args.options.init_logging();

    match args.command {
        Commands::Worktree { command } => worktree::run(command, args.options.config_file())?,
        Commands::Sandbox { command } => sandbox::run(command, args.options.config_file())?,
        Commands::Wetopla => {
            wetopla::run(args.options.config_file()).context("running the weekly task planner")?
        }
        Commands::Workspacer => {
            workspacer::run(args.options.config_file()).context("running the workspace manager")?
        }
        Commands::Completions { shell } => {
            let shell = shell.to_string();
            let shells = Shells::builtins();
            let completer = shells
                .completer(&shell)
                .with_context(|| format!("no completion support for `{shell}`"))?;
            let name = Cli::command().get_name().to_string();

            completer
                .write_registration("COMPLETE", &name, &name, &name, &mut std::io::stdout())
                .context("generating the completion script")?;
        }
        #[cfg(feature = "man")]
        Commands::Man { directory } => man::generate(Cli::command(), &directory)?,
    };

    Ok(())
}
