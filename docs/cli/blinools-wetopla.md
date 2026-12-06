# NAME

blinools-wetopla - Plan weekly tasks by project in an interactive terminal

# SYNOPSIS

**blinools wetopla** \[OPTIONS\]

# DESCRIPTION

Plan weekly tasks by project in an interactive terminal

# OPTIONS

**-c**, **--config** *\<FILE\>*  
Use FILE as the project configuration.

This replaces ./blinools.toml. The global configuration is read first.

**-v**, **--verbose**  
Increase logging verbosity

**-q**, **--quiet**  
Decrease logging verbosity

**-h**, **--help**  
Print help (see a summary with '-h')

# REQUIREMENTS

Wetopla runs in an interactive terminal.

# CONFIGURATION

Set **edit_command** in the **\[wetopla\]** table of [blinools.toml(5)](../configuration.md) to choose the task editor. The default is /usr/bin/vim.

# KEY BINDINGS

**Up, Down**  
Move the selection in the focused list.

**Enter, Esc**  
Focus the selected project's tasks or return to the project list.

**i, r**  
Add or rename a project or task in the focused list.

**e, d**  
Edit the selected task's content or toggle its completion status.

**Delete**  
Delete the selected project or task after confirmation.

**Ctrl+s, q**  
Save changes or quit. Quitting with unsaved changes opens a save prompt.

In title prompts, press Enter to submit or Esc to cancel. In confirmation prompts, press Tab to change the selection, Enter to confirm, or Esc to cancel.

# FILES

*\$XDG_STATE_HOME/blinools/wetopla/data.json*  
Project and task data. If XDG_STATE_HOME is unset or empty, Wetopla uses ~/.local/state/blinools/wetopla/data.json.

# SEE ALSO

[blinools(1)](blinools.md), [blinools.toml(5)](../configuration.md)
