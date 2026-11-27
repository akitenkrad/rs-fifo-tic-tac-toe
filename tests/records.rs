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

mod evaluation_trail {
    use super::*;
    use rs_fifo_tic_tac_toe::analysis::{blunder_counts, evaluation_trail, is_blunder};
    use rs_fifo_tic_tac_toe::game::Mark;

    const RECORDS: [&str; 5] = [
        "t1-k4-repetition-draw.fttrec",
        "t2-k2-x-wins.fttrec",
        "t3-k3-x-wins.fttrec",
        "t3-kx3-ko4-o-wins.fttrec",
        "unfinished.fttrec",
    ];

    fn flip(evaluation: Evaluation) -> Evaluation {
        match evaluation {
            Evaluation::Win(plies) => Evaluation::Loss(plies),
            Evaluation::Draw => Evaluation::Draw,
            Evaluation::Loss(plies) => Evaluation::Win(plies),
        }
    }

    #[test]
    fn every_listed_record_exists() {
        let mut names = fs::read_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".fttrec"))
            .collect::<Vec<_>>();
        names.sort();
        assert_eq!(names, RECORDS);
    }

    #[test]
    fn trail_matches_value_for_move_by_move_from_both_sides() {
        for name in RECORDS {
            let record = load(name);
            let solution = solve_configuration(record.settings);
            let finished = record.game_at(record.moves.len()).unwrap();
            for perspective in [Mark::X, Mark::O] {
                let trail = evaluation_trail(&solution, record.settings, &finished.history, perspective);
                assert_eq!(trail.len(), record.moves.len(), "{name}");
                for (ply, point) in trail.iter().enumerate() {
                    let game = record.game_at(ply + 1).unwrap();
                    let (side, _) = game.history[ply];
                    assert_eq!(point.mover, game.mark_for(side), "{name} ply {}", ply + 1);
                    let expected = match game.outcome() {
                        Some(Outcome::Win { side, .. }) if game.mark_for(side) == perspective => Evaluation::Win(0),
                        Some(Outcome::Win { .. }) => Evaluation::Loss(0),
                        Some(Outcome::Draw) => Evaluation::Draw,
                        None => {
                            // `value_for` は手番の側から見た値．
                            let value = solution.value_for(&game);
                            if game.mark_for(game.to_move) == perspective {
                                value
                            } else {
                                flip(value)
                            }
                        }
                    };
                    assert_eq!(point.value, expected, "{name} ply {} from {perspective:?}", ply + 1);
                }
            }
        }
    }

    #[test]
    fn last_point_of_a_finished_record_is_the_actual_result() {
        for name in RECORDS {
            let record = load(name);
            let solution = solve_configuration(record.settings);
            let finished = record.game_at(record.moves.len()).unwrap();
            let trail = evaluation_trail(&solution, record.settings, &finished.history, Mark::X);
            let last = trail.last().unwrap().value;
            match finished.outcome() {
                Some(Outcome::Win { side, .. }) if finished.mark_for(side) == Mark::X => assert_eq!(last, Evaluation::Win(0), "{name}"),
                Some(Outcome::Win { .. }) => assert_eq!(last, Evaluation::Loss(0), "{name}"),
                Some(Outcome::Draw) => assert_eq!(last, Evaluation::Draw, "{name}"),
                None => assert_eq!(name, "unfinished.fttrec"),
            }
        }
    }

    #[test]
    fn perfect_records_have_no_blunders() {
        for name in RECORDS.into_iter().filter(|name| *name != "unfinished.fttrec") {
            let record = load(name);
            let solution = solve_configuration(record.settings);
            let finished = record.game_at(record.moves.len()).unwrap();
            assert!(finished.is_over(), "{name}");
            let trail = evaluation_trail(&solution, record.settings, &finished.history, Mark::X);
            assert_eq!(blunder_counts(&trail), (0, 0), "{name}");
        }
    }

    /// 既定の設定（T3・3 手ずつ）の局面を，初期局面から幅優先でたどって `found` を満たす «局面と手» を探す．
    fn search(found: impl Fn(&[Option<Evaluation>; 9]) -> Option<usize>) -> (Game, usize) {
        let settings = Settings::default();
        let solution = solve_configuration(settings);
        let mut frontier = vec![Game::with_settings(Side::Human, settings)];
        for _ in 0..6 {
            let mut next = Vec::new();
            for game in frontier {
                let evaluations = solution.evaluations(&game);
                if let Some(cell) = found(&evaluations) {
                    return (game, cell);
                }
                for cell in game.legal_moves() {
                    let mut child = game.clone();
                    child.apply(cell).unwrap();
                    if !child.is_over() {
                        next.push(child);
                    }
                }
            }
            frontier = next;
        }
        panic!("no position found");
    }

    fn trail_after(game: &Game, cell: usize) -> rs_fifo_tic_tac_toe::analysis::TrailPoint {
        let mut played = game.clone();
        played.apply(cell).unwrap();
        let solution = solve_configuration(game.settings);
        *evaluation_trail(&solution, game.settings, &played.history, Mark::X).last().unwrap()
    }

    #[test]
    fn a_move_from_a_win_to_a_draw_is_a_blunder() {
        let (game, cell) = search(|evaluations| {
            let wins = evaluations.iter().flatten().any(|evaluation| matches!(evaluation, Evaluation::Win(_)));
            let draw = evaluations.iter().position(|evaluation| *evaluation == Some(Evaluation::Draw));
            if wins { draw } else { None }
        });
        let point = trail_after(&game, cell);
        assert!(point.blunder, "win → draw at {} after {:?}", cell + 1, game.history);
        assert!(is_blunder(Evaluation::Win(5), Evaluation::Draw));
        assert!(is_blunder(Evaluation::Win(5), Evaluation::Loss(4)));
        assert!(is_blunder(Evaluation::Draw, Evaluation::Loss(4)));
    }

    #[test]
    fn a_win_that_only_takes_longer_is_not_a_blunder() {
        let (game, cell) = search(|evaluations| {
            let best = evaluations
                .iter()
                .flatten()
                .filter_map(|evaluation| match evaluation {
                    Evaluation::Win(plies) => Some(*plies),
                    _ => None,
                })
                .min()?;
            evaluations
                .iter()
                .position(|evaluation| matches!(evaluation, Some(Evaluation::Win(plies)) if *plies > best))
        });
        let point = trail_after(&game, cell);
        // 指した側から見れば勝ちのまま（X から見た値なので，O が指したなら負けになる）．
        let from_mover = if point.mover == Mark::X { point.value } else { flip(point.value) };
        assert!(matches!(from_mover, Evaluation::Win(_)), "{point:?}");
        assert!(!point.blunder, "a slower win at {} after {:?} was a blunder", cell + 1, game.history);
        assert!(!is_blunder(Evaluation::Win(5), Evaluation::Win(9)));
        assert!(!is_blunder(Evaluation::Draw, Evaluation::Draw));
        assert!(!is_blunder(Evaluation::Loss(4), Evaluation::Loss(2)));
    }
}
