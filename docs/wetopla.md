# Wetopla

Wetopla is an interactive task planner backed by TaskChampion.

## Getting started

1. Run `blinools wetopla` in a terminal.
2. Press `i`, enter a project name or leave it blank, then enter a task title.
   Assigning the first task creates the project group. To add a task to the
   selected project, press `Enter` to focus its task list and then press `i`.
3. Keep the title on the first line and write the rest of the description underneath, then save and exit the editor.
4. Confirmed changes are saved immediately. Press `q` to quit.

## Configuration

Set `edit_command` in `blinools.toml` to choose the task editor. See the
[configuration reference](configuration.md#the-wetopla-table) or run `man 5 blinools.toml`.

## Keys

The header shows the local weekday, week number, and Monday–Sunday date range.
The project index shows task counts. Switching projects from the index brings
the group into view and selects its first task. The task pane scrolls across
project groups, and the project index follows the selected task. The preview
shows the selected task’s creation date and description when space allows,
regardless of which pane has focus.

| Key | Action |
| --- | --- |
| `↑` and `↓` | Move through projects or through tasks across project groups. |
| `Enter` | Focus the selected project's tasks. |
| `Esc` | Return to the project index, close help, or cancel a prompt. |
| `?` | Show help for the focused pane. |
| `i` | Add a task. Enter a project name first when the project list has focus. |
| `r` | Rename the selected project or update the first line of the task description. |
| `e` | Edit the selected task's full description. |
| `d` | Toggle the selected task's completion status. |
| `Delete` | Delete the selected task or all tasks in the selected project after confirmation. |
| `R` | Refresh after changes made outside Wetopla. |
| `q` | Quit. |

Press `Enter` to submit a title or accept the selected prompt option.
Press `Tab` to switch between **Yes** and **No** in confirmation prompts.

## Project storage

Wetopla opens `taskchampion.sqlite3` in `TASKDATA`, or in `~/.task` by
default. To share a Taskwarrior 3 database configured at a different location
in `taskrc`, set `TASKDATA` to that directory before launching Wetopla.
TaskChampion may update its SQLite schema when opening an older database.
The first line of the task description appears as the title. The remaining
lines appear in the description preview.

See the [CLI reference](cli/blinools-wetopla.md) or run `man blinools-wetopla`.
