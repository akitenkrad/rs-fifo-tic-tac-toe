<p align="center"><img src="docs/assets/hero.svg" width="100%"></p>

**English** | [日本語](README.ja.md)

# rs-fifo-tic-tac-toe

Tic-tac-toe where old marks vanish, in your terminal. Each player may keep only k marks on the board; placing one more removes that player's oldest mark, first in, first out. Choose when the oldest mark vanishes (three timing rules) and how many marks each side keeps (1–4 or ∞), then play against a CPU that has solved the whole position graph by retrograde analysis. Replay recorded games from `.fttrec` files — handy for recording videos. The interface is in English or Japanese. Built with [ratatui](https://ratatui.rs).

## Install

```sh
cargo install --git https://github.com/akitenkrad/rs-fifo-tic-tac-toe
```

Or from a clone:

```sh
cargo run --release
```

A terminal of at least 80 × 24 cells is required; true colour (24-bit) is recommended.

## Quick start

```sh
rs-fifo-tic-tac-toe                                            # T3, both sides keep 3 marks
rs-fifo-tic-tac-toe --rule t2 --kx 2 --ko 2                    # another variant
rs-fifo-tic-tac-toe replay examples/records/t3-k3-x-wins.fttrec  # replay a game record
rs-fifo-tic-tac-toe graphics                                   # check terminal image support
```

Press `a` on the title screen for the About screen (rules, timing rules, controls and version). `--graphics auto|kitty|sixel|iterm2|off` selects the terminal image protocol (default `auto`); see [gameplay](docs/gameplay.md#terminal-images).

## Documentation

- [Playing rs-fifo-tic-tac-toe](docs/gameplay.md) — rules, timing rules, capacities, settings and controls
- [Analysis](docs/analysis.md) — results of solving every variant, and how the CPU plays
- [Game records and replay](docs/replay.md) — the `.fttrec` format, replay options and recording videos
- [Development](docs/development.md) — source layout and tests

Part of [rs-games](https://github.com/akitenkrad/rs-games), a collection of terminal games written in Rust.

## License

[MIT](LICENSE)
