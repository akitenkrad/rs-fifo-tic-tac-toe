**English** | [日本語](gameplay.ja.md)

# Playing rs-fifo-tic-tac-toe

## Rules

FIFO tic-tac-toe is played on a 3 × 3 board. The first player plays **X**, the second plays **O**, and three of your marks in a row — horizontally, vertically or diagonally — wins, as in ordinary tic-tac-toe.

The difference is that old marks vanish. Each player i may keep at most **k<sub>i</sub>** marks on the board. When a player places a mark that would take them over k<sub>i</sub>, their own **oldest** mark is removed — first in, first out. With k<sub>i</sub> = ∞ a player's marks never vanish; with k<sub>X</sub> = k<sub>O</sub> = ∞ the game is ordinary tic-tac-toe.

The cells are numbered 1–9 in reading order, starting at the top left:

```text
1 2 3
4 5 6
7 8 9
```

## Timing rules

When exactly the oldest mark vanishes changes the game. There are three timing rules:

| Rule | Order | Difference from ordinary tic-tac-toe |
|---|---|---|
| T1 | Remove oldest → place → check line | You may play on the cell your oldest mark has just left |
| T2 | Place → check line → remove oldest | The mark about to vanish still counts towards a line |
| **T3** (default) | Place → remove oldest → check line | Only the marks left on the board count |

Under T1 and T3 a player with k<sub>i</sub> ≤ 2 can never complete a line; under T2 the limit is k<sub>i</sub> ≤ 1, because k<sub>i</sub> + 1 marks are on the board when the line is checked.

## How a game ends

- **Win** — the player who completes a line wins.
- **No legal move** — if the player to move has no empty cell to play, the game is a draw.
- **Repetition** — marks keep vanishing, so a game can return to an earlier position and loop forever. When the same position (the board, each player's marks from oldest to newest, and the player to move) occurs for the **third** time, the game is a draw.

## Starting a game

Run `rs-fifo-tic-tac-toe` (or `cargo run --release`) to open the title screen.

| Key | Setting | Values |
|---|---|---|
| `r` | Timing rule | T1 / T2 / T3 (the selected rule's order is shown below the settings) |
| `x` | Marks X keeps (k<sub>X</sub>) | 1 / 2 / 3 / 4 / ∞ |
| `o` | Marks O keeps (k<sub>O</sub>) | 1 / 2 / 3 / 4 / ∞ |
| `d` | Difficulty | Easy / Normal / Perfect |
| `f` | First player (plays X) | You / CPU |
| `l` | Language | English / 日本語 |
| `Enter` / `Space` | Start | |
| `a` | About screen | Rules, timing rules, controls, version and repository URL. `Esc`, `a` or `q` returns to the title |
| `q` | Quit | |

The defaults are T3 with k<sub>X</sub> = k<sub>O</sub> = 3. The rule and the capacities can also be given on the command line:

```sh
rs-fifo-tic-tac-toe --rule t2 --kx 4 --ko inf
```

| Option | Values |
|---|---|
| `--rule <RULE>` | `t1`, `t2`, `t3` |
| `--kx <KX>`, `--ko <KO>` | `1`, `2`, `3`, `4`, `inf` |
| `--record-dir <DIR>` | Where `s` saves records (see [replay](replay.md)) |
| `--lang <LANG>` | `en` (default) or `ja` |
| `--graphics <MODE>` | `auto` (default), `kitty`, `sixel`, `iterm2` or `off`. Also valid with `replay` (see [terminal images](#terminal-images)) |

For every new combination of rule and capacities the game solves all reachable positions in the background (see [analysis](analysis.md)); this takes well under a second in a release build. You can play while it runs; the evaluation panel shows "solving…" and the CPU waits for the result. Solved combinations are kept for the rest of the session.

The CPU picks one of the best moves with a probability that depends on the difficulty — 20 % on Easy, 65 % on Normal — and otherwise plays a random legal cell. On Perfect it always plays a best move: it wins as fast as possible when it can win, keeps a draw when it cannot, and holds out as long as possible when it is lost.

The bottom-right corner of the title screen shows the version, e.g. `v0.1.0 (abc1234)` (the version and the short git commit hash of the build; only the version when the hash is not available).

## Terminal images

`--graphics` selects the terminal image protocol:

| Value | Meaning |
|---|---|
| `auto` (default) | Ask the terminal at start-up and use kitty, iTerm2 or Sixel, in that order, if supported. Inside tmux or GNU screen, or when standard input or output is not a terminal, or when the terminal does not answer within two seconds, images are not used |
| `kitty`, `sixel`, `iterm2` | Use that protocol whatever the terminal reports, also inside tmux or GNU screen (the terminal is still asked for the size of one cell in pixels; images are not used when standard input or output is not a terminal, or when that size is unknown) |
| `off` | Never use images |

When images are used, the board is drawn as one image: rounded cells, X as two thick diagonal strokes and O as a thick ring, both anti-aliased. The selected cell has a blue frame, hinted cells a green frame and the cells of a winning line a red frame, and a thick red line is drawn through the three centres of the winning line. A mark that will vanish on its owner's next move is drawn dimmed inside a red dashed ring, so it is shown by shape as well as by colour. A new mark draws itself (X stroke by stroke, O clockwise from twelve o'clock) and a vanishing mark shrinks as it fades out. Empty cells show their number small and dim in the top-left corner.

The title logo is also drawn as one image, in the same 37 × 5 cells as the text logo (two rows for `FIFO`, three for `TIC TAC TOE`), with rounded strokes and a faint glow. In `TIC TAC TOE` the O has the colour of O on the board and the other letters alternate between the colour of X (T, C) and the accent colour (I, A, E). `FIFO` is in the accent colour, brightest on the first F and fading in four steps towards the last O, as the oldest mark is the first to go. When images are not used, or the logo does not fit, the text logo is drawn as before.

With the evaluation panel on (`e`), every empty cell you can play gets a coloured ring: green for a win, purple for a draw and red for a loss, with the number of moves `n` inside (a draw has no number). A legend under the board reads `Win n / Draw / Loss n  n = moves incl. this one`; see [the evaluation panel](#the-evaluation-panel) for what the values mean. The result screen uses two more images, a miniature of the final board and the evaluation strip (see [the result screen](#the-result-screen)). The rest of the screen (status, move log, help, the title screen apart from the logo, and the text of the result screen) is still drawn with text. Without images the board is drawn with text as before and there is no legend.

`rs-fifo-tic-tac-toe graphics` prints the detected protocol, the size of one cell in pixels and, if images are not used, the reason, and shows a test image when images can be used. With kitty, images are deleted when the game exits (normally, on `Ctrl-C` or on a crash).

## Controls during a game

| Key | Action |
|---|---|
| `←` `↑` `↓` `→` | Move the cursor |
| `1`-`9` | Play on that cell |
| `Enter` / `Space` | Play on the selected cell |
| `h` | Hint: highlight the best move |
| `e` | Toggle the evaluation panel |
| `s` | Save the current game as a record file (see [replay](replay.md)) |
| `n` | New game |
| `t` / `Esc` | Back to the title screen |
| `q` / `Ctrl-C` | Quit |

## Following the marks

- The status panel shows the rule and both capacities, and each player's marks from oldest to newest, e.g. `X: 2 → 4 → 9`.
- While a game is in progress, a mark that will vanish on its owner's next move is drawn dimmed with a small `−` marker. A vanishing mark fades out.
- The move log shows the vanished cell after each move, e.g. `7. Alice X 3 (−2)`: Alice played 3 and her mark on 2 vanished.
- When someone wins, the three cells of the line are highlighted in red. The side panel keeps a win / loss / draw tally for the session.

## The evaluation panel

Press `e` to label every cell you can play with the result of playing there, assuming perfect play afterwards, from the point of view of the player to move:

- **Win n** — you win, and the game ends after `n` moves counting this one (`Win 1` is an immediate win).
- **Draw** — neither side can force a win.
- **Loss n** — the opponent can force a win, ending the game after `n` moves.

## The result screen

When a game ends, the whole right-hand column becomes the result frame (the status, session score and move log panels are hidden until the next game). From top to bottom it shows:

1. **Headline** — who won, or a draw, in the winner's colour. The frame border blinks.
2. **Miniature and card** — on the left a miniature of the final board (11 × 5 cells) with the red winning line, without cell numbers or evaluations; on the right a card with the number of moves, the session score (`W` wins, `L` losses, `D` draws) and the rule with both capacities, e.g. `T3  X3 O3`.
3. **Evaluation strip** — one block per move, left to right, coloured by the theoretical value of the position after that move (perfect play from then on): the colour of X where X can force a win, purple for a draw, the colour of O where O can force a win. In normal play this is your view: your colour means you were winning, the CPU's colour that the CPU was. The last block is the actual result. A small triangle above a block marks a **blunder**: a move that made the value worse for the player who made it (from a win to a draw or a loss, or from a draw to a loss). A winning move that only makes the win take longer is not a blunder. The triangle has the colour of the player who blundered. When there are too many moves for 2 pixels per block, only the last ones are drawn and `…` is shown on the left.
4. **Legend and blunder count** — `■X win ■Draw ■O win ▲Blunder`, and the number of blunders by X and by O.
5. **Keys** — `Enter` new game, `t` title.

The strip needs the solved positions of the rule and capacities. If they are not ready yet (for example when the CPU never had to move), `solving…` is shown in its place until they are; if solving failed, the strip, the legend and the count are left out.

Without images the miniature is not shown and the strip is one coloured `■` per move (`▲` for a blunder) on a single line; when the moves do not fit, the oldest are left out and the line starts with `…`.

## Language

The interface is in English by default. Switch to Japanese with `l` on the title screen, or start the game with `--lang ja` (this also works for `replay`).

## Terminal requirements

- At least **80 × 24** cells. A smaller terminal shows a message asking you to enlarge it.
- A true-colour (24-bit) terminal is recommended: WezTerm, iTerm2, kitty, Alacritty, …
- Marks are drawn with background-coloured cells, so no special font is required.
- If box-drawing characters look misaligned in a CJK locale, set your terminal's *East Asian Ambiguous width* to 1 (narrow).
