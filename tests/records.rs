use std::fs;
use std::path::PathBuf;

use rs_fifo_tic_tac_toe::game::{Capacity, Evaluation, Game, Outcome, Rule, Settings, Side};
use rs_fifo_tic_tac_toe::record::{Record, parse};
use rs_fifo_tic_tac_toe::solver::solve_configuration;

fn load(name: &str) -> Record {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
    parse(&fs::read_to_string(path).unwrap()).unwrap()
}

fn assert_perfect_record(name: &str, expected: Evaluation) -> Game {
    let record = load(name);
    let solution = solve_configuration(record.settings);
    assert_eq!(solution.initial_value(), expected, "{name}");

    let mut game = Game::with_settings(record.first, record.settings);
    for (ply, &cell) in record.moves.iter().enumerate() {
        assert!(
            solution.best_moves(&game).contains(&cell),
            "{name}: move {} ({}) is not perfect",
            ply + 1,
            cell + 1
        );
        game.apply(cell).unwrap();
    }
    game
}

#[test]
fn finished_samples_are_perfect_and_match_solver_claims() {
    let main = assert_perfect_record("t3-k3-x-wins.fttrec", Evaluation::Win(13));
    assert_eq!(
        main.outcome(),
        Some(Outcome::Win {
            side: Side::Human,
            line: [0, 3, 6]
        })
    );
    assert_eq!(main.history.len(), 13);
    assert_eq!(main.history.first().map(|move_| move_.1), Some(1));
    assert_eq!(main.history.last().map(|move_| move_.1), Some(0));
    assert_eq!(main.last_vanished(), Some(2));

    let t2 = assert_perfect_record("t2-k2-x-wins.fttrec", Evaluation::Win(7));
    assert!(matches!(t2.outcome(), Some(Outcome::Win { side: Side::Human, .. })));

    let asymmetric = assert_perfect_record("t3-kx3-ko4-o-wins.fttrec", Evaluation::Loss(10));
    assert!(matches!(asymmetric.outcome(), Some(Outcome::Win { side: Side::Cpu, .. })));
}

#[test]
fn t1_k4_sample_ends_on_the_third_occurrence_of_a_position() {
    let record = load("t1-k4-repetition-draw.fttrec");
    assert_eq!(record.settings, Settings::new(Rule::T1, Capacity::Finite(4), Capacity::Finite(4)));
    let game = assert_perfect_record("t1-k4-repetition-draw.fttrec", Evaluation::Draw);
    assert_eq!(game.outcome(), Some(Outcome::Draw));

    let first = record.game_at(8).unwrap();
    let second = record.game_at(16).unwrap();
    let third = record.game_at(24).unwrap();
    for repeated in [&second, &third] {
        assert_eq!(repeated.board, first.board);
        assert_eq!(repeated.to_move, first.to_move);
        assert_eq!(
            repeated.queue(rs_fifo_tic_tac_toe::game::Mark::X),
            first.queue(rs_fifo_tic_tac_toe::game::Mark::X)
        );
        assert_eq!(
            repeated.queue(rs_fifo_tic_tac_toe::game::Mark::O),
            first.queue(rs_fifo_tic_tac_toe::game::Mark::O)
        );
    }
    assert_eq!(first.outcome(), None);
    assert_eq!(second.outcome(), None);
    assert_eq!(third.outcome(), Some(Outcome::Draw));
}

#[test]
fn unfinished_sample_loads_and_replays_without_an_outcome() {
    let record = load("unfinished.fttrec");
    assert_eq!(record.name(Side::Human, rs_fifo_tic_tac_toe::i18n::Lang::En), "Alice");
    assert_eq!(record.game_at(record.moves.len()).unwrap().outcome(), None);
}
