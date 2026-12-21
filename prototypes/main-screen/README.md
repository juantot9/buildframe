# Main screen prototype

Throwaway. It exists to settle the main screen, and it uses made-up data: no real Git, agent or storage. Settings are not saved between runs.

```bash
cargo run --release
```

The bottom line shows the useful keys, and `?` finds everything. `h` `j` `k` `l` move like the arrows everywhere. Three keys exist only here: `=` changes the situation (finished, agent working, session closed, empty), `-` turns colour off, and `` ` `` hides the prototype's own line.

The default theme is made from your terminal's own colours. If the terminal does not say what they are, it falls back to the 16 basic colours.

`Shift+Space` reads back in terminals that can tell it apart from `Space`; `b` does the same in all of them.

Your own theme is `my-theme.txt`. Choose "My theme" in the settings (`,`), then edit and save the file to see it change.

The first round, with five separate layouts, is in commit `0111b9c`.

`cargo run --release -- --shot out.html 100x40 "]c"` writes one frame as a page, after pressing those keys.
