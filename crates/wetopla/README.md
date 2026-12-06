# Weekly todo planer

## Requirements

- vim (used for editing tasks)

## Project storage

Wetopla saves projects and tasks to `$XDG_STATE_HOME/blinools/wetopla/data.json`,
or `~/.local/state/blinools/wetopla/data.json` when `XDG_STATE_HOME` is unset or empty.

## Key mappings

### Normal mode

- `Ctrl-s`: Save modifications
- `q`: Quit
- `i`: Enter input mode
    - if project container is focused then a new project can be created
    - if task container is focused then a new task can be created
- `c`: Enter rename mode
    - if project container is focused then a new project can be created
    - if task container is focused then a new task can be created
- `e`: Edit task content
- `d`: Set task to done
- `<ENTER>`: Select currently highlighted project and focus task container
- `<ESC>`: Return to project container
- `<DELETE>`: Delete project or task

### Insert mode

- `<ESC>`: Cancel line input and enter normal mode
- `<ENTER>`: Create project or add task to project and enter normal mode

### Rename mode

- `<ESC>`: Cancel operation and enter normal mode
- `<Enter>`: Rename project or task and enter normal mode

### Delete mode

- `<ESC>`: Cancel operation and enter normal mode
- `<Enter>`: Delete project or task and enter normal mode

### Save mode

- `<ESC>`: Cancel operation and enter normal mode
- `<Enter>`: Save changes made

### Quit mode

- `<ESC>`: Cancel operation and enter normal mode
- `<Enter>`: Quit

## License

Distributed under [GPL-3.0-or-later](LICENSE).
