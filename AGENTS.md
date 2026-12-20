# Agent instructions: Devilish

- Read `docs/ARCHITECTURE.md` first. `devilish_sim` stays free of Bevy, floats, clocks and I/O.
- Before committing: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `RUSTDOCFLAGS="-D warnings" cargo doc -p devilish_sim --no-deps`.
- Check visual changes with a picture, for example
  `target/debug/devilish --mash 3 --boxes --screenshot-at 420 --screenshot <scratchpad>/a.png`.
- **Meshy costs money.** The cap for the whole project is 1,200 credits. Announce the cost of every
  batch and wait for approval. Log every call in `art/manifest.json` and download results at once:
  they expire after about three days. Use `swift`, never `prime`, for text to motion.
- Binary assets go through Git LFS (`.gitattributes`). Record the source and licence of everything
  that was not made for this project in `docs/CREDITS.md`.
- CI builds only the simulation. Full builds run on tags or by hand, because the runner shares its
  machine with production services.
- Names, texts and looks are original. Do not copy from Mortal Kombat or other games.
