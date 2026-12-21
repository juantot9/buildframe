# What users complain about when following an agent's code changes

Researched 2026-12-21. CC = Claude Code, CX = Codex, OC = OpenCode, PI = Pi. "r" is the reaction count on the original post that day. Quotes are exact. **Inference** and *Design* are ours.

## 1. The answer

1. Many users want to see every change as it happens, and object when Codex or Claude Code collapse diffs.
2. Other users want the opposite: the diffs out of the chat. A separate code pane serves both groups.
3. The strongest gap for us is trust in the record: which prompt made this change, and was it the agent, a shell command, another session or me?
4. The second gap is the comment loop: comment on lines, keep the draft, send, see the answer, know what is now outdated.
5. The third is review progress: what have I already checked, and did it change since?
6. Undo has the most reactions of any review topic, but it is risky and only a "later maybe" for us.
7. **The harnesses are catching up.** Claude Code has a live side panel with per-turn diffs. OpenCode has a full-screen diff viewer with "Last turn" and reviewed marks. A side pane is no longer new.
8. Scroll jumps and flicker drew the most reactions overall. We cannot fix the harness, but we must not repeat it.

## 2. Ranked problems

The order is our judgement: user demand and how well a side app can answer it.

| # | Problem | Harnesses | Evidence | Strongest link | Verdict |
|---|---|---|---|---|---|
| 1 | Diffs collapsed, cut short or hidden | Claude Code, Codex; OpenCode in approvals | 7 issues found, top r34 (desktop) and r33 (Codex terminal) | [CX 41522](https://github.com/openai/codex/issues/41522) | BuildFrame can help |
| 2 | Cannot tell what one prompt changed | Claude Code, OpenCode, Codex app | 6 issues found, top r22 | [CC 18541](https://github.com/anthropics/claude-code/issues/18541) | BuildFrame can help |
| 3 | Shell edits or other sessions' edits missing or wrongly credited | Claude Code | 6 issues found, top r45 | [CC 87575](https://github.com/anthropics/claude-code/issues/87575) | BuildFrame can help |
| 4 | No comments on code lines in the terminal | Claude Code, OpenCode | 5 harness issues, all r0-r18; stronger in companion tools (r28, r25) | [OC 5102](https://github.com/anomalyco/opencode/issues/5102) | BuildFrame can help |
| 5 | No memory of what was reviewed | Companion tools; none found for the harnesses | 3 issues, top r22 | [hunk 646](https://github.com/modem-dev/hunk/issues/646) | BuildFrame can help |
| 6 | Too much code; review fatigue | All | 5 Hacker News posts, one of them disagreeing | [HN 47418016](https://news.ycombinator.com/item?id=47418016) | partly |
| 7 | Revised plans must be reread in full | Claude Code | 11 issues have "plan" and "diff" in the title, top r9 | [CC 26043](https://github.com/anthropics/claude-code/issues/26043) | BuildFrame can help |
| 8 | Undo of code missing, partial or destructive | Codex, OpenCode, Claude Code | 7 issues found, top r567 | [CX 9203](https://github.com/openai/codex/issues/9203) | partly |
| 9 | View jumps or flickers while reading | Claude Code; less in Codex, OpenCode, Pi | Claude Code: 765 issues with "scroll" in the title, 212 with "flicker"; top r836 | [CC 3648](https://github.com/anthropics/claude-code/issues/3648) | not ours |
| 10 | Hard-coded colours, low contrast, no word-level diff | All but Pi (only small reports) | 8 issues found, top r25 (tuicr), r20 (OpenCode) | [OC 7023](https://github.com/anomalyco/opencode/issues/7023) | BuildFrame can help |
| 11 | tmux, Zellij and Windows breakage | All | 7 issues found, top r135, fixed | [CX 2558](https://github.com/openai/codex/issues/2558) | partly |
| 12 | Keys: conflicts, no remapping, hard to discover | OpenCode mostly | Weak for review; 4 issues, top r41, mostly about typing | [OC 4997](https://github.com/anomalyco/opencode/issues/4997) | partly |

Counts include duplicates, closed issues, and some desktop or VS Code reports.

## 3. The top eight

**1. Hidden diffs.** Codex limited inline previews to 12 rows. One user wrote: "I want to inspect every code change, because it's the only way to stay on top" ([CX 41522](https://github.com/openai/codex/issues/41522)). Codex reverted that, but an open request says its full-screen mode shows three lines ([CX 47390](https://github.com/openai/codex/issues/47390), r26). Claude Code users report the same ([CC 110859](https://github.com/anthropics/claude-code/issues/110859); desktop [CC 61280](https://github.com/anthropics/claude-code/issues/61280), r34). Yet [CC 37951](https://github.com/anthropics/claude-code/issues/37951) (r149, open) asks to hide inline diffs completely.
*Design:* show full hunks by default. If something is folded, say how many lines and open it with one key.

**2. Changes per prompt.** An OpenCode user must "scroll back through the chat history to reconstruct what changed" ([OC 5102](https://github.com/anomalyco/opencode/issues/5102)). A desktop user wants a last-turn view with "normal scrolling through the full set of changes" ([CC 36661](https://github.com/anthropics/claude-code/issues/36661)). Codex's app has one, reported to show the wrong turn ([CX 40830](https://github.com/openai/codex/issues/40830)). Claude Code's terminal now has turn views (T1, T2), so this is partly solved there.
*Design:* Steps are the right unit. Let the user scroll a whole Step, not only open file after file.

**3. Trust in the record.** Claude Code's auto mode told the model to edit through the shell, which broke rewind and hid diffs ([CC 87575](https://github.com/anthropics/claude-code/issues/87575)). A legally blind user there says the diff is "the only channel I have to know what changed in a file". Claude Code later added diffs for shell commands, so the hiding is partly fixed. But its docs say shell changes appear "only under `Current`", not in turn views ([docs](https://code.claude.com/docs/en/interactive-mode.md#review-changes-with-%2Fdiff)). Parallel sessions also get credited with each other's edits ([CC 97146](https://github.com/anthropics/claude-code/issues/97146), open; [CC 95854](https://github.com/anthropics/claude-code/issues/95854), open). Branch switches also looked like new edits ([CC 95930](https://github.com/anthropics/claude-code/issues/95930)).
We found no popular request to separate *the user's own* edits from the agent's. That part of the plan is inference.
*Design:* build Steps from the files on disk, not only from edit events. When the author is uncertain, label it "unknown", never guess. Mark branch switches and rebases as such.

**4. Comments on lines.** The Claude Code routine is: "scroll up, find the passage, copy it, scroll back down, paste it" ([CC 96081](https://github.com/anthropics/claude-code/issues/96081)). Its terminal panel can attach only a whole file's diff ([CC 113786](https://github.com/anthropics/claude-code/issues/113786), open). OpenCode has the same open request ([OC 50561](https://github.com/anomalyco/opencode/issues/50561)), which also asks for drafts that survive closing and a mark when the code has changed. Agents also misread comments that give a line number without old or new side ([OC 68814](https://github.com/anomalyco/opencode/issues/68814), fixed).
*Design:* send file, side, line range and the quoted code. Save drafts at once. Collect several comments, then send together.

**5. Review progress.** hunk users want reviewed files to fold: it gives "a measure of progress and see what remains" ([hunk 646](https://github.com/modem-dev/hunk/issues/646)). One commenter moved to tuicr for this. herdr-reviewr users ask for an "unreviewed" view showing what changed since the last review ([reviewr 87](https://github.com/persiyanov/herdr-reviewr/issues/87), r11). OpenCode's viewer has reviewed marks, but its [source](https://github.com/anomalyco/opencode/blob/dev/packages/tui/src/feature-plugins/system/diff-viewer.tsx) holds them in memory and clears them when the file list is rebuilt.
*Design:* keep marks on disk, tied to content. When a reviewed file changes, show only the new part.

**6. Fatigue.** "The review process has become a severe bottleneck to me" ([HN 47418016](https://news.ycombinator.com/item?id=47418016)). Another writes that code comes "in amounts that exceed what someone can review in one or two sittings" ([HN 48009931](https://news.ycombinator.com/item?id=48009931)). Opinions split: a user who keeps lazygit beside each agent says scrolling changes went "from necessary to just out of curiosity" ([HN 49979086](https://news.ycombinator.com/item?id=49979086)).
*Design:* show the size of a Step before its content. Make stopping and resuming easy.

**7. Plans.** "I get to the point I just give up and don't review it anymore" ([CC 26043](https://github.com/anthropics/claude-code/issues/26043), r9, closed as not planned). Crit was built for the same reason: after an update "you start over from scratch" ([HN 47322273](https://news.ycombinator.com/item?id=47322273)). Claude Code has very recently added a plan sidebar with line comments ([docs](https://code.claude.com/docs/en/permission-modes.md#plan-in-a-sidebar)), so commenting alone is no longer a gap there. Its docs mention no diff between versions.
*Design:* open a revised plan on what changed, with one key for the full text.

**8. Undo.** Codex removed `/undo`; the request to restore it has r567, and `/rewind` with code has r237 ([CX 11626](https://github.com/openai/codex/issues/11626)). Both are open. OpenCode shows the danger: one user reports `/restore` rewrote 15,232 files ([OC 53560](https://github.com/anomalyco/opencode/issues/53560); their account). Claude Code has rewind, but files changed only by shell commands [are not restored](https://code.claude.com/docs/en/checkpointing.md).
*Design:* if we add this, start with one hunk or file, preview it, and refuse when the file changed later.

**Also for the design (9-12).** Users were thrown to the top while "reviewing code edits while scrolled up" ([CC 1486](https://github.com/anthropics/claude-code/issues/1486), r96, fixed). [CC 826](https://github.com/anthropics/claude-code/issues/826) (r822) is still open. Claude Code's docs offer fullscreen mode as the cure, but that broke tmux copy mode ([CC 60185](https://github.com/anthropics/claude-code/issues/60185), r27, open). OpenCode users asked for no automatic scrolling ([OC 7659](https://github.com/anomalyco/opencode/issues/7659), r28, not planned).
*Design:* new changes must never move the reader's line. Show "3 new changes" and let the user go there. Follow mode is a visible choice that ends when the user scrolls.
On colour, bright fixed backgrounds cause "serious eye strain" ([CX 12912](https://github.com/openai/codex/issues/12912), fixed), and a colour-blind theme that follows light and dark is requested ([CC 92299](https://github.com/anthropics/claude-code/issues/92299)). Respect the terminal's palette, and highlight changed words. On Windows, line endings can make untouched files look modified ([OC 27276](https://github.com/anomalyco/opencode/issues/27276)).

## 4. Existing companion tools

| Tool | Does well | Users complain about |
|---|---|---|
| [herdr-reviewr](https://github.com/persiyanov/herdr-reviewr) (1,068 stars) | **Closest to our plan.** Terminal pane, last-turn diff, line comments sent to all four harnesses, footer shows the next step | Sending and last turn need the herdr multiplexer. No reviewed marks ([reviewr 87](https://github.com/persiyanov/herdr-reviewr/issues/87)). `q` discarded all unsent comments ([reviewr 119](https://github.com/persiyanov/herdr-reviewr/issues/119), fixed) |
| [hunk](https://github.com/modem-dev/hunk) (10,067) | Review-first terminal diff, watch mode, agent notes beside code | Comments lost on quit ([hunk 113](https://github.com/modem-dev/hunk/issues/113), r48, open). Notes are one-way ([hunk 115](https://github.com/modem-dev/hunk/issues/115), r28, open). Watch mode stopped responding ([hunk 543](https://github.com/modem-dev/hunk/issues/543), fixed); freezes if a file changes while a comment is being written ([hunk 1370](https://github.com/modem-dev/hunk/issues/1370), open) |
| [tuicr](https://github.com/agavra/tuicr) (3,820) | Reviewed marks, vim keys, line and range comments | Asked for word diff ([tuicr 184](https://github.com/agavra/tuicr/issues/184), r25, done). View jumped into the next file ([tuicr 794](https://github.com/agavra/tuicr/issues/794), done). |
| [revdiff](https://github.com/umputun/revdiff) | One user likes that they can comment on a plan "without leaving the terminal" ([HN 47745484](https://news.ycombinator.com/item?id=47745484)) | Launched by the agent, so a 10-minute limit killed it and lost comments ([revdiff 262](https://github.com/umputun/revdiff/issues/262), fixed) |
| [Plannotator](https://github.com/backnotprop/plannotator) (17,673) | Marks up plans and diffs; many harnesses | Browser-based. Feedback ended the session ([Plannotator 1116](https://github.com/backnotprop/plannotator/issues/1116), r19, open). Opened when not wanted ([Plannotator 479](https://github.com/backnotprop/plannotator/issues/479), r10) |
| [difit](https://github.com/yoshiko-pg/difit) (3,408) | GitHub-like page, comments from the command line | Reviewed marks stayed after the file changed ([difit 177](https://github.com/yoshiko-pg/difit/issues/177), done) |
| lazygit, Claude Squad, Crystal | Some users keep lazygit beside the agent | lazygit: wants a full-screen diff ([lazygit 1113](https://github.com/jesseduffield/lazygit/issues/1113), r44, open). Claude Squad: diff scroll keys fail in Mac Terminal ([Claude Squad 137](https://github.com/smtg-ai/claude-squad/issues/137)). Crystal: diff does not refresh ([Crystal 97](https://github.com/stravu/crystal/issues/97)) |

**What Claude Code's `/diff` panel still lacks**, from its docs: it needs fullscreen mode, git and 110 columns. It has no line comments and we saw no reviewed marks.

**Inference:** no single tool we found combines Steps that include shell edits, the user's own edits, lasting reviewed marks and comment answers, across harnesses, without a specific multiplexer. That combination is our case, not any single feature.

## 5. Candidate directions for the main screen

1. **Step first.** A timeline of Steps leads; the selected Step's code fills the rest. (Problem 2)
2. **Code first.** One file fills the screen; Step, file and position sit on one quiet line, lists open on demand. (Problems 1, 9)
3. **One long page.** The whole Step scrolls as one document, with the file name fixed at the top. ([CC 36661](https://github.com/anthropics/claude-code/issues/36661), [PI 12091](https://github.com/earendil-works/pi/issues/12091))
4. **What is left first.** Opens on unreviewed code only, with progress; reviewed parts fold away. (Problems 5, 6)
5. **Live first.** The newest change leads; scrolling pins the view and new changes wait in a counter. (Problems 1, 9)
6. **Conversation on code first.** Open comments and answers lead, each beside its lines, with state: draft, sent, answered, outdated. (Problem 4)
7. **Overview first.** The Step's shape leads: files, sizes, who changed them; then code. (Problems 3, 6)

1, 2 and 4 have the best support. 5 and 6 may work better as modes than as the main screen. 7 is the weakest: it rests mostly on our inference.

## 6. Proposals outside the current plan (owner decides)

1. **"Since I last looked".** Show changes across Steps since the last review. ([reviewr 87](https://github.com/persiyanov/herdr-reviewr/issues/87))
2. **Uncertain author label.** Mark changes with an unknown or shared source instead of guessing. ([CC 97146](https://github.com/anthropics/claude-code/issues/97146))
3. **Noise filters.** Ignore whitespace ([hunk 794](https://github.com/modem-dev/hunk/issues/794), r21); fold tests and generated files, always with a visible count.
4. **Search inside the diff**, not only file names. ([hunk 463](https://github.com/modem-dev/hunk/issues/463), r11)
5. **Word-level highlighting** as a default. ([tuicr 184](https://github.com/agavra/tuicr/issues/184), [OC 7023](https://github.com/anomalyco/opencode/issues/7023), [CX 35496](https://github.com/openai/codex/issues/35496))
6. **Draft safety.** Save each comment while typing; quitting never loses it. ([hunk 113](https://github.com/modem-dev/hunk/issues/113), [reviewr 119](https://github.com/persiyanov/herdr-reviewr/issues/119))
7. **Send now or collect.** The user chooses; nothing is sent by itself. ([Plannotator 1116](https://github.com/backnotprop/plannotator/issues/1116))
8. **Guided order.** The agent suggests a reading order for a large Step. Weak evidence: [tuicr 504](https://github.com/agavra/tuicr/issues/504) and new tools such as Revue ([HN 49511126](https://news.ycombinator.com/item?id=49511126)).
9. **Screen-reader and no-colour mode.** Few reports, but severe. ([CC 87575](https://github.com/anthropics/claude-code/issues/87575) comments)

## 7. Method and gaps

- **Used:** GitHub search and API (read only), sorted by reactions; issue bodies and some comments; Hacker News through its Algolia API; Claude Code's docs and changelog; OpenCode's source. We read about 75 issue bodies, not all matches.
- **Reddit: not covered.** It answered 403 to automated access, so we stopped.
- **Conductor:** no public issue tracker found at the two addresses we tried. delta: only issue titles seen.
- **Pi is thin.** 17 issues have "diff" in the title and none had reactions. Low numbers do not prove satisfaction.
- **Bias:** reactions favour old issues and big projects. Many issues are closed as "not planned", in Claude Code often for inactivity, so closed does not mean solved.
- **Not tested:** we did not run any tool. "Fixed" means the issue is closed as completed or the changelog says so.
- **No evidence found** for users asking to separate their own edits from the agent's. Ask real users before giving it much screen space.
