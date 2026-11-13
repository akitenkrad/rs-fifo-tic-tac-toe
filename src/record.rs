//! `.fttrec` 棋譜の読み書きと局面再構成．

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::str::FromStr;

use crate::game::{Capacity, Game, MoveError, Rule, Settings, Side};
use crate::i18n::Lang;

/// 対局設定，先手，表示名，着手列を保持する棋譜．
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub settings: Settings,
    pub first: Side,
    /// `[人間側, CPU側]` の表示名．
    pub names: [Option<String>; 2],
    pub moves: Vec<usize>,
}

impl Record {
    /// `ply` 手を適用した局面を返す．棋譜の範囲外なら `None`．
    pub fn game_at(&self, ply: usize) -> Option<Game> {
        game_at(self, ply)
    }

    /// 対局者の表示名を返す．
    pub fn name(&self, side: Side, lang: Lang) -> &str {
        let index = usize::from(side == Side::Cpu);
        self.names[index].as_deref().unwrap_or_else(|| match side {
            Side::Human => lang.default_human_name(),
            Side::Cpu => lang.default_cpu_name(),
        })
    }
}

/// 棋譜の構文・合法性エラー．すべて入力上の行番号を保持する．
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordError {
    UnknownKey { line: usize, key: String },
    DuplicateKey { line: usize, key: String },
    HeaderAfterMove { line: usize },
    InvalidRule { line: usize, value: String },
    InvalidCapacity { line: usize, key: String, value: String },
    InvalidFirst { line: usize, value: String },
    EmptyName { line: usize, key: String },
    InvalidMove { line: usize, value: String },
    CellOccupied { line: usize, cell: usize },
    MoveAfterGameOver { line: usize },
}

impl RecordError {
    pub fn line(&self) -> usize {
        match self {
            Self::UnknownKey { line, .. }
            | Self::DuplicateKey { line, .. }
            | Self::HeaderAfterMove { line }
            | Self::InvalidRule { line, .. }
            | Self::InvalidCapacity { line, .. }
            | Self::InvalidFirst { line, .. }
            | Self::EmptyName { line, .. }
            | Self::InvalidMove { line, .. }
            | Self::CellOccupied { line, .. }
            | Self::MoveAfterGameOver { line } => *line,
        }
    }
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line())?;
        match self {
            Self::UnknownKey { key, .. } => write!(f, "unknown key '{key}'"),
            Self::DuplicateKey { key, .. } => write!(f, "duplicate key '{key}'"),
            Self::HeaderAfterMove { .. } => write!(f, "header after first move"),
            Self::InvalidRule { value, .. } => write!(f, "invalid rule '{value}'"),
            Self::InvalidCapacity { key, value, .. } => write!(f, "invalid {key} capacity '{value}'"),
            Self::InvalidFirst { value, .. } => write!(f, "invalid first side '{value}'"),
            Self::EmptyName { key, .. } => write!(f, "{key} name must not be empty"),
            Self::InvalidMove { value, .. } => write!(f, "invalid move '{value}'"),
            Self::CellOccupied { cell, .. } => write!(f, "cell {} is already occupied", cell + 1),
            Self::MoveAfterGameOver { .. } => write!(f, "move after game over"),
        }
    }
}

impl Error for RecordError {}

/// UTF-8 の `.fttrec` テキストを解析する．
pub fn parse(text: &str) -> Result<Record, RecordError> {
    let mut settings = Settings::default();
    let mut first = Side::Human;
    let mut names = [None, None];
    let mut moves = Vec::new();
    let mut game = Game::with_settings(first, settings);
    let mut seen_keys = HashSet::new();
    let mut saw_move = false;

    for (index, raw_line) in text.lines().enumerate() {
        let line = index + 1;
        let content = raw_line.split_once('#').map_or(raw_line, |(before, _)| before).trim();
        if content.is_empty() {
            continue;
        }

        if let Some((raw_key, raw_value)) = content.split_once('=') {
            if saw_move {
                return Err(RecordError::HeaderAfterMove { line });
            }
            let key = raw_key.trim();
            let value = raw_value.trim();
            if !matches!(key, "rule" | "kx" | "ko" | "first" | "human" | "cpu") {
                return Err(RecordError::UnknownKey { line, key: key.to_string() });
            }
            if !seen_keys.insert(key.to_string()) {
                return Err(RecordError::DuplicateKey { line, key: key.to_string() });
            }
            match key {
                "rule" => {
                    settings.rule = Rule::from_str(value).map_err(|_| RecordError::InvalidRule {
                        line,
                        value: value.to_string(),
                    })?;
                }
                "kx" | "ko" => {
                    let capacity = Capacity::from_str(value).map_err(|_| RecordError::InvalidCapacity {
                        line,
                        key: key.to_string(),
                        value: value.to_string(),
                    })?;
                    if key == "kx" {
                        settings.kx = capacity;
                    } else {
                        settings.ko = capacity;
                    }
                }
                "first" => {
                    first = match value {
                        "human" => Side::Human,
                        "cpu" => Side::Cpu,
                        _ => {
                            return Err(RecordError::InvalidFirst {
                                line,
                                value: value.to_string(),
                            });
                        }
                    };
                }
                "human" | "cpu" => {
                    if value.is_empty() {
                        return Err(RecordError::EmptyName { line, key: key.to_string() });
                    }
                    names[usize::from(key == "cpu")] = Some(value.to_string());
                }
                _ => unreachable!(),
            }
            game = Game::with_settings(first, settings);
            continue;
        }

        saw_move = true;
        if game.is_over() {
            return Err(RecordError::MoveAfterGameOver { line });
        }
        let cell = parse_move(content).ok_or_else(|| RecordError::InvalidMove {
            line,
            value: content.to_string(),
        })?;
        match game.apply(cell) {
            Ok(()) => moves.push(cell),
            Err(MoveError::Occupied) => return Err(RecordError::CellOccupied { line, cell }),
            Err(MoveError::GameOver) => return Err(RecordError::MoveAfterGameOver { line }),
            Err(MoveError::OutOfRange) => unreachable!("parse_move returned an invalid cell"),
        }
    }

    Ok(Record {
        settings,
        first,
        names,
        moves,
    })
}

fn parse_move(text: &str) -> Option<usize> {
    match text.as_bytes() {
        [digit @ b'1'..=b'9'] => Some(usize::from(*digit - b'1')),
        _ => None,
    }
}

/// 棋譜を数値表記の標準テキストへ変換する．
pub fn to_text(record: &Record) -> String {
    let first = match record.first {
        Side::Human => "human",
        Side::Cpu => "cpu",
    };
    let mut text = format!(
        "# rs-fifo-tic-tac-toe record v1\nrule = {}\nkx = {}\nko = {}\nfirst = {first}\n",
        record.settings.rule, record.settings.kx, record.settings.ko
    );
    if let Some(name) = record.names[0].as_deref().filter(|name| !matches!(*name, "You" | "あなた")) {
        text.push_str(&format!("human = {name}\n"));
    }
    if let Some(name) = record.names[1].as_deref().filter(|name| *name != "CPU") {
        text.push_str(&format!("cpu = {name}\n"));
    }
    text.push('\n');
    for &cell in &record.moves {
        text.push(char::from(b'1' + cell as u8));
        text.push('\n');
    }
    text
}

/// `ply` 手を適用した局面を，履歴を含めて再構成する．
pub fn game_at(record: &Record, ply: usize) -> Option<Game> {
    if ply > record.moves.len() {
        return None;
    }
    let mut game = Game::with_settings(record.first, record.settings);
    for &cell in record.moves.iter().take(ply) {
        game.apply(cell).ok()?;
    }
    Some(game)
}
