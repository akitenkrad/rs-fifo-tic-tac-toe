use rs_fifo_tic_tac_toe::game::{Capacity, Game, Mark, MoveError, Outcome, Rule, Settings, Side};

fn settings(rule: Rule, kx: Capacity, ko: Capacity) -> Settings {
    Settings { rule, kx, ko }
}

fn play(game: &mut Game, cells: &[usize]) {
    for &cell in cells {
        game.apply(cell).unwrap();
    }
}

#[test]
fn t1_removes_before_placing_and_allows_the_vacated_cell() {
    let mut game = Game::with_settings(Side::Human, settings(Rule::T1, Capacity::Finite(1), Capacity::Finite(1)));
    play(&mut game, &[0, 4]);

    assert!(game.legal_moves().contains(&0));
    game.apply(0).unwrap();

    assert_eq!(game.board[0], Some(Mark::X));
    assert_eq!(game.queue(Mark::X), &[0]);
    assert_eq!(game.last_vanished(), Some(0));
}

#[test]
fn t2_counts_a_line_before_the_oldest_mark_vanishes() {
    let mut game = Game::with_settings(Side::Human, settings(Rule::T2, Capacity::Finite(3), Capacity::Finite(4)));
    play(&mut game, &[0, 4, 1, 6, 3, 7, 2]);

    assert_eq!(game.queue(Mark::X), &[1, 3, 2]);
    assert_eq!(game.board[0], None);
    assert_eq!(game.last_vanished(), Some(0));
    assert_eq!(
        game.outcome(),
        Some(Outcome::Win {
            side: Side::Human,
            line: [0, 1, 2],
        })
    );
}

#[test]
fn t3_does_not_count_a_line_destroyed_by_fifo_removal() {
    let mut game = Game::with_settings(Side::Human, settings(Rule::T3, Capacity::Finite(3), Capacity::Finite(4)));
    play(&mut game, &[0, 4, 1, 6, 3, 7, 2]);

    assert_eq!(game.queue(Mark::X), &[1, 3, 2]);
    assert_eq!(game.board[0], None);
    assert_eq!(game.outcome(), None);
}

#[test]
fn infinite_capacity_never_removes_a_mark() {
    let mut game = Game::with_settings(Side::Human, settings(Rule::T3, Capacity::Infinite, Capacity::Infinite));
    play(&mut game, &[0, 3, 1, 4, 2]);

    assert_eq!(game.queue(Mark::X), &[0, 1, 2]);
    assert_eq!(game.last_vanished(), None);
    assert!(matches!(game.outcome(), Some(Outcome::Win { side: Side::Human, .. })));
}

#[test]
fn player_with_no_legal_cell_draws() {
    let mut game = Game::with_settings(Side::Human, settings(Rule::T3, Capacity::Infinite, Capacity::Infinite));
    play(&mut game, &[0, 1, 2, 4, 3, 5, 7, 6, 8]);

    assert_eq!(game.outcome(), Some(Outcome::Draw));
    assert!(game.legal_moves().is_empty());
}

#[test]
fn third_occurrence_of_position_is_a_draw() {
    let mut game = Game::with_settings(Side::Human, settings(Rule::T1, Capacity::Finite(1), Capacity::Finite(1)));
    play(&mut game, &[0, 1, 2, 3, 0, 1, 2, 3, 0]);
    assert_eq!(game.outcome(), None);

    game.apply(1).unwrap();
    assert_eq!(game.outcome(), Some(Outcome::Draw));
    assert_eq!(game.apply(4), Err(MoveError::GameOver));
}
