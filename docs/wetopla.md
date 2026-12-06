# Wetopla

Wetopla is an interactive weekly task planner. It groups tasks into projects and opens task details in a text editor.

## Getting started

1. Run `blinools wetopla` in a terminal. The project list has focus when Wetopla opens.
2. Press `i`, type a project name, and press `Enter` to add it.
3. Select the project with the arrow keys and press `Enter` to open its task list.
   Press `i`, type a task title, and press `Enter` to open the task in your editor.
4. Write the task details, then save and exit the editor. In the default Vim
   editor, press `i` to start typing, then press `Esc` and enter `:wq`.
5. Press `Ctrl+s`, select **Yes** with `Tab`, and press `Enter` to save your
   projects and tasks. Press `q` to quit.

## Configuration

Set `edit_command` in `blinools.toml` to choose the task editor. See the
[configuration reference](configuration.md#the-wetopla-table) or run `man 5 blinools.toml`.

## Keys

| Key | Action |
| --- | --- |
| `↑` and `↓` | Move through the focused project or task list. |
| `Enter` | Focus the selected project's tasks. |
| `Esc` | Return to the project list or cancel a prompt. |
| `i` | Add a project or task to the focused list. |
| `r` | Rename the selected project or task. |
| `e` | Edit the selected task's content. |
| `d` | Toggle the selected task's completion status. |
| `Delete` | Delete the selected project or task after confirmation. |
| `Ctrl+s` | Save changes after confirmation. |
| `q` | Quit, with a save prompt if there are unsaved changes. |

Press `Enter` to submit a title or accept the selected prompt option.
Press `Tab` to switch between **Yes** and **No** in confirmation prompts.

## Project storage

Projects and tasks are stored in `$XDG_STATE_HOME/blinools/wetopla/data.json`.
If `XDG_STATE_HOME` is unset or empty, Wetopla uses
`~/.local/state/blinools/wetopla/data.json`.

See the [CLI reference](cli/blinools-wetopla.md) or run `man blinools-wetopla`.
