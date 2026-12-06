.SH CONFIGURATION
Set \fBworkspaces\fR in the \fB[workspacer]\fR table of
\fBblinools.toml\fR(5). The file contains one workspace directory path per line.
Entries whose paths do not exist are skipped.
.PP
Set \fBcommand\fR to choose the program that opens workspaces and
\fBedit_command\fR to choose the editor for the list. Each defaults to
/usr/bin/vim.
.SH KEY BINDINGS
Type to filter by workspace name or path.
.TP
.B Up, Down
Move the selection through matching workspaces.
.TP
.B Enter
Run the configured program in the workspace directory.
.TP
.B Ctrl+e
Edit the workspace list.
.TP
.B Ctrl+w
Clear the search.
.TP
.B Ctrl+q
Quit.
