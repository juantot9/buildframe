# BuildFrame

See what your coding agent changed, message by message, and comment on any line. It runs in your terminal, beside the agent.

This is a rewrite in progress. It works with Claude Code and Pi and has no release yet, so you build it yourself. See [the product](PRODUCT.md) and [the plan](docs/plan.md).

## Try it

You need Git, [Rust](https://rustup.rs), and Claude Code 2.1.336 or later or [Pi](https://pi.dev) (tried with 1.11). On Windows, Rust also needs the Visual Studio C++ Build Tools.

```bash
git clone -b next https://github.com/juantot9/buildframe
cd buildframe
cargo setup
cargo install --path crates/app
```

`cargo setup` downloads the library that draws the screen, [OpenTUI](https://opentui.com), from its GitHub release and checks it. On Linux it needs `unzip`. Run it again when an update asks for it.

If you used the first BuildFrame, remove it: it has the same command names. Its saved reviews stay where they are.

```bash
npm rm -g @buildframe/cli
```

For Claude Code, type this in it, with the path of this folder:

```text
/plugin uninstall buildframe@buildframe
/plugin marketplace add <path to this folder>
/plugin install buildframe@buildframe-next
```

For Pi, run this in a terminal, in this folder:

```bash
pi install ./adapters/pi
```

Start a new session and run `/buildframe`, or `/buildframe always` to record every session in that folder. In another pane, in the same repository, run `bframe`.

`bframe --git` shows what Git has not committed, with no agent. `bframe main..HEAD`, or any commit or range Git understands, reviews commits: each one is a Step. In the app, `r` picks commits from a list. Comments on commits or uncommitted changes go to an open session in the same repository. In the app, the bottom line shows the useful keys and `?` finds everything. `w` goes through what is new since you last looked, and `Ctrl+F` finds words in the code of every Step. Drag over code to copy it; two clicks take a word and three the line.

If the agent says BuildFrame is not installed, check that `bframe --version` prints 0.2 or later in a new terminal.

## Come back after a restart

When Rex restarts, it can open `bframe` again where it was, on the same session or commits. Rex only does this for programs you trust, so add these lines to its `init.lua`:

```lua
rex.set("resume.trust.bframe", { command = { "bframe", "--session", rex.match.name } })
rex.set("resume.trust.bframe-latest", { command = { "bframe" } })
rex.set("resume.trust.bframe-git", { command = { "bframe", "--git" } })
rex.set("resume.trust.bframe-commits", { command = { "bframe", rex.match.name } })
```

Keep them as four rules: with one rule and `flags`, Rex leaves out which session it was. Other terminals that know the [Program Resume Protocol](https://www.superlogical.com/rex/docs/build/program-resume) can do the same.

## Your data

Everything stays on your computer. Sessions are deleted 30 days after their last change unless you pin them; the Sessions list (`?`, then Sessions) pins and deletes, and Settings change the 30 days. Sessions are kept in `~/Library/Application Support/bframe` on macOS, `~/.local/state/bframe` on Linux and `%LOCALAPPDATA%\bframe` on Windows. Settings are in `~/.config/bframe`, or `%APPDATA%\bframe` on Windows. `BFRAME_HOME` puts both somewhere else.

## Work on it

`cargo setup` once, then `cargo test`, `cargo clippy --all-targets` and `cargo fmt`. The adapters are in `adapters`; `BFRAME_BIN` makes them use your own build.
