# Plan

One page. Update it when a stage changes; don't open a ticket for every fix.

## Now: before stage 1

- [x] Research what users of the four harnesses complain about: `docs/research/harness-review-complaints.md`
- [x] Owner tries herdr-reviewr: helpful, too basic, too many keys
- [x] Shape the main screen with Impeccable: `docs/design/main-screen-brief.md`
- [x] Build a throwaway Rust prototype with made-up data and three rounds: `prototypes/main-screen`
- [ ] The owner approves round 3 in a real terminal, at split-pane and full width (the screen and the default theme are chosen)
- [x] Technical spike, except Windows: `docs/research/spike-bridge.md`
- [ ] Build and run the spike on Windows and Linux

No product code before the owner approves round 3.

## Stages

Each stage is used daily before the next one starts.

1. **Steps and review.** The recorded Session, message by message, including changes made through shell commands; Comments and Answers; Reviewed marks; plain Git changes. Claude Code only. Done when the owner uses it for a full week without going back to the old version.
   - Comments are saved while typing, and changed words are highlighted.
   - A change whose author is unclear says so.
   - A list of the user's comments, an overview of the whole Session, and files grouped by folder.
   - Settings that apply at once, including inline or side by side, and themes from a file.
2. **Coming back.** What changed since I last looked, and search inside the diff.
3. **Live.** Follow the agent as it edits, and `bframe show`.
4. **Everywhere.** Pi, Codex and OpenCode; `bframe setup` and `bframe doctor`; Homebrew, install script, WinGet and npm. **First public release.**
5. **Plans.**

Later: hide whitespace, and fold tests and generated files with a visible count.
Later, each needing its own design: undo a Step or a hunk; stage and commit.

What sets us apart, so protect it: the full Step history with honest authorship,
lasting Reviewed marks, Comments that are never lost, and no required multiplexer.

## Shape of the code

- **core**: Sessions, Steps, storage (SQLite) and Git.
- **bridge**: what Adapters use, as JSON lines over stdin and stdout.
- **app**: the terminal interface. It never touches Git or the database directly.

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
