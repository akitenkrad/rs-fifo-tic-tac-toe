use rs_fifo_tic_tac_toe::game::Side;
use rs_fifo_tic_tac_toe::i18n::Lang;
use rs_fifo_tic_tac_toe::record::RecordError;
use rs_fifo_tic_tac_toe::record::{parse, to_text};

#[test]
fn omitted_names_are_resolved_in_the_display_language() {
    let record = parse("first = human\n1\n").unwrap();
    assert_eq!(record.name(Side::Human, Lang::En), "You");
    assert_eq!(record.name(Side::Human, Lang::Ja), "あなた");
    assert_eq!(record.name(Side::Cpu, Lang::En), "CPU");
    assert_eq!(record.name(Side::Cpu, Lang::Ja), "CPU");
}

#[test]
fn serialization_omits_default_names_in_either_language() {
    for human in ["You", "あなた"] {
        let record = parse(&format!("human = {human}\ncpu = CPU\n1\n")).unwrap();
        let text = to_text(&record);
        assert!(!text.contains("human ="), "{text}");
        assert!(!text.contains("cpu ="), "{text}");
        assert_eq!(parse(&text).unwrap().moves, vec![0]);
    }
}

#[test]
fn serialization_preserves_custom_names() {
    let record = parse("human = Alice\ncpu = Bob\n1\n").unwrap();
    let text = to_text(&record);
    assert!(text.contains("human = Alice\n"), "{text}");
    assert!(text.contains("cpu = Bob\n"), "{text}");
}

#[test]
fn fifo_headers_and_numeric_moves_round_trip() {
    let source = "rule = t2\nkx = 2\nko = inf\nfirst = cpu\nhuman = Alice\ncpu = Bob\n\n1\n5\n9\n";
    let record = parse(source).expect("FIFO headers should be accepted");

    let text = to_text(&record);
    assert!(text.starts_with("# rs-fifo-tic-tac-toe record v1\n"), "{text}");
    assert!(text.contains("rule = t2\n"), "{text}");
    assert!(text.contains("kx = 2\n"), "{text}");
    assert!(text.contains("ko = inf\n"), "{text}");
    assert!(text.ends_with("1\n5\n9\n"), "{text}");
    assert_eq!(parse(&text).unwrap(), record);
}

#[test]
fn invalid_fifo_headers_and_non_numeric_moves_report_source_lines() {
    for (source, expected) in [
        ("# comment\nrule = t4\n", RecordError::InvalidRule { line: 2, value: "t4".into() }),
        (
            "kx = 0\n",
            RecordError::InvalidCapacity {
                line: 1,
                key: "kx".into(),
                value: "0".into(),
            },
        ),
        (
            "ko = 5\n",
            RecordError::InvalidCapacity {
                line: 1,
                key: "ko".into(),
                value: "5".into(),
            },
        ),
        ("a1\n", RecordError::InvalidMove { line: 1, value: "a1".into() }),
    ] {
        let error = parse(source).unwrap_err();
        assert_eq!(error, expected);
        assert!(error.to_string().starts_with(&format!("line {}: ", error.line())));
    }
}

#[test]
fn t1_record_can_play_into_the_cell_vacated_on_that_move() {
    let record = parse("rule = t1\nkx = 1\nko = 1\n1\n2\n1\n").unwrap();
    assert_eq!(record.moves, vec![0, 1, 0]);
    let game = record.game_at(3).unwrap();
    assert_eq!(game.last_vanished(), Some(0));
}
