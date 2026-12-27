# What we learnt from the first version

The first version lives on `main`. It worked, but every change was slow. Read
it for facts, not as a model to copy.

## Why it became slow and hard

- **About 82,000 lines for one feature.** Some 50,000 were the engine: consent records, receipts, capability snapshots and evidence profiles. Importing old reviews alone took 6,000.
- **Two UI files reached 246 KB and 197 KB.** The size budget came too late, so they were frozen and not fixed.
- **Process grew with the code.** Issue numbers reached WF-322, many with long evidence logs.
- **A background process** brought locks, sockets, version clashes ("an older build is still running") and most of the Windows work.
- **CI was slow and often red.** Every push ran the whole check in four jobs (two systems, two Node versions). Of the last 33 runs up to December 2026, 11 passed, 14 failed and 8 were cancelled. Finished runs took 9 to 23 minutes. In the three failures we opened where a job really failed, only one of the four jobs did, which suggests unreliable tests.
- **Windows came late.** The port touched 178 files and never merged.

## What the owner disliked in the interface

Sizes of elements jump. Changes are hard to read and move through. Everything
is too condensed. Too many keys to remember. The look itself.

## What worked, and carries over

- Submitting to a session the user already has open, instead of launching one.
- One shared connector kit. The Pi adapter shrank from 819 to 446 lines and Claude's from 596 to about 165.
- A 58-line Python program could speak the public wire. Two lessons from it: the end of a turn must also mean "idle", and events should not need acknowledging.
- **One rule for outcomes:** a result belongs to our Message only if our turn started and nobody else's input joined it. Otherwise it is unknown.
- State shown as a glyph and a word, not by colour alone.

## Harness facts (November 2026; check again before use)

| Harness | How we get in | Watch out for |
|---|---|---|
| Claude Code 2.1.310+ | Plugin module: `prompt.submit`, `turn.start` (has the prompt text), `turn.complete` (has the answer) | Turns with an `agentId` are subagents. `/clear`, `/resume` and `/branch` end the session. A submit resolves only once its turn starts. `$.process.open` (seen in 2.1.354) keeps a child's two pipes open. |
| Pi 0.80.6+ | Extension events: `input`, `agent_start`, `tool_call`, `agent_settled` | Switching, forking or moving in the session tree ends the connection. In 1.11, tools of one message run at once; a follow-up joins the run with no `before_agent_start`, only a user `message_start`; and `sendUserMessage` does not say when it could not start. |
| Codex 0.170.0+ | A second client on its own app-server; events carry turn IDs | No custom slash commands. `--no-daemon`, `--profile` or `-c` make it unreachable. Enter during our turn joins it. |
| OpenCode 2.3+ | Server plugin with a real `/buildframe` command and message IDs we choose | Turn ends are reported per session, not per message. Prompts join a running turn by default. |

## Speed we have to beat

| Action | Old version |
|---|---|
| Start to first screen | about 0.4 s |
| Open a review, 5,000 files with 300 changed | 1.4 s, or 3.7 s with a stale Git index |
| Key press to new frame | 15–24 ms |

Every read ran 7 Git processes, and so did idling, every 2 seconds. Check the
working tree once per change, not once per read.

## Windows

- Look for `git.exe`, never `.cmd` or `.bat`, and start it hidden or console windows flash.
- Creating symlinks needs special rights. Don't depend on them.
- Replacing a file fails while another program has it open; antivirus does that briefly.
- A folder can't be deleted while a process is working in it.
- Without the kitty keyboard protocol, some keys look the same: Tab and Ctrl+I, Enter and Ctrl+M.
- Compare line endings the way Git does, or CRLF files look fully rewritten.
- The app must handle Ctrl+V paste itself in some consoles.
