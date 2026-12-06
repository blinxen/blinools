# Changelog for `blinools`

## 0.7.0

### Breaking changes

* Sandbox state and runtime files now live beneath a `sandbox/` subdirectory of their respective blinools directories.

### Added

* Add `blinools wetopla` for managing projects and tasks.
* Add `blinools workspacer` for finding and opening workspace directories.

## 0.6.1

### Fixed

* Fix DNS not working properly when `dns` configuration is omitted. Sandbox DNS queries are sent to the host resolver.
* `sandbox shutdown --force` falls back to signaling the parent blinools process when hypervisor shutdown fails.
* Fix shell completion for `sandbox shutdown` not showing only running sandboxes.
* Fix directory path completion for `sandbox create -s` and `--share`.

### Changed

* Update kernel to 7.3.4

## 0.6.0

### Changed

* Harden sandbox command with `PR_SET_NO_NEW_PRIVS`
* `worktree wip` names its directory using only the supplied `BRANCH_NAME`, without the type or task number.
* Update kernel to 7.3.3

### Fixed

* `worktree wip` ignores an empty `--type` or `--task-number` instead of adding empty parts to the branch name.

## 0.5.0

### Breaking changes

* Make CloudHypervisor the default hypervisor. The issue with qemu is that it doesn't support all usecases yet that we want to support. For example hotpluging shares.

### Added

* Initial implementation of the `worktree` command. Its placeholder was previously named `wip-pr`.
* Add `sandbox attach-share` that allows to attach a share to a already running sandbox. This is limited to CloudHypervisor only for now.
* Add `sandbox detach-share` that allows to detach a share from a already running sandbox. This is limited to CloudHypervisor only for now.
* Add a shares column to the `sandbox ps` command that show all currently attached shares to a sandbox.

### Changed

* Update the example kernel to Linux 7.2.12.

## 0.4.0

### Breaking changes

* The `network` option is now a table with `mode` and `exceptions` instead of a string. Replace `network = "Unrestricted"` with `network = { mode = "Unrestricted" }`. `mode` accepts the same values as before and still defaults to `Restricted`.
* Limit automatic DNS-server firewall exemptions in `Restricted` mode to destination port 53. Previously, these exemptions allowed every port. Access to other ports follows the normal destination rules and explicit `network.exceptions`.
* Set the minimum supported Rust version to 1.91 in `Cargo.toml`.

### Added

* Add `network.exceptions` to allow individual destinations in blocked ranges in `Restricted` mode. An exception is an IPv4 or IPv6 address, a CIDR range or a hostname, optionally limited to one destination port. Hostnames are resolved when the sandbox starts. Duplicate network-and-port entries are merged.
* Add man pages for every command and for the configuration file. Release archives include the pages under `man/man1` and `man/man5`.
* Add a browser readable CLI reference in `docs/cli`, generated from the command man pages.

### Changed

* Remove the IPv4-only `-4` flag from passt and pasta so they can use IPv6 as well as IPv4.
* Split the documentation into `docs/configuration.md`, `docs/sandbox.md` and `docs/sandbox_architecture.md`, and shorten the README.
* Expand CLI help with examples and more precise option descriptions. Document `wip-pr` as not implemented.
* Update both example root filesystems from Fedora 44 to Fedora 45.
* Point both examples at the shared `misc/kernel/kernel.config`, selecting the Linux 7.2.11 configuration used by the build script.

### Fixed

* Fix the AI agent example's Dockerfile and systemd unit to use the supplied `auto-mounts.sh` and `auto-mounts.service` files, allowing the image to build and its share mounting service to start.
* Fix checksum verification instructions for users who download only one architecture's archive by ignoring missing archives listed in `SHA256SUMS`.
* Link release notes to the changelog at the release tag.

## 0.3.0

### Breaking changes

* The `network` option now accepts `Restricted`, `Unrestricted` and `None`. `Lan` was removed, use `Unrestricted` instead.
* The default `network` is now `Restricted`, which blocks access to the local network. Set `network = "Unrestricted"` to get the old behaviour.
* `.git` directories and files inside shares are now mounted read-only by default (`git_action = "ReadOnly"`).

### Added

* Add a firewall (nftables) for the new `Restricted` network mode. It blocks incoming connections and outgoing connections to loopback, private, CGNAT, link-local and unique-local ranges. The servers configured in `dns` are automatically excluded from the block.
* Add `pasta` as a requirement for networking, together with the `pasta.binary` config option. `nft` is required for the `Restricted` network mode.
* Introduce the concept of `git_action`s which defines how `.git` directories or files get mounted for shares. It can be set globally and per share (`ReadOnly`, `Hide`, `None`).
* Add `--read-only`, `--no-hidden`, `--hidden-as-read-only` flags to make shares handling easier.
* Add an `ai-agent` example which builds a hardened rootfs for Claude Code, OpenCode and Codex.

### Changed

* Every process (VMM, passt, virtiofsd) is now started in its own user, mount, network, PID, IPC, UTS, time and cgroup namespace and directly inside the sandbox cgroup.
* passt now runs in its own network namespace, pasta connects it to the host network.
* Centralize process management. Processes get `SIGTERM` and then `SIGKILL` after 5 seconds when they are stopped and failures before exec are reported with the actual reason.
* Move kernel and rootfs build scripts and kernel configs to `misc/` so that the examples can share them.
* Update the example kernel to Linux 7.2.9.
* Update dependencies.

### Fixed

* Fix the console handling when the guest exits: pending input is dropped and `EIO` as well as transient read errors from the pty are handled correctly.

## 0.2.0

* Introduce new `prune` command
* Support forcefully shutting down a sandbox
* Add support for qemu as the hypervisor
* Make qemu the default hypervisor
* Put sandboxes behind a cgroup

## 0.1.0

* Initial release
