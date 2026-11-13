use std::sync::Arc;

use rs_fifo_tic_tac_toe::game::{Capacity, Evaluation, Game, Mark, Outcome, Rule, Settings, Side};
use rs_fifo_tic_tac_toe::solver::{Solution, solve_configuration};

fn settings(rule: Rule, kx: Capacity, ko: Capacity) -> Settings {
    Settings { rule, kx, ko }
}

fn solved(rule: Rule, kx: Capacity, ko: Capacity) -> Arc<Solution> {
    solve_configuration(settings(rule, kx, ko))
}

#[test]
fn published_t3_k1_reachable_position_count_matches() {
    assert_eq!(solved(Rule::T3, Capacity::Finite(1), Capacity::Finite(1)).reachable_positions(), 154);
}

#[test]
fn published_t3_k4_reachable_position_count_matches() {
    assert_eq!(solved(Rule::T3, Capacity::Finite(4), Capacity::Finite(4)).reachable_positions(), 549_946);
}

#[test]
fn published_equal_capacity_initial_values_match() {
    use Capacity::{Finite as K, Infinite as Inf};
    use Evaluation::{Draw, Win};

    let cases = [
        (K(1), [Draw, Draw, Draw]),
        (K(2), [Draw, Win(7), Draw]),
        (K(3), [Draw, Win(9), Win(13)]),
        (K(4), [Draw, Win(11), Win(11)]),
        (Inf, [Draw, Draw, Draw]),
    ];
    for (capacity, expected) in cases {
        for (index, rule) in [Rule::T1, Rule::T2, Rule::T3].into_iter().enumerate() {
            assert_eq!(
                solved(rule, capacity, capacity).initial_value(),
                expected[index],
                "rule={rule:?}, capacity={capacity:?}"
            );
        }
    }
}

#[test]
fn published_asymmetric_t3_values_match() {
    use Capacity::{Finite as K, Infinite as Inf};
    use Evaluation::{Draw, Loss, Win};

    assert_eq!(solved(Rule::T3, K(3), K(4)).initial_value(), Loss(10));
    assert_eq!(solved(Rule::T3, K(4), K(3)).initial_value(), Win(9));
    assert_eq!(solved(Rule::T3, Inf, K(4)).initial_value(), Draw);
    assert_eq!(solved(Rule::T3, K(4), Inf).initial_value(), Draw);
}

#[test]
fn published_winning_openings_match() {
    let k3 = solved(Rule::T3, Capacity::Finite(3), Capacity::Finite(3));
    let k4 = solved(Rule::T3, Capacity::Finite(4), Capacity::Finite(4));

    assert_eq!(k3.best_moves_for_initial(), vec![1, 3, 5, 7]);
    assert_eq!(k4.best_moves_for_initial(), vec![4]);
}

#[test]
fn t3_k3_principal_variation_is_the_published_thirteen_ply_win() {
    let settings = settings(Rule::T3, Capacity::Finite(3), Capacity::Finite(3));
    let solution = solve_configuration(settings);
    let pv = solution.principal_variation();

    assert_eq!(pv.len(), 13);
    assert_eq!(pv[0], 1);
    assert_eq!(pv[12], 0);

    let mut game = Game::with_settings(Side::Human, settings);
    for cell in pv {
        game.apply(cell).unwrap();
    }
    assert_eq!(game.last_vanished(), Some(2));
    assert_eq!(game.queue(Mark::X), &[6, 3, 0]);
    assert_eq!(
        game.outcome(),
        Some(Outcome::Win {
            side: Side::Human,
            line: [0, 3, 6],
        })
    );
}

/// Initial-position value of all 75 conditions (3 rules × k_X × k_O), cross-checked against
/// the research code at github.com/akitenkrad/exp-fifo-tic-tac-toe (commit 78dfbef).
/// Rows are k_X and columns k_O, both in the order 1, 2, 3, 4, ∞.
/// Positive = X wins in n plies, negative = O wins in n plies, 0 = draw.
const ALL_CONDITIONS: [(Rule, [[i32; 5]; 5]); 3] = [
    (
        Rule::T1,
        [
            [0, 0, 0, -8, -8],
            [0, 0, 0, -8, -8],
            [0, 0, 0, -14, -10],
            [7, 7, 9, 0, 0],
            [7, 7, 9, 0, 0],
        ],
    ),
    (
        Rule::T2,
        [
            [0, 0, -8, -8, -8],
            [5, 7, -10, -10, -10],
            [5, 7, 9, -10, -10],
            [5, 7, 9, 11, 0],
            [5, 7, 9, 0, 0],
        ],
    ),
    (
        Rule::T3,
        [
            [0, 0, -10, -8, -8],
            [0, 0, -8, -8, -8],
            [5, 7, 13, -10, -10],
            [5, 7, 9, 11, 0],
            [5, 7, 9, 0, 0],
        ],
    ),
];

#[test]
fn every_condition_matches_the_research_code() {
    for (rule, table) in ALL_CONDITIONS {
        for (row, kx) in Capacity::VALUES.into_iter().enumerate() {
            for (column, ko) in Capacity::VALUES.into_iter().enumerate() {
                let expected = match table[row][column] {
                    0 => Evaluation::Draw,
                    n if n > 0 => Evaluation::Win(n as u32),
                    n => Evaluation::Loss(n.unsigned_abs()),
                };
                let actual = solved(rule, kx, ko).initial_value();
                assert_eq!(actual, expected, "{rule:?} k_X={kx:?} k_O={ko:?}");
            }
        }
    }
}
