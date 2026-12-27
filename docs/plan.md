# Plan

One page. Update it when a stage changes; don't open a ticket for every fix.

## Now: stage 1

Done:

- [x] Recording as Steps with authors, Comments and Answers, Reviewed marks, plain Git changes
- [x] The approved screen on real sessions, with saved settings and your own theme
- [x] The Claude Code adapter; one real session from message to answer
- [x] Tests on macOS, Linux and Windows
- [x] Commits and ranges as Steps, from the command line or a picker; their comments go to an open session
- [x] A Steps list that stays short by itself
- [x] The app on OpenTUI (it began on ratatui): comments are edited with a real cursor, words and undo
- [x] Code is selected and copied with the mouse
- [x] Code is coloured by tree-sitter in JavaScript, TypeScript, Rust, Zig, Markdown, Java, Go, Lua, Python, C, PHP, Bash, JSON, TOML, YAML, HTML and CSS; the small lexer does the others
- [x] `bframe` comes back after the terminal restarts, where the terminal can do that (Rex)
- [x] The Pi adapter, brought forward from stage 4 at the owner's request
- [x] Pin and delete sessions; old ones and the pictures only they used are cleaned up after 30 days, or as set

Left before the week of daily use:

- [x] The owner installs it and starts using it
- [x] Try it by hand on Windows, in Rex and in WezTerm
- [x] Find the oldest Claude Code that works: 2.1.336

Known limits: side by side, a replaced old line takes a comment only after a click.

How we got here: `docs/design/main-screen-brief.md` and `docs/research/`.

## Stages

Each stage is used daily before the next one starts.

1. **Steps and review.** The recorded Session, message by message, including changes made through shell commands; Comments and Answers; Reviewed marks; plain Git changes. Claude Code, and Pi since December 2026. Done when the owner uses it for a full week without going back to the old version.
   - Comments are saved while typing, and changed words are highlighted.
   - A change whose author is unclear says so.
   - A list of the user's comments, an overview of the whole Session, and files grouped by folder.
   - Settings that apply at once, including inline or side by side, and themes from a file.
2. **Coming back.** What changed since I last looked, and search inside the diff. Both are built, at the owner's request, before the week of stage 1 ended.
3. **Live.** Follow the agent as it edits, and `bframe show`.
4. **Everywhere.** Codex and OpenCode (Pi is built); `bframe setup` and `bframe doctor`; Homebrew, install script, WinGet and npm. The program holds OpenTUI's library and
   its FFmpeg (LGPL), so a release ships their notices. **First public release.**
5. **Plans.**

Later: hide whitespace, and fold tests and generated files with a visible count.
Later, each needing its own design: undo a Step or a hunk; stage and commit.

What sets us apart, so protect it: the full Step history with honest authorship,
lasting Reviewed marks, Comments that are never lost, and no required multiplexer.

## Shape of the code

- **core**: Sessions, Steps, storage (SQLite) and Git.
- **bridge**: what Adapters use, as JSON lines over stdin and stdout.
- **app**: the terminal interface, on OpenTUI. It never touches Git or the database directly.
  The screens draw on a grid of our own (`canvas.rs`), so they need no terminal; `screen.rs` is
  the only place that joins them to OpenTUI's events, timers and frames.

Every process opens the same SQLite file. Pictures of the working tree are Git
trees in our own folder, taken at each turn's start and end and around shell
commands. The repository is only read.

Adapters are thin: submit text, report turn start and end. Claude Code, Pi and
OpenCode need a small JavaScript shim, because they load JavaScript.

## CI

CI must stay small and fast. The target is under 5 minutes for a push.

- One workflow. Lint and format run once, on Linux. Tests run once per system: macOS, Linux and Windows. No matrix of tool versions.
- Cache the Rust build, and cancel older runs of the same branch.
- Slow checks (real harnesses, large repositories, packaging) run before a release, not on every push.
- Changes to documents only don't start CI.
- A test that fails at random is fixed or deleted the same day, never retried until it passes.
- If a push takes more than 5 minutes, fix that before adding another check.

## How recording starts

`/buildframe` in a session (`!buildframe` in Codex). A resumed Session
reconnects by itself. `/buildframe always` is an opt-in per repository.
BuildFrame never opens its own pane.

A Message to a closed Session stays "not sent". When the Session comes back,
BuildFrame asks once before sending it.

## Not decided

- Whether users can change the format of a Message (the old version had a template file).
- Everything about layout and looks, until the design work is done.
