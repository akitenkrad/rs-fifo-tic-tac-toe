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
| `build.rs` | Embeds the short git commit hash of the build (`unknown` when git is not available) |
| `src/main.rs` | Command-line parsing, terminal set-up and restoration through term-graphics (`terminal::init_terminal`, which also deletes kitty images on exit), the event loop, `replay --print` and the `graphics` subcommand |
| `src/lib.rs` | Exposes the modules below as a library for the integration tests |
| `src/game.rs` | Rules: timing rules T1–T3, capacities, mark queues, line and repetition detection. Independent of the UI |
| `src/solver.rs` | Packing positions into `u64`, building the reachable position graph and retrograde analysis |
| `src/analysis.rs` | The evaluation strip of the result screen: the value after every move from a chosen side (`evaluation_trail`), converted from the side-to-move value of `Solution::value_for`, and blunder detection. Independent of the UI |
| `src/ai.rs` | Difficulty levels, CPU move selection and a small xorshift RNG |
| `src/record.rs` | Reading and writing `.fttrec` records |
| `src/i18n.rs` | English and Japanese text for everything the user sees, including the reasons of the image protocol decision (`GraphicsReasonText`) |
| `src/graphics.rs` | Re-exports `term_graphics::graphics` (choosing the terminal image protocol: `--graphics`, tmux / screen, terminal query, cell size in pixels, and the test image) as `crate::graphics` |
| `src/build_info.rs` | The version string shown on the title and About screens (formatted by `term_graphics::version::short_version_for`) |
| `src/app.rs` | Screens, input, normal and replay modes, background solving (also requested when a game or a replay ends, for the evaluation strip), animations and the session tally |
| `src/ui/mod.rs` | Drawing with text (every screen, and the board when images are not used) and the layout of the result frame (headline, miniature and card, strip, legend, keys) with its text fallback; images are placed with `term_graphics::image_cache::place_image`, and particles skip the cells an image covers (`ImageRegions`) |
| `src/ui/board_image.rs` | Drawing the board as one image with tiny-skia (cells, X/O, frames, the next-to-vanish ring, animations, the winning line, evaluation rings, cell numbers), a per-cell tile cache, and the cache of images and image protocols keyed by the board state and the cell size in pixels; the protocol cache is `term_graphics::image_cache::ImageCache` |
| `src/ui/result_image.rs` | Drawing the result screen's images with tiny-skia: the miniature of the final board (the board drawing of `board_image.rs` at a smaller size, without cell numbers) and the evaluation strip with blunder triangles, how a long strip is cut, and the cache of images and image protocols; the protocol cache is `term_graphics::image_cache::ImageCache` |
| `src/ui/title_image.rs` | Drawing the title logo (`FIFO` / `TIC TAC TOE`) as one image with the stroke font and a glow, sized to the cells of the text logo, and the cache of the image and its image protocol keyed by the cell size in pixels and the number of cells; the protocol cache is `term_graphics::image_cache::ImageCache` |

The image parts shared with the other rs-games terminal games come from [term-graphics](https://github.com/akitenkrad/rs-term-graphics), pinned to a git revision in `Cargo.toml`: image protocol detection (`graphics`), terminal set-up and teardown with the panic hook (`terminal`), the stroke font of the logo and the cell numbers (`strokes`), the image protocol cache and image placement (`image_cache`) and the version format (`version`). Their tests live in that crate.

The solver runs on a background thread, once per combination of rule and capacities, and its results are cached for the session. The CPU, the hint and the evaluation panel wait for the result.

## Tests

```sh
cargo test                                      # unit and integration tests
cargo test --release --test solver              # the solver tests, faster
cargo test -- --ignored --nocapture             # text dump of the screens and a full game against the CPU
cargo test --release -- --ignored --nocapture board_image  # time to build one board image
FIFO_RESULT_PNG_DIR=/tmp/fifo cargo test --lib -- --ignored dump_result_images  # write the result screen images as PNG
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The integration tests live in `tests/`:

| File | What it checks |
|---|---|
| `rules.rs` | T1 playing onto the cell it just vacated, T2 counting the vanishing mark, T3 not counting it, k = ∞, no legal move and threefold repetition |
| `solver.rs` | Position counts, values and winning first moves, the 13-move principal variation, and all 75 conditions against the research code [exp-fifo-tic-tac-toe](https://github.com/akitenkrad/exp-fifo-tic-tac-toe) |
| `records.rs` | Every sample record: finished samples follow best play and match the solver; the T1 sample ends on the third repetition; the evaluation strip of every record matches `Solution::value_for` move by move, ends with the actual result and has no blunders in the best-play records; win → draw is a blunder and a slower win is not |
| `record_i18n.rs` | Header parsing and errors with line numbers, round trips, default names per language |
| `app_i18n.rs`, `i18n.rs` | Settings keys on the title screen, every message translated, the terminology of the Japanese text |
| `regression.rs` | Boundary cases, parser errors, queue and board invariants for every configuration, keyboard transitions, and the embedded version string (the image protocol decision is tested in term-graphics) |

`tests/regression/ui_baseline/` holds text dumps of the title, game, game-over and replay screens in both languages; a unit test in `src/ui/mod.rs` checks that the screens still match them.

The board image is built from one tile image per cell; tiles are cached, so a frame of an animation redraws only the cells that changed and copies the rest. `board_image_render_time` (ignored by default) prints the time to build one board image of 35 × 15 cells at 9 × 20 pixels per cell, with and without the tile cache, and fails in a release build if the cached case takes more than 2 ms.
