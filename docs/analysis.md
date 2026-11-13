**English** | [日本語](analysis.ja.md)

# Analysis

## Why ordinary minimax does not work

In ordinary tic-tac-toe every move adds a mark, so a game lasts at most nine moves and the game tree is finite. Minimax over that tree solves it.

When old marks vanish, a game can return to a position it has already visited and loop forever, so the game tree is infinite. rs-fifo-tic-tac-toe instead treats the game as a **finite graph of positions** and solves that graph by **retrograde analysis**.

## Positions

The board alone does not determine what happens next: which mark vanishes depends on the order in which the marks were placed. A position is therefore

- the board,
- each player's marks on the board, from oldest to newest, and
- the player to move.

Each position is packed into a single `u64`. All positions reachable from the empty board are enumerated breadth-first, and each is connected to the positions one move away. A move that completes a line ends the game, so the search does not expand past it.

## Retrograde analysis

Values are fixed backwards from the end of the game:

1. A position in which the previous move completed a line is lost for the player to move, in 0 moves.
2. A position with a move to a lost position is won, with the smallest number of moves.
3. A position whose every move leads to a won position is lost, with the largest number of moves.
4. Positions that never get a value are draws. This covers loops in which both players can keep avoiding a loss, and positions with no legal move.

Each position thus gets a **game-theoretic value** for the player to move: **Win n**, **Loss n** or **Draw**, where n counts the remaining moves under the fastest win and the longest resistance. This is what the evaluation panel shows, and the CPU on Perfect plays by it.

The size of the graph depends on the rule and the capacities: under T3 there are 154 reachable positions with k<sub>X</sub> = k<sub>O</sub> = 1 and 549,946 with k<sub>X</sub> = k<sub>O</sub> = 4. A release build solves any combination in well under a second. Repetition is not part of the position, so the solver treats a loop as a draw, and in play the threefold-repetition rule ends such a game as a draw.

## Results

The tables give the value of the empty board for the first player X, with best play from both sides. Rows are k<sub>X</sub>, columns are k<sub>O</sub>. **X n** means X wins in n moves, **O n** means O wins in n moves, and `–` means a draw.

**T1** (remove oldest → place → check line)

| k<sub>X</sub> \ k<sub>O</sub> | 1 | 2 | 3 | 4 | ∞ |
|---|---|---|---|---|---|
| 1 | – | – | – | O 8 | O 8 |
| 2 | – | – | – | O 8 | O 8 |
| 3 | – | – | – | O 14 | O 10 |
| 4 | X 7 | X 7 | X 9 | – | – |
| ∞ | X 7 | X 7 | X 9 | – | – |

**T2** (place → check line → remove oldest)

| k<sub>X</sub> \ k<sub>O</sub> | 1 | 2 | 3 | 4 | ∞ |
|---|---|---|---|---|---|
| 1 | – | – | O 8 | O 8 | O 8 |
| 2 | X 5 | X 7 | O 10 | O 10 | O 10 |
| 3 | X 5 | X 7 | X 9 | O 10 | O 10 |
| 4 | X 5 | X 7 | X 9 | X 11 | – |
| ∞ | X 5 | X 7 | X 9 | – | – |

**T3** (place → remove oldest → check line)

| k<sub>X</sub> \ k<sub>O</sub> | 1 | 2 | 3 | 4 | ∞ |
|---|---|---|---|---|---|
| 1 | – | – | O 10 | O 8 | O 8 |
| 2 | – | – | O 8 | O 8 | O 8 |
| 3 | X 5 | X 7 | **X 13** | O 10 | O 10 |
| 4 | X 5 | X 7 | X 9 | X 11 | – |
| ∞ | X 5 | X 7 | X 9 | – | – |

Some things worth noticing:

- **T3 with k<sub>X</sub> = k<sub>O</sub> = 3** (the default) is a win for the first player in 13 moves. The only winning first moves are the edge centres 2, 4, 6 and 8 — the opposite of the usual tic-tac-toe advice to open in the centre or a corner. With k<sub>X</sub> = k<sub>O</sub> = 4 the only winning first move is the centre 5, and the game takes 11 moves.
- **One more mark can flip the result.** Under every rule, (k<sub>X</sub>, k<sub>O</sub>) = (4, 3) is a win for X and (3, 4) is a win for O.
- **Never losing marks is not always better.** Under T3, (4, 4) is a win for X but (∞, 4) is a draw.
- **Under T1 equal capacities always draw.** Removing the oldest mark before placing lets a player play straight back onto the cell it just left — effectively a pass that changes only the order of the marks. The sample record `t1-k4-repetition-draw.fttrec` shows best play looping until the third repetition.
- **Under T2 the vanishing mark still counts**, so even k = 2 is enough to make a line, and every equal capacity from 2 to 4 is a win for X.

These values are the same as those of the research code at [akitenkrad/exp-fifo-tic-tac-toe](https://github.com/akitenkrad/exp-fifo-tic-tac-toe) (commit `78dfbef`): all 75 conditions, including the number of moves, are fixed in the test `every_condition_matches_the_research_code` in `tests/solver.rs`.

## The principal variation

With T3 and k<sub>X</sub> = k<sub>O</sub> = 3, best play from both sides (X wins as fast as possible, O holds out as long as possible) goes

```text
2 7 5 8 9 1 3 6 7 5 4 2 1
```

On move 7, X plays 3 and X's oldest mark, on 2, vanishes for the first time. On move 13, X plays 1, the oldest mark 3 vanishes, and the remaining marks 7, 4 and 1 complete the left column. Replay it with

```sh
rs-fifo-tic-tac-toe replay examples/records/t3-k3-x-wins.fttrec
```
