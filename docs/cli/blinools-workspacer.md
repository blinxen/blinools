# NAME

blinools-workspacer - Find and open workspaces in an interactive terminal

# SYNOPSIS

**blinools workspacer** \[OPTIONS\]

# DESCRIPTION

Find and open workspaces in an interactive terminal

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

# CONFIGURATION

Set **workspaces** in the **\[workspacer\]** table of [blinools.toml(5)](../configuration.md). The file contains one workspace directory path per line. Entries whose paths do not exist are skipped.

Set **command** to choose the program that opens workspaces and **edit_command** to choose the editor for the list. Each defaults to /usr/bin/vim.

# KEY BINDINGS

Type to filter by workspace name or path.

**Up, Down**  
Move the selection through matching workspaces.

**Enter**  
Run the configured program in the workspace directory.

**Ctrl+e**  
Edit the workspace list.

**Ctrl+w**  
Clear the search.

**Ctrl+q**  
Quit.

# SEE ALSO

[blinools(1)](blinools.md), [blinools.toml(5)](../configuration.md)
