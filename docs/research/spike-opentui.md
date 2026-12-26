# Spike: the diff reader and comment box on OpenTUI

Run on 2026-12-26, Windows 11, OpenTUI 0.9.19 (its Rust crate), Rust 1.100.1. The code is in `spikes/opentui` and is throwaway.

**Decided the same day: the owner moved the app to OpenTUI.** What the move found is at the end.

**It works, and nothing found blocks a move. Speed is no reason to move or to stay. The choice is between a real comment editor and text selection, and a program about 10 MB larger with a native library in every build.**

## Measured

Same made-up session, same build settings, 120x40, each program in a Windows pseudo-terminal, taking turns. The ratatui side is `prototypes/main-screen`, which also draws the Steps panel, so it does more work per frame.

| | OpenTUI spike | ratatui prototype |
|---|---|---|
| Start to first screen, median | 24 ms | 22 ms |
| `j` or `k` to the whole new frame, median | 0.5 ms | 1.6 ms |
| Typed letter to the whole new frame, median | 0.5 ms | 1.6 ms |
| Program size | 10.5 MB | 0.8 MB |

- The app itself is 3.4 MB today. On OpenTUI it would be about 13 MB (an estimate; it was not built).
- The Step with 60 files and 300 changes opens in 27 ms.
- Idle, it used no measurable CPU in 6 seconds, and 10 MB of memory. The app's own idle cost was not measured.

## What OpenTUI gives us

- **A comment editor**: moving inside the text, undo, word keys, selection and paste. Ours only types and deletes at the end.
- **Selecting code with the mouse**, without the line numbers. We have nothing for this.
- **Wrapping, gutters and room for comments** come from its layout. Tests run on a manual clock and check whole frames.
- Not tried: copying to the clipboard for real, the live light and dark switch, Rex's program resume, its tree-sitter colours.

## What it does not give us

- **Its `Diff` widget does not fit.** It has no changed words, nothing can go between its lines, and it shows one file. We join `Code` and `LineNumbers` ourselves, and split a change at each comment.
- `Code` takes colours only from tree-sitter. Our own go in through its text buffer.
- After wrapping, a widget does not say which row a line is on. A second text view has to measure it.
- **Keeping the line being read in place is still our work.** In the layout callbacks, `rect()` is the last frame's; only `on_resize` has the new size. Done that way, the line does not move in any frame.
- It paints its own background unless the theme's is transparent.

## What it costs

- Every build, and every CI job, needs a native library of 14 to 17 MB for its system, from the release that matches the crate exactly.
- The library holds FFmpeg, under the LGPL. We ship the notices, or build the library ourselves without it, which needs Zig.
- The app's drawing, input and screen tests are rewritten. Core, bridge, storage and Git do not change.
- OpenTUI moves fast: 0.9.0 to 0.9.19 took five weeks.

## Not checked

macOS and Linux. The spike ran in Rex and WezTerm on Windows, in background tabs, and was looked at through their captures.

## The move

- The screens still draw on a grid of our own, which one custom widget hands to OpenTUI. Over 924 screens in five sizes, every theme, and a dark, a light and an unknown terminal, each row came out the same as on ratatui.
- The comment box is OpenTUI's `Textarea`.
- Selecting code with the mouse is ours (`selecting.rs`), with OpenTUI's mouse events and clipboard. The owner chose it over the reader on `Code` and `LineNumbers`: `Code` does not say where its selection is, so wraps would be copied too; when its text changes, the selection stays on the same cells and not on the same text; and `LineNumbers` has one colour for all numbers, so it cannot show our cursor.
- News from another thread must not queue one by one: while an editor has the terminal nothing takes them, and at 4,096 OpenTUI refuses more. Only the newest reading waits.
- Tree-sitter understands a change cut from the middle of a file. It reads about 30 lines in a millisecond, so what it read is kept (`parsing.rs`), and it adds 7.8 MB to the program.
- Every clock in the app is OpenTUI's `App::now`, so tests move time by hand.
- Measured: the program is 13.2 MB (it was 3.4). Idle CPU is the same as before, and memory is 11.5 MB (it was 9).
- Bold and dim together is ambiguous: some terminals show only the one sent last. Our grid keeps only the one laid down last.
- On Windows, closing the window while the app runs ends it after 4 seconds, not at once, and what was typed in the last 0.3 seconds is not saved (it was not before either). A shorter `close_timeout` did not help.
- A custom key handler must stop the event, or OpenTUI also acts on it: Tab moves its focus, and Ctrl+C ends the app before a comment is saved.
