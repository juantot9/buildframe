# Glossary

Use these words in the interface, the code and the docs.

- **Session**: one conversation in a harness, recorded for one repository. It keeps its identity when the harness resumes it.
- **Pinned**: the user's mark on a Session that keeps it from being deleted automatically with old ones.
- **Step**: the changes made after one user message, up to the next one. A message from BuildFrame is a Step even if no code changes.
- **Your edits**: a Step holding changes the user made between agent turns.
- **Outside this session**: a Step holding changes found when a Session reconnects. They are not credited to anyone.
- **Shared change**: a change made while two Sessions were editing the same file. BuildFrame does not guess whose it is.
- **Unknown author**: the label for a change BuildFrame cannot credit to the agent, the user or a shell command it saw.
- **Earlier Steps**: the ones before the latest, one line each in the list; all but the last few wait behind one row. The Step being read is always listed whole.
- **Change**: one edited region in one file. "Next change" moves through these.
- **New**: a change that came after the user last looked at its Session. It stops being new once it was on screen and the user moved past it, or when its file is marked reviewed. An edited change is new again. The user's own edits never are, nor is anything the first time a Session is opened.
- **Comment**: a note on a line. It follows the line; if the code changes, it is marked "code changed" and keeps the original.
- **Message**: one or more Comments, or a question, sent to the agent together.
- **Answer**: the agent's reply to a Message. Only Messages have one in BuildFrame.
- **Reviewed**: the user's mark on a file or Step. It reopens if the code changes.
- **Follow**: the view moves with the agent's edits until the user moves the cursor.
- **Harness**: the agent program: Claude Code, Pi, Codex or OpenCode.
- **Adapter**: the small plugin inside a harness. It reports turns and submits Messages, nothing else.
- **Bridge**: the `bframe bridge` process an Adapter talks to. It holds all the shared logic.
- **Commit**: a Git commit, read as a Step. A range of them reads like a Session.
- **Plan**: a Markdown file reviewed like code, whose versions are Steps.

Message states: **not sent**, **waiting**, **working**, **done**, **failed**, **unknown**.
