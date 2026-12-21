# Working on BuildFrame

Read `PRODUCT.md` for what it is, `GLOSSARY.md` for the words, and `docs/plan.md` for the current stage. `docs/learnings.md` has facts from the first version, which lives on `main`.

- Build only what the current stage needs.
- Keep every hand-written file under 20,000 bytes (about 5,000 tokens). When one nears 12,000, put the next responsibility in a new file. The pre-commit hook enforces the limit with no exceptions; generated files opt out with `linguist-generated` in `.gitattributes`.
- Test the five guarantees, how Steps are grouped, and screens through snapshots.
- Copy facts from `main`, not code.
