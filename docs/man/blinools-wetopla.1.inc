.SH REQUIREMENTS
Wetopla runs in an interactive terminal.
.SH CONFIGURATION
Set \fBedit_command\fR in the \fB[wetopla]\fR table of \fBblinools.toml\fR(5)
to choose the task editor. The default is /usr/bin/vim.
.SH KEY BINDINGS
.TP
.B Up, Down
Move the selection in the focused list.
.TP
.B Enter, Esc
Focus the selected project's tasks or return to the project list.
.TP
.B i, r
Add or rename a project or task in the focused list.
.TP
.B e, d
Edit the selected task's content or toggle its completion status.
.TP
.B Delete
Delete the selected project or task after confirmation.
.TP
.B Ctrl+s, q
Save changes or quit. Quitting with unsaved changes opens a save prompt.
.PP
In title prompts, press Enter to submit or Esc to cancel.
In confirmation prompts, press Tab to change the selection, Enter to confirm,
or Esc to cancel.
.SH FILES
.TP
.I $XDG_STATE_HOME/blinools/wetopla/data.json
Project and task data. If XDG_STATE_HOME is unset or empty, Wetopla uses
~/.local/state/blinools/wetopla/data.json.
