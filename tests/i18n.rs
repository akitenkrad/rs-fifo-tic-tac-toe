use rs_fifo_tic_tac_toe::game::Rule;
use rs_fifo_tic_tac_toe::i18n::{Lang, Msg};

#[test]
fn language_defaults_toggles_and_parses_case_insensitively() {
    assert_eq!(Lang::default(), Lang::En);
    assert_eq!(Lang::En.toggle(), Lang::Ja);
    assert_eq!(Lang::Ja.toggle(), Lang::En);
    assert_eq!(Lang::from_str("en"), Some(Lang::En));
    assert_eq!(Lang::from_str("EN"), Some(Lang::En));
    assert_eq!(Lang::from_str("Ja"), Some(Lang::Ja));
    assert_eq!(Lang::from_str("fr"), None);
    assert_eq!(Lang::from_str(""), None);
}

#[test]
fn every_message_is_non_empty_and_translated() {
    for message in Msg::ALL {
        let en = message.text(Lang::En);
        let ja = message.text(Lang::Ja);
        assert!(!en.is_empty(), "missing English text for {message:?}");
        assert!(!ja.is_empty(), "missing Japanese text for {message:?}");
        assert_ne!(en, ja, "untranslated message: {message:?}");
    }
}

#[test]
fn fifo_title_and_settings_use_article_terminology() {
    assert_eq!(Msg::TitleSubtitle.text(Lang::En), "Tic-tac-toe where old marks vanish");
    assert_eq!(Msg::TitleSubtitle.text(Lang::Ja), "古い手が消える三目並べ");
    assert_eq!(Msg::Rule.text(Lang::En), "Timing rule");
    assert_eq!(Msg::Rule.text(Lang::Ja), "消えるタイミング");
    assert_eq!(Msg::CapacityX.text(Lang::En), "X keeps");
    assert_eq!(Msg::CapacityX.text(Lang::Ja), "X が残せる手の数");
    assert_eq!(Msg::CapacityO.text(Lang::En), "O keeps");
    assert_eq!(Msg::CapacityO.text(Lang::Ja), "O が残せる手の数");
    assert_eq!(Msg::Queue.text(Lang::En), "Queues (oldest → newest)");
    assert_eq!(Msg::Queue.text(Lang::Ja), "手の順序（古い → 新しい）");
    assert_eq!(Msg::NextToVanish.text(Lang::En), "Next to vanish");
    assert_eq!(Msg::NextToVanish.text(Lang::Ja), "次に消える手");
}

#[test]
fn japanese_messages_never_call_moves_marks() {
    for message in Msg::ALL {
        let text = message.text(Lang::Ja);
        assert!(!text.contains('印'), "Japanese text for {message:?} contains 印: {text}");
    }
}

#[test]
fn language_supplies_localized_default_names_and_formatted_messages() {
    assert_eq!(Lang::En.default_human_name(), "You");
    assert_eq!(Lang::Ja.default_human_name(), "あなた");
    assert_eq!(Lang::En.default_cpu_name(), "CPU");
    assert_eq!(Lang::Ja.default_cpu_name(), "CPU");
    assert_eq!(Lang::En.move_line(3, "Alice", "X", "a1"), "Move 3: Alice X a1");
    assert_eq!(Lang::Ja.move_line(3, "Alice", "X", "a1"), "手数 3: Alice X a1");
    assert_eq!(Lang::En.turn("You", "X"), "Your turn X");
    assert_eq!(Lang::En.turn("CPU", "O"), "CPU's turn O");
    assert_eq!(Lang::Ja.turn("あなた", "X"), "あなたの番 X");
}

#[test]
fn every_fifo_timing_rule_has_a_bilingual_explanation() {
    let cases = [
        (Rule::T1, "Remove oldest → place → check line", "最も古い手を消す → 打つ → 一列を判定"),
        (Rule::T2, "Place → check line → remove oldest", "打つ → 一列を判定 → 最も古い手を消す"),
        (Rule::T3, "Place → remove oldest → check line", "打つ → 最も古い手を消す → 一列を判定"),
    ];
    for (rule, en, ja) in cases {
        assert_eq!(Lang::En.rule_explanation(rule), en);
        assert_eq!(Lang::Ja.rule_explanation(rule), ja);
    }
}
