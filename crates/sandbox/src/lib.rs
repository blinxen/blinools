mod cgroup;
mod console;
mod events;
mod fs;
mod network;
mod process;

mod hypervisor;

use ::config::{create_dir, lock::FileLock, name, sandbox as config};

use std::{
    ffi::OsStr,
    io::{IsTerminal, Write},
    path::{Path, PathBuf},
    process::ExitStatus,
};

use anyhow::Context;
use clap::Subcommand;
use clap_complete::{
    PathCompleter,
    engine::{ArgValueCompleter, CompletionCandidate},
};
use garde::Validate;
use tabled::{Table, Tabled};

use cgroup::CGroup;
use config::{CliOverrides, FsShare, GitAction};
use console::{Console, ConsoleExit};
use fs::{FsMount, share_pid_path, share_socket_path};
use hypervisor::VmConfig;
use name::Name;

// On Linux we can't have a bigger path length
const MAX_SOCKET_PATH_LENGTH: usize = 107;

const COMMAND_NAME: &str = "sandbox";

fn runtime_dir() -> PathBuf {
    ::config::runtime_dir(COMMAND_NAME)
}

fn lock_path(name: &Name) -> PathBuf {
    runtime_dir().join(format!("{name}.lock"))
}

fn state_dir() -> anyhow::Result<PathBuf> {
    ::config::state_dir(COMMAND_NAME)
}

#[derive(Subcommand)]
pub enum Command {
    /// List all sandboxes and their state.
    Ps,
    /// Create and start a sandbox.
    ///
    /// The command stays attached to the console until the guest shuts down.
    /// It reuses a stopped sandbox's rootfs overlay unless --recreate is passed.
    #[command(
        after_long_help = "Examples:\n  blinools sandbox create work\n  blinools sandbox create work --share .\n  blinools sandbox create work --share source:.:ro\n  blinools sandbox create work --recreate --delete-after-shutdown"
    )]
    Create {
        /// Add a filesystem share.
        ///
        /// This option can be repeated. Supported forms are PATH, PATH:rw, PATH:ro,
        /// NAME:PATH:rw and NAME:PATH:ro. Shares are read-write by default.
        /// Unnamed shares take their name from the directory. Paths are relative
        /// to the working directory and cannot contain colons. This option replaces
        /// all settings of a configured share with the same name.
        #[arg(short = 's', long = "share", value_parser = config::parse_share, add = ArgValueCompleter::new(PathCompleter::dir()))]
        shares: Vec<FsShare>,
        /// Specify the sandbox name.
        ///
        /// This overrides the name from the configuration. Fails if a sandbox with
        /// this name is already running.
        #[arg(add = ArgValueCompleter::new(complete_sandbox_name))]
        name: Option<Name>,
        /// Recreate the sandbox from the configured rootfs.
        ///
        /// This discards the existing rootfs overlay and all changes stored in it.
        #[arg(long = "recreate", default_value_t = false)]
        recreate: bool,
        /// Delete the sandbox after it shuts down.
        #[arg(long = "delete-after-shutdown", default_value_t = false)]
        delete_after_shutdown: bool,
        /// Mount all shares read-only, overriding the configuration.
        #[arg(long = "read-only", default_value_t = false)]
        read_only: bool,
        /// Disable hidden-path masking.
        ///
        /// Access to these paths depends on read_only, read_only_paths, git_action
        /// and host permissions.
        #[arg(long = "no-hidden", default_value_t = false)]
        no_hidden: bool,
        /// Expose hidden paths as read-only instead of masking them.
        #[arg(long = "hidden-as-read-only", default_value_t = false)]
        hidden_as_read_only: bool,
    },
    /// Attach a share to a running sandbox.
    ///
    /// The share is not mounted automatically.
    /// You will be given the required command to run in the sandbox to mount the share.
    #[command(
        after_long_help = "Examples:\n  blinools sandbox attach-share work ./data\n  blinools sandbox attach-share work notes:./notes:ro\n  blinools sandbox attach-share work ./src --hidden-path ./src/.env --git-action hide\n  blinools sandbox attach-share work ./src --read-only-path ./src/vendor"
    )]
    AttachShare {
        /// Specify the name of the running sandbox.
        #[arg(add = ArgValueCompleter::new(complete_sandbox_name))]
        name: Name,
        /// Specify the path to the share.
        ///
        /// Supported forms are PATH, PATH:rw, PATH:ro, NAME:PATH:rw and NAME:PATH:ro.
        /// The share is read-write by default. An unnamed share takes its name from the
        /// directory. The name is the virtio-fs tag the guest mounts.
        /// Paths are relative to the working directory and cannot contain colons.
        #[arg(value_name = "SHARE", value_parser = config::parse_share, add = ArgValueCompleter::new(PathCompleter::dir()))]
        share: FsShare,
        /// Expose a path inside the share as read-only.
        ///
        /// This option can be repeated. It has no effect on a read-only share.
        #[arg(long = "read-only-path", value_name = "PATH", value_parser = config::parse_existing_path, add = ArgValueCompleter::new(PathCompleter::dir()))]
        read_only_paths: Vec<PathBuf>,
        /// Mask a path inside the share.
        ///
        /// This option can be repeated. Directories appear empty and files are replaced by an empty file.
        #[arg(long = "hidden-path", value_name = "PATH", value_parser = config::parse_existing_path, add = ArgValueCompleter::new(PathCompleter::dir()))]
        hidden_paths: Vec<PathBuf>,
        /// Specify how the sandbox sees `.git` directories in the share.
        ///
        /// This overrides the git_action from the configuration for this share.
        #[arg(long = "git-action", value_enum)]
        git_action: Option<GitAction>,
    },
    /// Detach a share from a running sandbox.
    #[command(after_long_help = "Examples:\n  blinools sandbox detach-share work data")]
    DetachShare {
        /// Specify the name of the running sandbox.
        #[arg(add = ArgValueCompleter::new(complete_sandbox_name))]
        name: Name,
        /// Specify the name of the share.
        #[arg(add = ArgValueCompleter::new(PathCompleter::dir()))]
        share: Name,
    },
    /// Stop a sandbox through its hypervisor.
    ///
    /// To let the guest operating system shut down cleanly, run poweroff inside
    /// the guest. Use --force to terminate the parent if hypervisor shutdown fails.
    #[command(
        after_long_help = "Examples:\n  blinools sandbox shutdown work\n  blinools sandbox shutdown work --force"
    )]
    Shutdown {
        /// Specify the sandbox name.
        #[arg(add = ArgValueCompleter::new(complete_running_sandbox_name))]
        name: Name,
        /// Ignore guest shutdown failures reported by Cloud Hypervisor.
        ///
        /// If hypervisor shutdown fails, terminate the owning blinools process.
        #[arg(short = 'f', long = "force", default_value_t = false)]
        force: bool,
    },
    /// Delete a sandbox and all of its saved rootfs changes.
    ///
    /// Removes only runtime files and the rootfs overlay.
    /// The base image and files in host shares are not touched.
    /// Deleting a running sandbox fails unless --force is supplied.
    #[command(
        after_long_help = "Examples:\n  blinools sandbox delete work\n  blinools sandbox delete work --force"
    )]
    Delete {
        /// Specify the sandbox name.
        #[arg(add = ArgValueCompleter::new(complete_sandbox_name))]
        name: Name,
        /// Shut down a running sandbox before deleting it.
        #[arg(short = 'f', long = "force", default_value_t = false)]
        force: bool,
    },
    /// Delete all stopped sandboxes and their saved rootfs changes.
    ///
    /// Asks for confirmation before deleting saved state.
    Prune,
}

pub fn run(command: Command, config_file: Option<&str>) -> anyhow::Result<()> {
    if !std::io::stdin().is_terminal() {
        eprintln!("This command requires an interactive terminal session");
        std::process::exit(1);
    }
    let config = ::config::parse_config(config_file)?;
    ::config::setup_dirs(COMMAND_NAME)?;
    handle(command, config.sandbox)
}

fn handle(command: Command, config: Option<config::Config>) -> Result<(), anyhow::Error> {
    // https://www.kernel.org/doc/html/latest/userspace-api/no_new_privs.html
    if unsafe { libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1usize, 0usize, 0usize, 0usize) } != 0 {
        return Err(std::io::Error::last_os_error()).context("setting no_new_privs");
    }

    match command {
        Command::Ps => list_sandboxes(config.as_ref())?,
        Command::Create {
            shares,
            name,
            recreate,
            delete_after_shutdown,
            read_only,
            no_hidden,
            hidden_as_read_only,
        } => {
            create_sandbox(
                config.context("the configuration has no `sandbox` section")?,
                shares,
                name,
                recreate,
                delete_after_shutdown,
                CliOverrides {
                    read_only,
                    no_hidden,
                    hidden_as_read_only,
                },
            )?;
        }
        Command::AttachShare {
            name,
            share,
            read_only_paths,
            hidden_paths,
            git_action,
        } => {
            let share = FsShare {
                read_only_paths,
                hidden_paths,
                git_action,
                ..share
            };
            attach_share(
                config.context("the configuration has no `sandbox` section")?,
                name,
                share,
            )?;
        }
        Command::DetachShare { name, share } => {
            detach_share(
                config.context("the configuration has no `sandbox` section")?,
                name,
                share,
            )?;
        }
        Command::Shutdown { name, force } => {
            shutdown_sandbox(config.as_ref(), &name, force)?;
        }
        Command::Delete { name, force } => {
            delete_sandbox(config.as_ref(), &name, force)?;
        }
        Command::Prune => prune_sandboxes(config.as_ref())?,
    };

    Ok(())
}

fn sandbox_runtime(
    config: Option<&config::Config>,
    name: &Name,
) -> (PathBuf, hypervisor::Hypervisor) {
    let dir = runtime_dir().join(name);
    let hypervisor = hypervisor::for_sandbox(config, &dir);
    (dir, hypervisor)
}

fn hotplug_runtime(
    config: &config::Config,
    name: &Name,
    operation: &str,
) -> anyhow::Result<Option<(PathBuf, hypervisor::Hypervisor)>> {
    let (dir, hypervisor) = sandbox_runtime(Some(config), name);
    if !hypervisor.has_fs_hotplug_support() {
        eprintln!(
            "Hypervisor ({hypervisor}) does not support {operation} shares while the sandbox is running"
        );
        return Ok(None);
    }
    anyhow::ensure!(
        hypervisor.is_running(&dir),
        "sandbox `{name}` is not running"
    );
    Ok(Some((dir, hypervisor)))
}

fn shutdown_sandbox(
    config: Option<&config::Config>,
    name: &Name,
    force: bool,
) -> Result<(), anyhow::Error> {
    let (sandbox_runtime_dir, hypervisor) = sandbox_runtime(config, name);
    let result = hypervisor.shutdown(&sandbox_runtime_dir, force);
    let pid_file = blinools_pid_path(&sandbox_runtime_dir);
    if force && result.is_err() && pid_file.exists() {
        let pid = process::read_pid_file(&pid_file, "sandbox parent")?;
        anyhow::ensure!(
            pid > 1 && pid != std::process::id() as libc::pid_t,
            "invalid sandbox parent PID"
        );
        let lock_path = lock_path(name);
        let owns_lock = std::fs::read_dir(format!("/proc/{pid}/fd"))
            .context("checking sandbox parent file descriptors")?
            .filter_map(Result::ok)
            .any(|fd| std::fs::read_link(fd.path()).is_ok_and(|path| path == lock_path));
        anyhow::ensure!(owns_lock, "sandbox parent PID is stale");
        if unsafe { libc::kill(pid, libc::SIGTERM) } != 0 {
            return Err(std::io::Error::last_os_error()).context("terminating sandbox parent");
        }
    } else {
        result.context("shutting down sandbox")?;
    }
    Ok(())
}

fn create_sandbox(
    mut config: config::Config,
    shares: Vec<FsShare>,
    name: Option<Name>,
    recreate: bool,
    delete_after_shutdown: bool,
    overrides: CliOverrides,
) -> Result<ExitStatus, anyhow::Error> {
    if let Some(name) = name {
        config.name = name;
    }
    ensure_unique_sandbox_name(Some(&config), &config.name)?;
    let hypervisor = hypervisor::new(Some(&config));
    let lock = FileLock::try_acquire(&lock_path(&config.name))?
        .context("failed to acquire lock, a sandbox with the same name is already running")?;
    let sandbox_runtime_dir = runtime_dir().join(&config.name);
    // Create various directories that we need later
    create_dir(&sandbox_runtime_dir).context("creating runtime directory for sandbox")?;
    create_dir(&state_dir()?.join(&config.name)).context("creating state directory for sandbox")?;
    let shares = config::merge_by_name(config.shares.as_ref(), shares);
    validate_socket_path_lengths(&config.name, &shares)?;

    let pid_file = blinools_pid_path(&sandbox_runtime_dir);
    std::fs::write(&pid_file, std::process::id().to_string())
        .context("writing sandbox parent PID file")?;
    let result = {
        let cgroup = CGroup::create(config.name.as_str(), config.cpus as f64, config.memory_mb);
        let mut network = None;
        if config.network.mode != config::NetworkMode::None {
            network = Some(network::create(&config, cgroup.as_ref())?);
        }
        let mut mounts = Vec::new();
        for share in &shares {
            mounts.push(FsMount::spawn(
                &config,
                share,
                cgroup.as_ref(),
                &overrides,
                false,
            )?);
        }

        let mut console = Console::new()?;
        let cfg = VmConfig {
            name: &config.name,
            cgroup: cgroup.as_ref(),
            kernel: &config.kernel,
            rootfs: &config.rootfs,
            rootfs_type: &config.rootfs_type,
            reset_overlay: recreate,
            network_socket: network.as_ref().map(|p| p.socket_path()),
            cmdline: &config.kernel_cmdline,
            memory_mb: config.memory_mb,
            cpus: config.cpus as f64,
            mounts: &mounts,
            console: console.take_slave()?,
        };
        let mut vm = hypervisor.boot(cfg)?;
        match console.read_until_terminated(vm.events()) {
            Ok(ConsoleExit::GuestGone) => vm.wait().context("waiting for sandbox to exit"),
            Ok(ConsoleExit::Terminated) => Ok(ExitStatus::default()),
            Err(error) => Err(error),
        }
    };

    let _ = std::fs::remove_file(&pid_file);
    // Drop must happen here because delete will try to acquire the lock too
    drop(lock);
    if delete_after_shutdown {
        delete_sandbox(Some(&config), &config.name, true)?;
    }

    result
}

fn attach_share(
    mut config: config::Config,
    name: Name,
    share: FsShare,
) -> Result<(), anyhow::Error> {
    let Some((sandbox_runtime_dir, hypervisor)) = hotplug_runtime(&config, &name, "attaching")?
    else {
        return Ok(());
    };

    share
        .validate()
        .map_err(|report| anyhow::anyhow!("invalid share: {report}"))?;

    config.name = name;
    validate_socket_path_lengths(&config.name, std::slice::from_ref(&share))?;
    if share_socket_path(&config.name, &share.name).exists() {
        anyhow::bail!(
            "the sandbox `{}` already has a share named `{}`, use a different name",
            config.name,
            share.name
        );
    }

    let overrides = CliOverrides {
        read_only: false,
        no_hidden: false,
        hidden_as_read_only: false,
    };
    let mut mount = FsMount::spawn(
        &config,
        &share,
        CGroup::from_existing(&config.name).as_ref(),
        &overrides,
        true,
    )?;
    hypervisor
        .attach_fs(
            &config.name,
            &sandbox_runtime_dir,
            &mount.tag,
            &mount.socket_path,
        )
        .with_context(|| {
            format!(
                "attaching `{}` to `{}`",
                share.host_dir.display(),
                config.name
            )
        })?;
    mount.disown();

    println!("Share has been added to the sandbox.");
    println!(
        "You can now mount it in the sandbox using: mount -t virtiofs {} /some/path",
        mount.tag
    );

    Ok(())
}

fn detach_share(config: config::Config, name: Name, share: Name) -> Result<(), anyhow::Error> {
    let Some((sandbox_runtime_dir, hypervisor)) = hotplug_runtime(&config, &name, "detaching")?
    else {
        return Ok(());
    };

    hypervisor
        .detach_fs(&name, &sandbox_runtime_dir, &share)
        .context("detaching share")?;

    crate::fs::stop_share(&name, &share);
    let _ = std::fs::remove_file(share_socket_path(&name, &share));
    let _ = std::fs::remove_file(share_pid_path(&name, &share));

    println!("The share has been detached, accessing it in the sandbox fails from now on.");
    println!("Remove the mount in the sandbox using: umount -l <mount point>");

    Ok(())
}

fn delete_sandbox(
    config: Option<&config::Config>,
    name: &Name,
    force: bool,
) -> Result<(), anyhow::Error> {
    let (sandbox_runtime_dir, hypervisor) = sandbox_runtime(config, name);
    let sandbox_state_dir = state_dir()?.join(name);

    let lock = FileLock::try_acquire(&lock_path(name))?;
    if !force && (lock.is_none() || hypervisor.is_running(&sandbox_runtime_dir)) {
        anyhow::bail!(
            "can't delete a running sandbox, either use --force or shut the sandbox down and then try again"
        );
    }

    shutdown_sandbox(config, name, force)?;
    if sandbox_runtime_dir.exists() {
        std::fs::remove_dir_all(sandbox_runtime_dir)
            .context("cleaning up sandbox runtime directory")?;
    }
    if sandbox_state_dir.exists() {
        std::fs::remove_dir_all(sandbox_state_dir)
            .context("cleaning up sandbox state directory")?;
    }

    Ok(())
}

#[derive(Tabled)]
pub struct SandboxInfo {
    pub name: String,
    pub state: String,
    pub shares: String,
}

fn list_sandboxes(config: Option<&config::Config>) -> Result<(), anyhow::Error> {
    let base_dir = runtime_dir();
    let sandbox_infos: Vec<SandboxInfo> = existing_sandbox_names()
        .into_iter()
        .map(|name| {
            let sandbox_runtime_dir = base_dir.join(&name);
            let shares = shares_for_sandbox(&sandbox_runtime_dir);
            SandboxInfo {
                state: hypervisor::for_sandbox(config, &sandbox_runtime_dir)
                    .state(&sandbox_runtime_dir)
                    .to_string()
                    .to_lowercase(),
                shares: if shares.is_empty() {
                    String::from("-")
                } else {
                    shares.join("-")
                },
                name,
            }
        })
        .collect();

    println!("{}", Table::new(sandbox_infos));

    Ok(())
}

fn prune_sandboxes(config: Option<&config::Config>) -> Result<(), anyhow::Error> {
    println!("This command will delete ALL stopped sandboxes including their state.");
    print!("Are you sure you want to continue? [y/N] ");
    let _ = std::io::stdout().flush();
    let mut input = String::new();
    std::io::stdin()
        .read_line(&mut input)
        .context("reading user input")?;
    if input.to_lowercase().trim() != "y" {
        return Ok(());
    }

    for sandbox in existing_sandbox_names() {
        if let Some(name) = Name::sanitize(&sandbox)
            && let sandbox_runtime_dir = runtime_dir().join(&name)
            && !hypervisor::for_sandbox(config, &sandbox_runtime_dir)
                .is_running(&sandbox_runtime_dir)
        {
            if let Err(err) = delete_sandbox(config, &name, false) {
                println!("{err}");
                log::warn!("could not delete {name}: {err}");
            }
        } else {
            log::warn!("unexpected invalid sandbox name: {sandbox}");
        }
    }

    Ok(())
}

fn ensure_unique_sandbox_name(
    config: Option<&config::Config>,
    name: &Name,
) -> Result<(), anyhow::Error> {
    let sandbox_runtime_dir = runtime_dir().join(name);
    if hypervisor::for_sandbox(config, &sandbox_runtime_dir).is_running(&sandbox_runtime_dir) {
        anyhow::bail!("a sandbox with the same name already exists");
    }
    Ok(())
}

fn shares_for_sandbox(sandbox_runtime_dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(sandbox_runtime_dir) else {
        return Vec::new();
    };
    let mut tags: Vec<String> = entries
        .filter_map(Result::ok)
        .filter_map(|e| {
            let file = e.file_name().into_string().ok()?;
            let tag = file.strip_prefix("vfsd-")?.strip_suffix(".sock")?;
            (!tag.is_empty()).then(|| tag.to_string())
        })
        .collect();
    tags.sort();
    tags
}

fn existing_sandbox_names() -> Vec<String> {
    sandbox_names_in([Some(runtime_dir()), state_dir().ok()])
}

fn sandbox_names_in(dirs: impl IntoIterator<Item = Option<PathBuf>>) -> Vec<String> {
    let mut names: Vec<String> = dirs
        .into_iter()
        .flatten()
        .filter_map(|dir| std::fs::read_dir(dir).ok())
        .flatten()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();

    names.sort();
    names.dedup();

    names
}

fn complete_sandbox_name(current: &OsStr) -> Vec<CompletionCandidate> {
    let Some(current) = current.to_str() else {
        return Vec::new();
    };

    existing_sandbox_names()
        .into_iter()
        .filter(|name| name.starts_with(current))
        .map(CompletionCandidate::new)
        .collect()
}

fn complete_running_sandbox_name(current: &OsStr) -> Vec<CompletionCandidate> {
    complete_sandbox_name(current)
        .into_iter()
        .filter(|candidate| {
            let dir = runtime_dir().join(candidate.get_value());
            hypervisor::for_sandbox(None, &dir).is_running(&dir)
        })
        .collect()
}

fn validate_socket_path_lengths(name: &Name, shares: &[FsShare]) -> Result<(), anyhow::Error> {
    let mut paths = vec![socket_path(name, "passt")];
    for share in shares {
        paths.push(share_socket_path(name, &share.name));
    }

    for path in hypervisor::socket_paths_to_validate() {
        paths.push(socket_path(name, path));
    }

    for path in paths {
        let length = path.as_os_str().len();
        if length > MAX_SOCKET_PATH_LENGTH {
            anyhow::bail!(
                "socket path `{}` is {length} bytes, which is over the {MAX_SOCKET_PATH_LENGTH} \
                 byte limit for unix sockets, use a shorter sandbox or share name",
                path.display()
            );
        }
    }

    Ok(())
}

fn blinools_pid_path(sandbox_runtime_dir: &Path) -> PathBuf {
    sandbox_runtime_dir.join("blinools.pid")
}

pub fn socket_path(sandbox_name: &Name, socket: &str) -> PathBuf {
    socket_path_in(&runtime_dir().join(sandbox_name), socket)
}

pub fn socket_path_in(sandbox_runtime_dir: &Path, socket: &str) -> PathBuf {
    sandbox_runtime_dir.join(format!("{socket}.sock"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use std::ffi::{OsStr, OsString};
    use std::os::unix::ffi::OsStrExt;

    fn with_env<F: FnOnce()>(vars: &[(&str, Option<&str>)], f: F) {
        let saved: Vec<(&str, Option<OsString>)> = vars
            .iter()
            .map(|(k, _)| (*k, std::env::var_os(k)))
            .collect();

        for (k, v) in vars {
            match v {
                Some(val) => unsafe { std::env::set_var(k, val) },
                None => unsafe { std::env::remove_var(k) },
            }
        }

        f();

        for (k, v) in saved {
            match v {
                Some(val) => unsafe { std::env::set_var(k, val) },
                None => unsafe { std::env::remove_var(k) },
            }
        }
    }

    fn name(s: &str) -> Name {
        Name::new(s).expect("valid sandbox name")
    }

    fn share(name: &str) -> FsShare {
        FsShare {
            host_dir: PathBuf::new(),
            name: Name::new(name).unwrap(),
            read_only: false,
            read_only_paths: Vec::new(),
            hidden_paths: Vec::new(),
            git_action: None,
        }
    }

    #[test]
    fn socket_path_in_joins_socket_name_with_sock_suffix() {
        let dir = Path::new("/run/user/1000/blinools/sandbox/mybox");
        assert_eq!(
            socket_path_in(dir, "passt"),
            PathBuf::from("/run/user/1000/blinools/sandbox/mybox/passt.sock")
        );
        assert_eq!(
            socket_path_in(dir, "vfsd-myshare"),
            PathBuf::from("/run/user/1000/blinools/sandbox/mybox/vfsd-myshare.sock")
        );
    }

    #[test]
    #[serial]
    fn existing_sandbox_names_sorts_and_dedupes_across_runtime_and_state() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg_runtime = tmp.path().join("runtime");
        let xdg_state = tmp.path().join("state");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(xdg_runtime.to_str().unwrap())),
                ("XDG_STATE_HOME", Some(xdg_state.to_str().unwrap())),
            ],
            || {
                let runtime_base = runtime_dir();
                let state_base = state_dir().unwrap();

                std::fs::create_dir_all(runtime_base.join("zeta")).unwrap();
                std::fs::create_dir_all(runtime_base.join("alpha")).unwrap();
                std::fs::create_dir_all(state_base.join("alpha")).unwrap();
                std::fs::create_dir_all(state_base.join("beta")).unwrap();
                std::fs::create_dir_all(::config::state_dir("wetopla").unwrap()).unwrap();

                assert_eq!(
                    existing_sandbox_names(),
                    vec!["alpha".to_string(), "beta".to_string(), "zeta".to_string()]
                );
            },
        );
    }

    #[test]
    #[serial]
    fn existing_sandbox_names_ignores_non_directory_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg_runtime = tmp.path().join("runtime");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(xdg_runtime.to_str().unwrap())),
                (
                    "XDG_STATE_HOME",
                    Some(tmp.path().join("no-such-state").to_str().unwrap()),
                ),
            ],
            || {
                let runtime_base = runtime_dir();
                std::fs::create_dir_all(runtime_base.join("real-sandbox")).unwrap();
                std::fs::write(runtime_base.join("stray-file"), b"not a sandbox").unwrap();

                assert_eq!(existing_sandbox_names(), vec!["real-sandbox".to_string()]);
            },
        );
    }

    #[test]
    #[serial]
    fn existing_sandbox_names_empty_when_neither_dir_exists() {
        let tmp = tempfile::tempdir().unwrap();

        with_env(
            &[
                (
                    "XDG_RUNTIME_DIR",
                    Some(tmp.path().join("no-runtime").to_str().unwrap()),
                ),
                (
                    "XDG_STATE_HOME",
                    Some(tmp.path().join("no-state").to_str().unwrap()),
                ),
            ],
            || {
                assert!(existing_sandbox_names().is_empty());
            },
        );
    }

    #[test]
    #[serial]
    fn sandbox_names_in_still_lists_runtime_when_state_dir_is_unresolvable() {
        // `state_dir()` can't be forced to fail through the environment (`home_dir` falls back to
        // the passwd entry), so the unresolvable case is passed in directly.
        // This is also the cause of why we split existing_sandbox_names into two methods

        let tmp = tempfile::tempdir().unwrap();
        let xdg_runtime = tmp.path().join("runtime");
        std::fs::create_dir_all(xdg_runtime.join("only-runtime")).unwrap();

        assert_eq!(
            sandbox_names_in([Some(xdg_runtime), None]),
            vec!["only-runtime".to_string()]
        );
    }

    #[test]
    #[serial]
    fn complete_sandbox_name_filters_by_prefix() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg_runtime = tmp.path().join("runtime");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(xdg_runtime.to_str().unwrap())),
                (
                    "XDG_STATE_HOME",
                    Some(tmp.path().join("no-such-state").to_str().unwrap()),
                ),
            ],
            || {
                let base = runtime_dir();
                std::fs::create_dir_all(base.join("web-1")).unwrap();
                std::fs::create_dir_all(base.join("web-2")).unwrap();
                std::fs::create_dir_all(base.join("db")).unwrap();

                let candidates = complete_sandbox_name(OsStr::new("web"));
                let mut values: Vec<String> = candidates
                    .iter()
                    .map(|c| c.get_value().to_string_lossy().into_owned())
                    .collect();
                values.sort();

                assert_eq!(values, vec!["web-1".to_string(), "web-2".to_string()]);
            },
        );
    }

    #[test]
    fn complete_sandbox_name_empty_for_non_utf8_input() {
        // Not valid UTF-8: "fo\xFFo"
        let invalid = OsStr::from_bytes(&[0x66, 0x6f, 0xff, 0x6f]);
        assert!(complete_sandbox_name(invalid).is_empty());
    }

    #[test]
    #[serial]
    fn complete_sandbox_name_empty_when_no_names_match() {
        let tmp = tempfile::tempdir().unwrap();
        let xdg_runtime = tmp.path().join("runtime");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(xdg_runtime.to_str().unwrap())),
                (
                    "XDG_STATE_HOME",
                    Some(tmp.path().join("no-such-state").to_str().unwrap()),
                ),
            ],
            || {
                std::fs::create_dir_all(runtime_dir().join("db")).unwrap();
                assert!(complete_sandbox_name(OsStr::new("web")).is_empty());
            },
        );
    }

    #[test]
    #[serial]
    fn validate_socket_path_lengths_ok_for_short_names() {
        with_env(&[("XDG_RUNTIME_DIR", Some("/tmp/xrd"))], || {
            let n = name("sb");
            assert!(validate_socket_path_lengths(&n, &[]).is_ok());
        });
    }

    #[test]
    #[serial]
    fn validate_socket_path_lengths_errors_when_sandbox_name_too_long() {
        with_env(
            &[("XDG_RUNTIME_DIR", Some(&"x".repeat(MAX_SOCKET_PATH_LENGTH)))],
            || {
                let n = name("x");
                assert!(validate_socket_path_lengths(&n, &[]).is_err());
            },
        );
    }

    #[test]
    #[serial]
    fn validate_socket_path_lengths_checks_per_share_socket_names() {
        with_env(
            &[("XDG_RUNTIME_DIR", Some(&"x".repeat(MAX_SOCKET_PATH_LENGTH)))],
            || {
                let n = name("b");
                let long_share = share("x");
                assert!(validate_socket_path_lengths(&n, &[long_share]).is_err());
            },
        );
    }
}
