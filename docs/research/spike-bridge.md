# Spike: an adapter, a bridge and SQLite, with no server

Run on 2026-12-21, macOS (Apple silicon), Claude Code 2.1.354, Git 2.51.2. The code is in `spikes/bridge` and is throwaway. Two short interactive Claude Code sessions ran in a scratch repository, with Haiku.

**It works. Nothing found asks for a server or a background process.** Windows is type-checked only in part, and nothing ran there.

## Answers

| Question | Answer |
|---|---|
| Can the Claude Code plugin talk to `bframe bridge`? | **Yes.** `$.process.open` holds a child with both pipes open. The first version polled a local web server instead. |
| Does a Message arrive in under 100 ms? | **Yes.** From saving it to the adapter having it: about 20 ms, and 45 ms at worst with four other processes writing. In a real session, the turn started 38 ms after saving. |
| Is the session ID kept after resume? | **Claude Code: yes, tested.** The plugin reconnected by itself. Pi, Codex and OpenCode offer resume by ID in their own help; not run. |
| Is a picture of the working tree fast enough? | **Yes.** 5,000 files: 76 ms for the first, about 50 ms after that, 280 ms with 300 changed files. |
| Does it run on Windows? | **Open.** The screen prototype type-checks for Windows and Linux. The bridge could not be checked from a Mac, because SQLite needs a C compiler for the target. |

An idle bridge used about 0.3% of a core, looking for messages every 20 ms.

## What a real session recorded

- An edit was credited to the agent, and a file made by `printf` to that shell command.
- A change made between turns became "Your edits". One made while the session was closed became "Outside this session".
- A question sent through the bridge started a turn, and its full answer came back (1,860 characters).
- Killing Claude Code in the middle of an answer left the Message as unknown and the Session as closed. No bridge was left running.
- The ignored file was not in the picture, and the pictures' objects went to our own folder, not the repository's.

## What the product must do that the spike does not

1. **Ask before sending what waited.** The spike hands over waiting messages as soon as a Session comes back. We agreed to ask once.
2. **Don't call a Message unknown too early.** Text typed during our turn was queued and became its own turn, but the spike marked our Message unknown. If that text starts the next turn, it did not join ours, and the Message is done.
3. **Stopping is its own state.** An interrupted turn is saved as failed today, and was not tested.
4. **Power cuts.** SQLite's full sync does not force the disk on macOS without `fullfsync`. Decide, then measure again.
5. **Filters.** Taking a picture runs the user's Git clean filters, such as Git LFS. Hooks and file-system monitors are off.
6. **Shell credit is by time.** A user's edit during a shell command is credited to that command. Say "during", not "by".
7. **Remove the old plugin.** It also owns `/buildframe`. The spike used `/bfspike`.
8. **Find the oldest Claude Code with `$.process.open`.** Only 2.1.354 was tested.

A shell command waits for the picture before it starts: about 35 ms in a small repository and 50 ms with 5,000 files, never more than 300 ms.
