# CLAUDE.md

The `glossyshot` command: styles screenshots locally. Written in Rust.

- Build and test only through Docker: `bin/check` before committing, `bin/build` after changing Rust code.
  The Rust version is pinned in `rust-toolchain.toml` and `docker/Dockerfile`: keep them in step.
- Logic goes in `glossyshot-core`, which does no file or network I/O. Keep the CLI crate thin.
- Prototype first and refactor once it's proven. Don't over-build.
- Write plain, readable code over clever code: guard clauses over nesting, `if`/`match` over combinator chains
  that hide control flow, and named steps over long one-liners. Don't nest constructors: build the value on its
  own line, then use it.
- Use a small named struct, not a tuple, for more than 2 values passed around or returned.
