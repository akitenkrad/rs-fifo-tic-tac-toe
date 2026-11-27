//! 対局の評価の推移（結果画面の帯）と悪手の判定．UI に依存しない．
//!
//! [`Solution::value_for`] は «その局面で手番の側» から見た理論値を返す（`tests/solver.rs` の
//! `initial_value` が X の手番の初期局面で X の勝ちを `Win` と返すことで確かめられる）．
//! ここでは手番の側の値を，表示する側（`perspective`）の値に変換して並べる．

use crate::game::{Evaluation, Game, Mark, Outcome, Settings, Side};
use crate::solver::Solution;

/// 帯の 1 区画（1 手）．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TrailPoint {
    /// この手を指した側のマーク．
    pub mover: Mark,
    /// この手を指した後の局面の理論値（`perspective` の側から見た値）．
    /// 終局した局面は実際の結果（勝ち `Win(0)`・負け `Loss(0)`・引き分け `Draw`）．
    pub value: Evaluation,
    /// 悪手か（指した側から見て，指す前より理論値が悪くなった手）．
    pub blunder: bool,
}

/// 勝ち・引き分け・負けの順位（勝ちの手数は見ない）．
fn rank(evaluation: Evaluation) -> u8 {
    match evaluation {
        Evaluation::Win(_) => 2,
        Evaluation::Draw => 1,
        Evaluation::Loss(_) => 0,
    }
}

/// 相手の側から見た値．
pub fn flip(evaluation: Evaluation) -> Evaluation {
    match evaluation {
        Evaluation::Win(plies) => Evaluation::Loss(plies),
        Evaluation::Draw => Evaluation::Draw,
        Evaluation::Loss(plies) => Evaluation::Win(plies),
    }
}

/// 局面の値を `viewer` の側から見た値にする．終局していれば実際の結果，そうでなければソルバの理論値．
pub fn value_from(solution: &Solution, game: &Game, viewer: Mark) -> Evaluation {
    match game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            if game.mark_for(side) == viewer {
                Evaluation::Win(0)
            } else {
                Evaluation::Loss(0)
            }
        }
        Some(Outcome::Draw) => Evaluation::Draw,
        None => {
            // `value_for` は手番の側から見た値．
            let value = solution.value_for(game);
            if game.mark_for(game.to_move) == viewer { value } else { flip(value) }
        }
    }
}

/// 手を指す前と後の値（指した側から見た値）から，悪手かを決める．
/// 勝ち→引き分け/負け，引き分け→負けが悪手．勝ちの手数が延びただけは悪手にしない．
pub fn is_blunder(before: Evaluation, after: Evaluation) -> bool {
    rank(after) < rank(before)
}

/// `history`（`Game::history`）の各手を指した後の局面の理論値を，`perspective` の側から見て並べる．
///
/// 先手は `history` の最初の手の側．`history` が空なら空を返す．
pub fn evaluation_trail(solution: &Solution, settings: Settings, history: &[(Side, usize)], perspective: Mark) -> Vec<TrailPoint> {
    let Some(&(first, _)) = history.first() else {
        return Vec::new();
    };
    let mut game = Game::with_settings(first, settings);
    let mut points = Vec::with_capacity(history.len());
    for &(side, cell) in history {
        let mover = game.mark_for(side);
        let before = value_from(solution, &game, mover);
        if game.apply(cell).is_err() {
            break;
        }
        let after = value_from(solution, &game, mover);
        points.push(TrailPoint {
            mover,
            value: if mover == perspective { after } else { flip(after) },
            blunder: is_blunder(before, after),
        });
    }
    points
}

/// 悪手の数（X・O の順）．
pub fn blunder_counts(points: &[TrailPoint]) -> (usize, usize) {
    points
        .iter()
        .filter(|point| point.blunder)
        .fold((0, 0), |(x, o), point| match point.mover {
            Mark::X => (x + 1, o),
            Mark::O => (x, o + 1),
        })
}
