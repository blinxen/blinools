Workspacer
==========

Workspacer is a workspace manager for the terminal.
It was inspired by [telescope-project.nvim](https://github.com/nvim-telescope/telescope-project.nvim)
but without the requirement on a specific terminal editor.

Installation
------------

### Release tarball

```bash
wget https://github.com/blinxen/workspacer/releases/download/$VERSION/workspacer.tar.gz
```

Configuration
-------------

Set `command`, `edit_command`, and `workspaces` in the
[`[workspacer]` table of `blinools.toml`](../../docs/configuration.md#the-workspacer-table).
Both `workspacer` and `blinools workspacer` accept `--config FILE` to select a project file.

### Workspaces

The workspaces file is composed of absolute paths to the respective workspace.
A workspace, for now, is considered a single directory.

Example workspaces file:

```
/home/foo/workspace1
/home/foo/workspace2
/home/foo/workspace3
```

Invalid file paths are ignored.

License
-------

Distributed under [GPL-3.0-or-later](LICENSE).
