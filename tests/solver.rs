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
