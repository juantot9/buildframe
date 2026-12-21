# Main screen prototype

Throwaway. It exists to choose a layout and a look, and it uses made-up data: no real Git, agent or storage.

```bash
cargo run --release
```

| Key | Changes |
|---|---|
| `1`–`5` | Layout: Steps, Code, One long page, What's left, Overview |
| `6`–`9` | Look: Timetable, Annotated edition, Airport signs, Your terminal |
| `0` | Dark or light |
| `-` | Colour or no colour |
| `=` | Sample: finished, agent working, session closed, empty |
| `` ` `` | Hide the prototype's own line |

Everything else is the product's own keys. The bottom line shows the useful ones, and `?` searches them all.

`cargo run --release -- --shot out.html 100x40 "27]c"` writes one frame as a page, after pressing those keys.
