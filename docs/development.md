**English** | [日本語](development.ja.md)

# Development

## Building

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-fifo-tic-tac-toe uses Rust edition 2024, [ratatui](https://ratatui.rs) for drawing and [clap](https://docs.rs/clap) for the command line. Its structure follows [rs-tic-tac-toe](https://github.com/akitenkrad/rs-tic-tac-toe).

## Source layout

| File | Role |
|---|---|
| `src/main.rs` | Command-line parsing, the event loop and `replay --print` |
| `src/lib.rs` | Exposes the modules below as a library for the integration tests |
| `src/game.rs` | Rules: timing rules T1–T3, capacities, mark queues, line and repetition detection. Independent of the UI |
| `src/solver.rs` | Packing positions into `u64`, building the reachable position graph and retrograde analysis |
| `src/ai.rs` | Difficulty levels, CPU move selection and a small xorshift RNG |
| `src/record.rs` | Reading and writing `.fttrec` records |
| `src/i18n.rs` | English and Japanese text for everything the user sees |
| `src/app.rs` | Screens, input, normal and replay modes, background solving, animations and the session tally |
| `src/ui.rs` | Drawing |

The solver runs on a background thread, once per combination of rule and capacities, and its results are cached for the session. The CPU, the hint and the evaluation panel wait for the result.

## Tests

```sh
cargo test                                      # unit and integration tests
cargo test --release --test solver              # the solver tests, faster
cargo test -- --ignored --nocapture             # text dump of the screens and a full game against the CPU
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The integration tests live in `tests/`:

| File | What it checks |
|---|---|
| `rules.rs` | T1 playing onto the cell it just vacated, T2 counting the vanishing mark, T3 not counting it, k = ∞, no legal move and threefold repetition |
| `solver.rs` | Position counts, values and winning first moves, the 13-move principal variation, and all 75 conditions against the research code [exp-fifo-tic-tac-toe](https://github.com/akitenkrad/exp-fifo-tic-tac-toe) |
| `records.rs` | Every sample record: finished samples follow best play and match the solver; the T1 sample ends on the third repetition |
| `record_i18n.rs` | Header parsing and errors with line numbers, round trips, default names per language |
| `app_i18n.rs`, `i18n.rs` | Settings keys on the title screen, every message translated, the terminology of the Japanese text |
| `regression.rs` | Boundary cases, parser errors, queue and board invariants for every configuration, and keyboard transitions |
