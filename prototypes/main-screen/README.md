# Main screen prototype

Throwaway. It exists to settle the main screen, and it uses made-up data: no real Git, agent or storage. Settings are not saved between runs.

```bash
cargo run --release
```

The bottom line shows the useful keys, and `?` finds everything. Three keys exist only here: `=` changes the situation (finished, agent working, session closed, empty), `-` turns colour off, and `` ` `` hides the prototype's own line.

Your own theme is `my-theme.txt`. Choose "My theme" in the settings (`,`), then edit and save the file to see it change.

The first round, with five separate layouts, is in commit `0111b9c`.

`cargo run --release -- --shot out.html 100x40 "]c"` writes one frame as a page, after pressing those keys.
