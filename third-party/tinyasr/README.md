# tinyasr, as openctrl uses it

This library turns speech into text on the computer itself. It is not ours.

- **From:** <https://github.com/dkaraush/tinyasr>, commit `c2e03f26442ab2e4b9e14c3919a85eede2f86d84` of 2026-12-29.
- **License:** Apache License 2.0, see [LICENSE](LICENSE). The models are under the same one.
- **Why a copy is here:** the package store has only version 0.1.0, and that one still has the old license, GPL 3.0 or later. We
  cannot use it. The repository of the library holds about 2 GB, so no build should load it either.
- **What is here:** `Cargo.toml`, `LICENSE` and `src`. The models, the web page and the C headers are not.
- **What we changed:** in `src/tinypar.rs`, three tests named a folder in the home folder of its author. Our check refuses such
  paths, so only the name of the file is left there. At the end of `Cargo.toml`, a few lines keep the library out of our
  workspace and our lints. Everything else is as it was. `rustfmt.toml` and this file are ours.

**This copy goes away** as soon as the package store has a version under the Apache License. Then `crates/openctrl-speech` takes
that one, and this folder is deleted.

**For a newer commit:** copy the three again, make the same changes, and write the new commit here, in
`crates/openctrl-speech/src/small.rs` and in `packaging/licenses/more/tinyasr.txt`. A test compares the three. The models have
addresses with the commit in them, so look at their sizes and hashes too.
