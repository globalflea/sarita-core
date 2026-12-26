# Sarita Core

Data structures and algorithms in Rust that the other Sarita crates build on: a write-ahead log (asynchronous and
synchronous) with replication, collections, hashing, 2D geometry, graph and tree layout, seeded random numbers, a
spreadsheet formula engine, mind-map trees, and retry and de-duplication helpers. It is a library; there is nothing to
run.

## Status

Version 0.x: the interface may change between versions.

## Use

The crate is not on crates.io. Depend on it by git tag (replace `<tag>` with one from the repository's tag list):

```toml
[dependencies]
sarita-core = { git = "https://github.com/globalflea/sarita-core", tag = "<tag>" }
```

Features:

- `async` (on by default): the parts that need Tokio, such as the asynchronous log and replication. Turn default features
  off to use only the synchronous parts.
- `ffi` (off by default): helpers for building a C interface.

## Build and test

Needs Rust 1.85 or newer.

```sh
cargo build
cargo test
cargo test --no-default-features
cargo test --all-features
```

## How this was built

Much of this code was written with AI coding assistants, Anthropic's Claude and Google's Gemini, under the author's direction and review. The author is responsible for it.

## Licence

Apache License, Version 2.0; the easing curves, the glob matcher and the test for a point in a polygon are derived from work
under other open licences. See [LICENSE](LICENSE), [NOTICE](NOTICE) and [LICENSES](LICENSES).
