# OpenTUI spike

Throwaway. The results are in `docs/research/spike-opentui.md`. It shows the main screen prototype's made-up session with OpenTUI's Rust crate.

OpenTUI's native library is not in the repository. Get it once, from this folder (this is Windows x64; the other systems have their own archive in the same release):

```sh
gh release download v0.9.19 -R anomalyco/opentui -p opentui-native-v0.9.19-windows-x64.zip
unzip opentui-native-v0.9.19-windows-x64.zip -d vendor/opentui-native
```

Run Cargo from this folder too, so it finds the library:

```sh
cargo run --release        # or `-- 3` for the Step with 60 files
cargo test --release
cargo run --release --example measure limiting <program> <another program>
```

The bottom line shows the keys. `a` makes an answer arrive, to see that the line being read stays where it is.
