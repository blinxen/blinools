# Workspacer

Workspacer searches a list of workspace directories and opens the selected directory with a configured program.

## Getting started

1. Create a text file with one workspace directory path per line. Use absolute
   paths if you want to open the list from different working directories.
   Workspacer skips paths that do not exist.
2. Set `workspaces` to the path of that file in `blinools.toml`.
   See the [configuration reference](configuration.md#the-workspacer-table)
3. Run `blinools workspacer`.
4. Type part of a workspace name or path to filter the list.
   Select a match with the arrow keys and press `Enter` to open it with the configured program.
5. When that program exits, Workspacer returns to the list. Press `Ctrl+q` to quit.

## Keys

| Key | Action |
| --- | --- |
| `↑` and `↓` | Move through matching workspaces. |
| `Enter` | Run the configured program in the selected workspace. |
| `Ctrl+e` | Open the workspace list in the configured editor. |
| `Ctrl+w` | Clear the search. |
| `Ctrl+q` | Quit. |

See the [CLI reference](cli/blinools-workspacer.md) or run `man blinools-workspacer`.
