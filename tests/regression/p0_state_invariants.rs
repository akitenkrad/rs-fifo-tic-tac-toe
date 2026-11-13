use rs_fifo_tic_tac_toe::game::{Capacity, Game, Mark, MoveError, Rule, Settings, Side};

fn assert_consistent(game: &Game) {
    let mut queued = [None; 9];
    for mark in [Mark::X, Mark::O] {
        let queue = game.queue(mark);
        if let Capacity::Finite(limit) = game.settings.capacity(mark) {
            assert!(queue.len() <= usize::from(limit));
        }
        for &cell in queue {
            assert_eq!(queued[cell], None, "cell {cell} appears in both queues");
            queued[cell] = Some(mark);
        }
    }
    assert_eq!(game.board, queued);
}

#[test]
fn every_configuration_preserves_queue_and_board_invariants() {
    for rule in [Rule::T1, Rule::T2, Rule::T3] {
        for kx in Capacity::VALUES {
            for ko in Capacity::VALUES {
                let mut game = Game::with_settings(Side::Human, Settings::new(rule, kx, ko));
                for ply in 0..100 {
                    assert_consistent(&game);
                    let legal = game.legal_moves();
                    if legal.is_empty() {
                        break;
                    }
                    let cell = legal[(ply * 5 + 3) % legal.len()];
                    game.apply(cell).unwrap();
                }
                assert_consistent(&game);
            }
        }
    }
}

#[test]
fn out_of_range_moves_leave_every_configuration_unchanged() {
    for rule in [Rule::T1, Rule::T2, Rule::T3] {
        for kx in Capacity::VALUES {
            for ko in Capacity::VALUES {
                let mut game = Game::with_settings(Side::Cpu, Settings::new(rule, kx, ko));
                let before = game.clone();
                assert_eq!(game.apply(9), Err(MoveError::OutOfRange));
                assert_eq!(game, before);
            }
        }
    }
}

#[test]
fn legal_moves_are_unique_and_in_the_published_cell_range() {
    let mut game = Game::with_settings(Side::Human, Settings::new(Rule::T1, Capacity::Finite(1), Capacity::Finite(1)));
    for ply in 0..40 {
        let legal = game.legal_moves();
        let mut sorted = legal.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(legal, sorted);
        assert!(legal.iter().all(|&cell| cell < 9));
        if legal.is_empty() {
            break;
        }
        game.apply(legal[(ply * 2 + 1) % legal.len()]).unwrap();
    }
}
