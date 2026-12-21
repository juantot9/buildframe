# Brief: the main screen

Approved by the owner on 2026-12-21. The prototype in `prototypes/main-screen` answers it.

**Job.** The agent has just finished a message. The user looks across, understands what changed, checks it, comments if needed, and goes back to write the next message.

**Success.** One key, pressed repeatedly, goes through a whole Step. The user always knows where they are and what is left.

**Opening.** The latest finished Step, at its first unreviewed change. While the agent works, a counter shows new changes. Nothing moves unless the user goes there or turns on Follow.

**Layouts to compare.** Steps, Code, One long page, What's left, Overview. Live and comments are modes inside the chosen one.

**Looks to compare**, chosen separately from the layout. A look lends colour, density and one signature detail, and never changes how things work.

- **Timetable**: Steps are stops on a railway line; a filled stop is reviewed.
- **Annotated edition**: comments sit beside the code like margin notes.
- **Airport signs**: one yellow, used only for "you are here" and "next".
- **Your terminal**: no palette of its own, only spacing.

**Always.** Full hunks, changed words highlighted, space between changes, the file name visible. The bottom line shows only the keys that matter now, and one searchable menu holds the rest. Comments open at the line, save while typing and show their state in words.

**Must work with** any width (tested at 60, 100, 130 and 180 columns), any Step size (up to 60 files), light, dark and no colour, shell edits, unknown authors, renames, binary files, very long lines, and empty or closed Sessions.

**Failure looks like** the old three crowded panes, or a list of keys to memorise.

## Decision

Not made yet.
