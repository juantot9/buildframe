# Product

<!-- impeccable:product-schema 1 -->

## Platform

terminal

<!-- A native terminal app written in Rust. Web and mobile conventions do not apply. -->

## Users

Developers who code with a terminal agent (Claude Code, Pi, Codex or OpenCode)
and want to follow and review what it does to their code. The author is the
first daily user; it is built to be shared with anyone.

They keep the agent and BuildFrame side by side in a multiplexer, or in two
tabs, and look from one to the other.

## Purpose

BuildFrame improves what you see and can do while coding with an agent. It
shows the code the agent changed, message by message, live or afterwards, and
lets you comment on any line and send that to the agent.

It is not an agent, an editor or a harness manager. It never launches, stops
or configures the agent.

## What it does

- **Session and Steps.** One Step per message you send to the agent, titled
  with that message, with its changes in order. Your own edits between
  messages are a separate Step. Fixed rules do the grouping; no AI calls.
- **Live or afterwards.** While the agent works, the view can follow it.
- **Comments.** On any line, one at a time or several sent together.
- **Reviewed marks.** On a file or a Step. They reopen if the code changes.
- **Show me.** When you ask, the agent can move your view with
  `bframe show <file:line | step>`. It never moves while you are typing.
- **Git changes and commits** can be reviewed with no agent at all.
- **Open in your editor** at the current line.
- **Plans.** A plan is a Markdown file: comment on its lines, compare its
  versions, approve one, and ask the agent to implement it.

## Rules

1. **Show code, not the conversation.** The user already sees the agent's
   session. BuildFrame does not repeat its text. The one exception: a message
   sent from BuildFrame gets its full answer in BuildFrame.
2. **Add nothing to the agent's context** unless the user asks.
3. **Never move what the user is reading**, or where their cursor is. The rest
   of the layout may change.
4. **Easy to read, easy to follow.** Room to breathe matters more than fitting
   more lines.
5. **Keys are easy to find, follow and use.** There is no fixed limit, but
   nobody should need to memorise a list.
6. **A strong default, then easy configuration.** It is good with no setup.
   People review code in different ways, so views, spacing and themes can be
   changed in seconds, and the change shows at once.

## Guarantees

There are five. Add another only when a real problem calls for it.

1. A message is sent exactly as written.
2. It is saved before it is sent.
3. It is never sent again automatically.
4. An unknown outcome is shown as unknown.
5. What the agent claims looks different from what BuildFrame observed.

## Constraints

- One binary, no runtime to install and no background process.
- macOS, Linux and Windows, tested on all three from the first code commit.
  Rex and WezTerm are checked by hand; so is Windows Terminal.
- Everything stays on the machine: no telemetry and no network calls.
- Fully usable by keyboard. The mouse works everywhere.
- Readable on light and dark terminals. Colour is never the only signal.
- It works in a narrow split pane as well as at full width.

## What is stored

The user's messages, their comments, the answers to messages sent from
BuildFrame, which files each edit touched, copies of the changed files, and
which changes the user has looked at, as numbers without their code. It
does not store the agent's other text, reasoning, tool output or command
output. Git-ignored files are never copied.

Sessions are deleted 30 days after their last activity unless pinned. The
number of days is configurable, and one action deletes a Session.
