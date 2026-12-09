use std::{
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
};

use anyhow::Context;
use garde::Validate;
use serde::Deserialize;

use clap::Args;
use sandbox::FsShare;

pub mod lock;
pub mod name;
pub mod sandbox;
pub mod wetopla;
pub mod workspacer;
pub mod worktree;

const CONFIG_FILE_NAME: &str = "blinools.toml";

#[derive(Args)]
pub struct Options {
    /// Use FILE as the project configuration.
    ///
    /// This replaces ./blinools.toml. The global configuration is read first.
    #[arg(short = 'c', long = "config", global = true, value_name = "FILE")]
    config_file: Option<String>,

    #[command(flatten)]
    verbosity: clap_verbosity_flag::Verbosity,
}

impl Options {
    pub fn config_file(&self) -> Option<&str> {
        self.config_file.as_deref()
    }

    pub fn init_logging(&self) {
        env_logger::Builder::new()
            .filter_level(self.verbosity.into())
            .init();
    }
}

#[derive(Deserialize, Validate)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    #[garde(skip)]
    pub worktree: worktree::Config,
    #[serde(default)]
    #[garde(skip)]
    pub wetopla: wetopla::Config,
    #[serde(default)]
    #[garde(skip)]
    pub workspacer: workspacer::Config,
    #[garde[dive]]
    pub sandbox: Option<sandbox::Config>,
}

pub fn runtime_dir(command: &str) -> PathBuf {
    std::env::var_os("XDG_RUNTIME_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            let uid = unsafe { libc::getuid() };
            PathBuf::from("/run/user").join(uid.to_string())
        })
        .join("blinools")
        .join(command)
}

pub fn state_dir(command: &str) -> Result<PathBuf, anyhow::Error> {
    Ok(std::env::var_os("XDG_STATE_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".local").join("state")))
        .context("locating state directory with XDG_STATE_HOME or HOME/.local/state")?
        .join("blinools")
        .join(command))
}

fn config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|h| h.join(".config")))
        .map(|p| p.join("blinools"))
}

pub fn setup_dirs(command: &str) -> Result<(), anyhow::Error> {
    create_dir(&runtime_dir(command)).context("creating runtime directory")?;
    create_dir(&state_dir(command)?).context("creating state directory")?;

    Ok(())
}

pub fn create_dir(path: &Path) -> Result<(), std::io::Error> {
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(path)
}

pub fn parse_config(config_file: Option<&str>) -> Result<Config, anyhow::Error> {
    parse_config_with(
        config_dir().map(|p| p.join(CONFIG_FILE_NAME)).as_ref(),
        project_file(config_file, Path::new(CONFIG_FILE_NAME)),
    )
}

fn project_file<'a>(cli_config_file: Option<&'a str>, local_file: &'a Path) -> Option<&'a str> {
    match cli_config_file {
        Some(config_file) => Some(config_file),
        None => local_file.to_str().filter(|_| local_file.exists()),
    }
}

fn parse_config_with(
    global_file: Option<&PathBuf>,
    project_file: Option<&str>,
) -> Result<Config, anyhow::Error> {
    let load = |source| {
        config_loader::Config::builder()
            .add_source(source)
            .build()
            .context("reading config file")
    };
    let global = global_file
        .map(|path| load(config_loader::File::from(path.clone()).required(false)))
        .transpose()?;
    let project = project_file
        .map(|path| load(config_loader::File::with_name(path).required(true)))
        .transpose()?;

    let mut builder = config_loader::Config::builder();
    for source in global.iter().chain(project.iter()) {
        builder = builder.add_source(source.clone());
    }

    let mut config: Config = builder
        .build()
        .context("reading config file")?
        .try_deserialize()
        .context("parsing config file")?;

    if let (Some(sandbox), Some(global), Some(project)) =
        (config.sandbox.as_mut(), global.as_ref(), project.as_ref())
    {
        sandbox.shares = Some(resolve_shares(sandbox.inherit_shares, global, project)?);
    }

    config.validate().context("validating config file")?;
    Ok(config)
}

fn resolve_shares(
    inherit_shares: bool,
    global: &config_loader::Config,
    project: &config_loader::Config,
) -> Result<Vec<FsShare>, anyhow::Error> {
    let overrides = shares_from(project)?;
    let inherited = if inherit_shares {
        shares_from(global)?
    } else {
        None
    };

    Ok(sandbox::merge_by_name(
        inherited.as_ref(),
        overrides.unwrap_or_default(),
    ))
}

fn shares_from(config: &config_loader::Config) -> Result<Option<Vec<FsShare>>, anyhow::Error> {
    match config.get::<Vec<FsShare>>("sandbox.shares") {
        Ok(shares) => Ok(Some(shares)),
        Err(config_loader::ConfigError::NotFound(_)) => Ok(None),
        Err(error) => anyhow::bail!("parsing shares : {}", error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serial_test::serial;
    use std::{ffi::OsString, fs, os::unix::fs::PermissionsExt};
    use tempfile::tempdir;

    fn base_config(dir: &Path) -> String {
        let kernel = dir.join("kernel");
        let rootfs = dir.join("rootfs.img");
        fs::write(&kernel, b"kernel").unwrap();
        fs::write(&rootfs, b"rootfs").unwrap();

        format!(
            "[sandbox]\nkernel = \"{}\"\nrootfs = \"{}\"\nmemory_mb = 512\ncpus = 1\n",
            kernel.display(),
            rootfs.display(),
        )
    }

    fn write_config(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        fs::write(&path, body).unwrap();

        path
    }

    #[test]
    fn worktree_types_default_and_can_be_overridden() {
        assert_eq!(
            parse_config_with(None, None).unwrap().worktree.types,
            ["task", "bug"]
        );
        let tmp = tempdir().unwrap();
        let path = write_config(
            tmp.path(),
            "worktree.toml",
            "[worktree]\ntypes = [\"feature\", \"fix\"]\n",
        );
        let config = parse_config_with(None, path.to_str()).unwrap();
        assert_eq!(config.worktree.types, ["feature", "fix"]);
    }

    fn share_dir(root: &Path, name: &str) -> PathBuf {
        let path = root.join(name);
        fs::create_dir(&path).unwrap();

        path.canonicalize().unwrap()
    }

    fn share_entry(name: &str, host_dir: &Path) -> String {
        format!(
            "shares = [{{ name = \"{name}\", host_dir = \"{}\" }}]\n",
            host_dir.display(),
        )
    }

    fn shares(config: &Config) -> Vec<(String, PathBuf)> {
        config
            .sandbox
            .as_ref()
            .unwrap()
            .shares
            .iter()
            .flatten()
            .map(|share| (share.name.as_str().to_owned(), share.host_dir.clone()))
            .collect()
    }

    #[test]
    fn the_local_config_file_is_used_when_it_exists() {
        let tmp = tempdir().unwrap();
        let local = tmp.path().join(CONFIG_FILE_NAME);
        fs::write(&local, "").unwrap();

        assert_eq!(project_file(None, &local), local.to_str());
    }

    #[test]
    fn a_missing_local_config_file_is_skipped() {
        let tmp = tempdir().unwrap();
        let local = tmp.path().join(CONFIG_FILE_NAME);

        assert_eq!(project_file(None, &local), None);
    }

    #[test]
    fn the_config_flag_replaces_the_local_config_file() {
        let tmp = tempdir().unwrap();
        let local = tmp.path().join(CONFIG_FILE_NAME);
        fs::write(&local, "").unwrap();

        assert_eq!(
            project_file(Some("/somewhere/else.toml"), &local),
            Some("/somewhere/else.toml")
        );
    }

    #[test]
    fn global_shares_apply_without_a_config_file() {
        let tmp = tempdir().unwrap();
        let data = share_dir(tmp.path(), "data");
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!("{}{}", base_config(tmp.path()), share_entry("data", &data)),
        );

        let config = parse_config_with(Some(&global), None).unwrap();

        assert_eq!(shares(&config), [(String::from("data"), data)]);
    }

    #[test]
    fn global_shares_apply_without_a_config_file_even_when_inheritance_is_on() {
        let tmp = tempdir().unwrap();
        let data = share_dir(tmp.path(), "data");
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!(
                "{}inherit_shares = true\n{}",
                base_config(tmp.path()),
                share_entry("data", &data),
            ),
        );

        let config = parse_config_with(Some(&global), None).unwrap();

        assert_eq!(shares(&config), [(String::from("data"), data)]);
    }

    // This is only valid since the only config is the sandbox config
    #[test]
    fn config_must_not_be_built_when_global_file_and_config_file_are_not_valid() {
        assert!(parse_config_with(None, None).unwrap().sandbox.is_none());
        assert!(
            parse_config_with(Some(&PathBuf::new()), None)
                .unwrap()
                .sandbox
                .is_none()
        );
        assert!(parse_config_with(Some(&PathBuf::new()), Some("")).is_err());
        assert!(parse_config_with(Some(&PathBuf::new()), Some("i dont exist")).is_err());
    }

    #[test]
    fn config_file_shares_replace_global_shares_by_default() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let project_dir = share_dir(tmp.path(), "from-project");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!("{base}{}", share_entry("global", &global_dir)),
        );
        let project = write_config(
            tmp.path(),
            "project.toml",
            &format!("{base}{}", share_entry("project", &project_dir)),
        );

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert_eq!(shares(&config), [(String::from("project"), project_dir)]);
    }

    #[test]
    fn config_file_without_shares_drops_global_shares() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!("{base}{}", share_entry("global", &global_dir)),
        );
        let project = write_config(tmp.path(), "project.toml", &base);

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert!(shares(&config).is_empty());
    }

    #[test]
    fn config_file_without_a_sandbox_section_drops_global_shares() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!(
                "{}{}",
                base_config(tmp.path()),
                share_entry("global", &global_dir),
            ),
        );
        let project = write_config(tmp.path(), "project.toml", "");

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert!(shares(&config).is_empty());
    }

    #[test]
    fn inherited_shares_are_merged_with_the_config_file_shares() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let project_dir = share_dir(tmp.path(), "from-project");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!("{base}{}", share_entry("global", &global_dir)),
        );
        let project = write_config(
            tmp.path(),
            "project.toml",
            &format!(
                "{base}inherit_shares = true\n{}",
                share_entry("project", &project_dir),
            ),
        );

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert_eq!(
            shares(&config),
            [
                (String::from("global"), global_dir),
                (String::from("project"), project_dir),
            ]
        );
    }

    #[test]
    fn config_file_shares_win_over_inherited_shares_with_the_same_name() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let project_dir = share_dir(tmp.path(), "from-project");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!("{base}{}", share_entry("data", &global_dir)),
        );
        let project = write_config(
            tmp.path(),
            "project.toml",
            &format!(
                "{base}inherit_shares = true\n{}",
                share_entry("data", &project_dir),
            ),
        );

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert_eq!(shares(&config), [(String::from("data"), project_dir)]);
    }

    #[test]
    fn inherit_shares_can_be_set_in_the_global_config() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let project_dir = share_dir(tmp.path(), "from-project");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!(
                "{base}inherit_shares = true\n{}",
                share_entry("global", &global_dir),
            ),
        );
        let project = write_config(
            tmp.path(),
            "project.toml",
            &format!("{base}{}", share_entry("project", &project_dir)),
        );

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert_eq!(
            shares(&config),
            [
                (String::from("global"), global_dir),
                (String::from("project"), project_dir),
            ]
        );
    }

    #[test]
    fn config_file_inherit_shares_overrides_the_global_one() {
        let tmp = tempdir().unwrap();
        let global_dir = share_dir(tmp.path(), "from-global");
        let project_dir = share_dir(tmp.path(), "from-project");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!(
                "{base}inherit_shares = true\n{}",
                share_entry("global", &global_dir),
            ),
        );
        let project = write_config(
            tmp.path(),
            "project.toml",
            &format!(
                "{base}inherit_shares = false\n{}",
                share_entry("project", &project_dir),
            ),
        );

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert_eq!(shares(&config), [(String::from("project"), project_dir)]);
    }

    #[test]
    fn global_shares_are_not_read_when_inheritance_is_off() {
        let tmp = tempdir().unwrap();
        let missing = tmp.path().join("deleted");
        let project_dir = share_dir(tmp.path(), "from-project");
        let base = base_config(tmp.path());
        let global = write_config(
            tmp.path(),
            "global.toml",
            &format!("{base}{}", share_entry("global", &missing)),
        );
        let project = write_config(
            tmp.path(),
            "project.toml",
            &format!("{base}{}", share_entry("project", &project_dir)),
        );

        let config =
            parse_config_with(Some(&global), Some(&project.display().to_string())).unwrap();

        assert_eq!(shares(&config), [(String::from("project"), project_dir)]);
    }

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

    fn mode_of(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    #[serial]
    fn runtime_dir_uses_xdg_runtime_dir_when_set() {
        with_env(&[("XDG_RUNTIME_DIR", Some("/tmp/xrd"))], || {
            assert_eq!(
                runtime_dir("sandbox"),
                PathBuf::from("/tmp/xrd/blinools/sandbox")
            );
        });
    }

    #[test]
    #[serial]
    fn runtime_dir_falls_back_when_var_empty() {
        with_env(&[("XDG_RUNTIME_DIR", Some(""))], || {
            let uid = unsafe { libc::getuid() };
            assert_eq!(
                runtime_dir("sandbox"),
                PathBuf::from(format!("/run/user/{uid}/blinools/sandbox"))
            );
        });
    }

    #[test]
    #[serial]
    fn runtime_dir_falls_back_when_var_unset() {
        with_env(&[("XDG_RUNTIME_DIR", None)], || {
            let uid = unsafe { libc::getuid() };
            assert_eq!(
                runtime_dir("sandbox"),
                PathBuf::from(format!("/run/user/{uid}/blinools/sandbox"))
            );
        });
    }

    #[test]
    #[serial]
    fn state_dir_uses_xdg_state_home_when_set() {
        with_env(
            &[
                ("XDG_STATE_HOME", Some("/tmp/xsh")),
                ("HOME", Some("/tmp/home")),
            ],
            || {
                assert_eq!(
                    state_dir("sandbox").unwrap(),
                    PathBuf::from("/tmp/xsh/blinools/sandbox")
                );
            },
        );
    }

    #[test]
    #[serial]
    fn state_dir_falls_back_to_home_when_var_empty() {
        with_env(
            &[("XDG_STATE_HOME", Some("")), ("HOME", Some("/tmp/home"))],
            || {
                assert_eq!(
                    state_dir("sandbox").unwrap(),
                    PathBuf::from("/tmp/home/.local/state/blinools/sandbox")
                );
            },
        );
    }

    #[test]
    #[serial]
    fn state_dir_falls_back_to_home_when_var_unset() {
        with_env(
            &[("XDG_STATE_HOME", None), ("HOME", Some("/tmp/home"))],
            || {
                assert_eq!(
                    state_dir("sandbox").unwrap(),
                    PathBuf::from("/tmp/home/.local/state/blinools/sandbox")
                );
            },
        );
    }

    #[test]
    #[serial]
    fn state_dir_still_returns_when_nothing_available() {
        with_env(&[("XDG_STATE_HOME", None), ("HOME", None)], || {
            assert!(state_dir("sandbox").is_ok());
        });
    }

    #[test]
    #[serial]
    fn config_dir_uses_xdg_config_home_when_set() {
        with_env(
            &[
                ("XDG_CONFIG_HOME", Some("/tmp/xch")),
                ("HOME", Some("/tmp/home")),
            ],
            || {
                assert_eq!(config_dir(), Some(PathBuf::from("/tmp/xch/blinools")));
            },
        );
    }

    #[test]
    #[serial]
    fn config_dir_falls_back_to_home_when_var_empty() {
        with_env(
            &[("XDG_CONFIG_HOME", Some("")), ("HOME", Some("/tmp/home"))],
            || {
                assert_eq!(
                    config_dir(),
                    Some(PathBuf::from("/tmp/home/.config/blinools"))
                );
            },
        );
    }

    #[test]
    #[serial]
    fn config_dir_falls_back_to_home_when_var_unset() {
        with_env(
            &[("XDG_CONFIG_HOME", None), ("HOME", Some("/tmp/home"))],
            || {
                assert_eq!(
                    config_dir(),
                    Some(PathBuf::from("/tmp/home/.config/blinools"))
                );
            },
        );
    }

    #[test]
    #[serial]
    fn config_dir_still_returns_when_nothing_available() {
        with_env(&[("XDG_CONFIG_HOME", None), ("HOME", None)], || {
            assert!(config_dir().is_some());
        });
    }

    #[test]
    fn create_dir_creates_nested_path() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("a/b/c");

        create_dir(&target).unwrap();

        assert!(target.is_dir());
        assert_eq!(mode_of(&target), 0o700);
    }

    #[test]
    fn create_dir_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("again");

        create_dir(&target).unwrap();
        create_dir(&target).unwrap();

        assert!(target.is_dir());
    }

    #[test]
    fn create_dir_errors_if_path_component_is_a_file() {
        let tmp = tempfile::tempdir().unwrap();
        let blocker = tmp.path().join("blocker");
        std::fs::write(&blocker, b"not a dir").unwrap();

        let target = blocker.join("child");

        assert!(create_dir(&target).is_err());
    }

    #[test]
    #[serial]
    fn setup_dirs_creates_runtime_and_state_with_0700() {
        let tmp = tempfile::tempdir().unwrap();
        let runtime = tmp.path().join("runtime");
        let state_home = tmp.path().join("state");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(runtime.to_str().unwrap())),
                ("XDG_STATE_HOME", Some(state_home.to_str().unwrap())),
            ],
            || {
                let runtime_target = runtime.join("blinools/sandbox");
                let state_target = state_home.join("blinools/sandbox");

                setup_dirs("sandbox").unwrap();
                assert!(runtime_target.is_dir());
                assert!(state_target.is_dir());
                assert_eq!(mode_of(&runtime_target), 0o700);
                assert_eq!(mode_of(&state_target), 0o700);
            },
        );
    }

    #[test]
    #[serial]
    fn setup_dirs_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        let runtime = tmp.path().join("runtime");
        let state_home = tmp.path().join("state");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(runtime.to_str().unwrap())),
                ("XDG_STATE_HOME", Some(state_home.to_str().unwrap())),
            ],
            || {
                let runtime_target = runtime.join("blinools/sandbox");
                let state_target = state_home.join("blinools/sandbox");

                setup_dirs("sandbox").unwrap();
                assert!(runtime_target.is_dir());
                assert!(state_target.is_dir());
                assert_eq!(mode_of(&runtime_target), 0o700);
                assert_eq!(mode_of(&state_target), 0o700);

                setup_dirs("sandbox").unwrap();
                assert!(runtime_target.is_dir());
                assert!(state_target.is_dir());
                assert_eq!(mode_of(&runtime_target), 0o700);
                assert_eq!(mode_of(&state_target), 0o700);
            },
        );
    }

    #[test]
    #[serial]
    fn setup_dirs_does_not_create_config_dir() {
        let tmp = tempfile::tempdir().unwrap();
        let runtime = tmp.path().join("runtime");
        let state_home = tmp.path().join("state");
        let config_home = tmp.path().join("config");

        with_env(
            &[
                ("XDG_RUNTIME_DIR", Some(runtime.to_str().unwrap())),
                ("XDG_STATE_HOME", Some(state_home.to_str().unwrap())),
                ("XDG_CONFIG_HOME", Some(config_home.to_str().unwrap())),
            ],
            || {
                setup_dirs("sandbox").unwrap();
                assert!(!config_home.join("blinools").exists());
            },
        );
    }
}
