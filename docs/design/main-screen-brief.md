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

## Round 1: what the owner said

- Liked Steps the most, but a Step with many files is hard to move through.
- Loved Space. Liked seeing several small changes on one page, and the facts in Overview.
- Missing: a place to see their own comments, a general view of everything the session changed, and configuration (inline or side by side, themes and more).
- On herdr-reviewr: helpful but too basic, with too many options and keys to get the most from it. Being able to personalise it is good.
- The rule from that: **a strong default, and configuration that is easy and fast.**

## Round 2: one screen, with the layouts as settings

- Steps and files on one side, a whole Step as one page, with its facts and file sizes at the top.
- More than 12 files are grouped by folder. Typing in the list filters it. Space there marks a file, a folder or a Step as reviewed.
- `v` lists the user's comments, the ones that need them first. `o` shows every file the session changed, by Step.
- `,` opens nine settings that apply at once. A dot marks what differs from the default. Themes can come from a small file.

## Decision

Not made yet: the look, the default settings, and whether round 2 is the right screen.
