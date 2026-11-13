//! FIFO 三目並べのルールエンジン．

use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use crate::i18n::Lang;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mark {
    X,
    O,
}

impl Mark {
    pub const fn other(self) -> Self {
        match self {
            Self::X => Self::O,
            Self::O => Self::X,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Human,
    Cpu,
}

impl Side {
    pub const fn other(self) -> Self {
        match self {
            Self::Human => Self::Cpu,
            Self::Cpu => Self::Human,
        }
    }

    pub fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Human => lang.default_human_name(),
            Self::Cpu => lang.default_cpu_name(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Rule {
    T1,
    T2,
    #[default]
    T3,
}

impl fmt::Display for Rule {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::T1 => "t1",
            Self::T2 => "t2",
            Self::T3 => "t3",
        })
    }
}

impl FromStr for Rule {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.to_ascii_lowercase().as_str() {
            "t1" => Ok(Self::T1),
            "t2" => Ok(Self::T2),
            "t3" => Ok(Self::T3),
            _ => Err(format!("invalid rule {text:?}; expected t1, t2, or t3")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capacity {
    Finite(u8),
    Infinite,
}

impl Capacity {
    pub const VALUES: [Self; 5] = [Self::Finite(1), Self::Finite(2), Self::Finite(3), Self::Finite(4), Self::Infinite];

    pub const fn finite(self) -> Option<u8> {
        match self {
            Self::Finite(value) => Some(value),
            Self::Infinite => None,
        }
    }

    pub const fn is_valid(self) -> bool {
        matches!(self, Self::Finite(1..=4) | Self::Infinite)
    }
}

impl Default for Capacity {
    fn default() -> Self {
        Self::Finite(3)
    }
}

impl fmt::Display for Capacity {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Finite(value) => write!(formatter, "{value}"),
            Self::Infinite => formatter.write_str("inf"),
        }
    }
}

impl FromStr for Capacity {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text.to_ascii_lowercase().as_str() {
            "1" => Ok(Self::Finite(1)),
            "2" => Ok(Self::Finite(2)),
            "3" => Ok(Self::Finite(3)),
            "4" => Ok(Self::Finite(4)),
            "inf" | "infinity" | "∞" => Ok(Self::Infinite),
            _ => Err(format!("invalid capacity {text:?}; expected 1, 2, 3, 4, or inf")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Settings {
    pub rule: Rule,
    pub kx: Capacity,
    pub ko: Capacity,
}

impl Settings {
    pub const fn new(rule: Rule, kx: Capacity, ko: Capacity) -> Self {
        Self { rule, kx, ko }
    }

    pub const fn capacity(self, mark: Mark) -> Capacity {
        match mark {
            Mark::X => self.kx,
            Mark::O => self.ko,
        }
    }

    pub const fn cap(self, mark: Mark) -> Capacity {
        self.capacity(mark)
    }

    pub const fn is_valid(self) -> bool {
        self.kx.is_valid() && self.ko.is_valid()
    }
}

pub const WIN_LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win { side: Side, line: [usize; 3] },
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveError {
    OutOfRange,
    Occupied,
    GameOver,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Evaluation {
    Win(u32),
    Draw,
    Loss(u32),
}

pub fn parse_cell(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes {
        [digit @ b'1'..=b'9'] => Some(usize::from(*digit - b'1')),
        [column, row @ b'1'..=b'3'] => {
            let column = column.to_ascii_lowercase();
            (b'a'..=b'c')
                .contains(&column)
                .then(|| usize::from(*row - b'1') * 3 + usize::from(column - b'a'))
        }
        _ => None,
    }
}

pub fn cell_name(cell: usize) -> String {
    if cell < 9 { (cell + 1).to_string() } else { "?".into() }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    pub board: [Option<Mark>; 9],
    pub first: Side,
    pub to_move: Side,
    pub history: Vec<(Side, usize)>,
    pub vanished: Vec<Option<usize>>,
    pub settings: Settings,
    queues: [Vec<usize>; 2],
    result: Option<Outcome>,
    occurrences: HashMap<u64, u8>,
}

impl Game {
    pub fn new(first: Side) -> Self {
        Self::with_settings(first, Settings::default())
    }

    pub fn with_settings(first: Side, settings: Settings) -> Self {
        assert!(settings.is_valid(), "capacities must be one of 1, 2, 3, 4, or infinity");
        let mut game = Self {
            board: [None; 9],
            first,
            to_move: first,
            history: Vec::new(),
            vanished: Vec::new(),
            settings,
            queues: [Vec::with_capacity(9), Vec::with_capacity(9)],
            result: None,
            occurrences: HashMap::new(),
        };
        game.occurrences.insert(game.packed_position(), 1);
        game
    }

    pub const fn mark_for(&self, side: Side) -> Mark {
        match (side, self.first) {
            (Side::Human, Side::Human) | (Side::Cpu, Side::Cpu) => Mark::X,
            (Side::Human, Side::Cpu) | (Side::Cpu, Side::Human) => Mark::O,
        }
    }

    pub const fn side_for(&self, mark: Mark) -> Side {
        match mark {
            Mark::X => self.first,
            Mark::O => self.first.other(),
        }
    }

    pub fn queue(&self, mark: Mark) -> &[usize] {
        &self.queues[mark_index(mark)]
    }

    pub fn oldest(&self, mark: Mark) -> Option<usize> {
        self.queue(mark).first().copied()
    }

    pub fn last_vanished(&self) -> Option<usize> {
        self.vanished.last().copied().flatten()
    }

    pub fn legal_moves(&self) -> Vec<usize> {
        if self.outcome().is_some() {
            Vec::new()
        } else {
            self.legal_moves_unchecked()
        }
    }

    pub fn apply(&mut self, cell: usize) -> Result<(), MoveError> {
        if cell >= 9 {
            return Err(MoveError::OutOfRange);
        }
        if self.outcome().is_some() {
            return Err(MoveError::GameOver);
        }
        if !self.legal_moves_unchecked().contains(&cell) {
            return Err(MoveError::Occupied);
        }

        let side = self.to_move;
        let mark = self.mark_for(side);
        let capacity = self.settings.capacity(mark);
        let mut vanished = None;
        if self.settings.rule == Rule::T1 {
            vanished = self.remove_at_capacity(mark, capacity);
        }

        self.board[cell] = Some(mark);
        self.queues[mark_index(mark)].push(cell);
        let transient_line = (self.settings.rule == Rule::T2).then(|| line_for(&self.board, mark)).flatten();
        if self.settings.rule != Rule::T1 {
            vanished = self.remove_over_capacity(mark, capacity);
        }
        let winning_line = if self.settings.rule == Rule::T2 {
            transient_line
        } else {
            line_for(&self.board, mark)
        };

        self.history.push((side, cell));
        self.vanished.push(vanished);
        self.to_move = side.other();
        if let Some(line) = winning_line {
            self.result = Some(Outcome::Win { side, line });
            return Ok(());
        }

        let position = self.packed_position();
        let count = self.occurrences.entry(position).or_default();
        *count += 1;
        if *count >= 3 || self.legal_moves_unchecked().is_empty() {
            self.result = Some(Outcome::Draw);
        }
        Ok(())
    }

    pub fn outcome(&self) -> Option<Outcome> {
        self.result
    }

    pub fn is_over(&self) -> bool {
        self.outcome().is_some()
    }

    pub(crate) fn packed_position(&self) -> u64 {
        pack_queues(self.queue(Mark::X), self.queue(Mark::O), self.mark_for(self.to_move), self.settings)
    }

    fn legal_moves_unchecked(&self) -> Vec<usize> {
        let mover = self.mark_for(self.to_move);
        let vacated = if self.settings.rule == Rule::T1 && at_capacity(self.queue(mover).len(), self.settings.capacity(mover)) {
            self.oldest(mover)
        } else {
            None
        };
        (0..9).filter(|&cell| self.board[cell].is_none() || vacated == Some(cell)).collect()
    }

    fn remove_at_capacity(&mut self, mark: Mark, capacity: Capacity) -> Option<usize> {
        if at_capacity(self.queue(mark).len(), capacity) {
            self.remove_oldest(mark)
        } else {
            None
        }
    }

    fn remove_over_capacity(&mut self, mark: Mark, capacity: Capacity) -> Option<usize> {
        let should_remove = match capacity {
            Capacity::Finite(limit) => self.queue(mark).len() > usize::from(limit),
            Capacity::Infinite => false,
        };
        should_remove.then(|| self.remove_oldest(mark)).flatten()
    }

    fn remove_oldest(&mut self, mark: Mark) -> Option<usize> {
        let queue = &mut self.queues[mark_index(mark)];
        if queue.is_empty() {
            return None;
        }
        let cell = queue.remove(0);
        self.board[cell] = None;
        Some(cell)
    }
}

fn at_capacity(len: usize, capacity: Capacity) -> bool {
    match capacity {
        Capacity::Finite(limit) => len == usize::from(limit),
        Capacity::Infinite => false,
    }
}

const fn mark_index(mark: Mark) -> usize {
    match mark {
        Mark::X => 0,
        Mark::O => 1,
    }
}

pub(crate) fn line_for(board: &[Option<Mark>; 9], mark: Mark) -> Option<[usize; 3]> {
    WIN_LINES.into_iter().find(|line| line.iter().all(|&cell| board[cell] == Some(mark)))
}

const PLAYER_BITS: u32 = 20;
const LENGTH_SHIFT: u32 = 16;
const INFINITE_SHIFT: u32 = 19;
const TURN_SHIFT: u32 = 40;

pub(crate) fn pack_queues(x: &[usize], o: &[usize], to_move: Mark, settings: Settings) -> u64 {
    pack_queue(x, settings.kx) | (pack_queue(o, settings.ko) << PLAYER_BITS) | (u64::from(to_move == Mark::O) << TURN_SHIFT)
}

fn pack_queue(queue: &[usize], capacity: Capacity) -> u64 {
    match capacity {
        Capacity::Infinite => {
            let mask = queue.iter().fold(0_u64, |mask, &cell| mask | (1 << cell));
            (1 << INFINITE_SHIFT) | mask
        }
        Capacity::Finite(_) => {
            let cells = queue
                .iter()
                .enumerate()
                .fold(0_u64, |packed, (index, &cell)| packed | ((cell as u64) << (index * 4)));
            cells | ((queue.len() as u64) << LENGTH_SHIFT)
        }
    }
}

pub fn position_value(game: &Game) -> Option<Evaluation> {
    (!game.is_over()).then(|| crate::solver::solve_configuration(game.settings).value_for(game))
}

pub fn solve(game: &Game) -> [Option<Evaluation>; 9] {
    if game.is_over() {
        [None; 9]
    } else {
        crate::solver::solve_configuration(game.settings).evaluations(game)
    }
}

pub fn best_moves(game: &Game) -> Vec<usize> {
    if game.is_over() {
        Vec::new()
    } else {
        crate::solver::solve_configuration(game.settings).best_moves(game)
    }
}

pub(crate) fn better_for_mover(candidate: Evaluation, current: Evaluation) -> bool {
    match (candidate, current) {
        (Evaluation::Win(a), Evaluation::Win(b)) => a < b,
        (Evaluation::Win(_), _) => true,
        (_, Evaluation::Win(_)) => false,
        (Evaluation::Draw, Evaluation::Loss(_)) => true,
        (Evaluation::Loss(_), Evaluation::Draw) => false,
        (Evaluation::Draw, Evaluation::Draw) => false,
        (Evaluation::Loss(a), Evaluation::Loss(b)) => a > b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_uses_published_cell_numbers() {
        for cell in 0..9 {
            assert_eq!(parse_cell(&(cell + 1).to_string()), Some(cell));
            assert_eq!(cell_name(cell), (cell + 1).to_string());
        }
        assert_eq!(parse_cell("a1"), Some(0));
        assert_eq!(parse_cell("C3"), Some(8));
        assert_eq!(cell_name(9), "?");
    }

    #[test]
    fn settings_parse_and_display_round_trip() {
        for rule in [Rule::T1, Rule::T2, Rule::T3] {
            assert_eq!(rule.to_string().parse(), Ok(rule));
        }
        for capacity in Capacity::VALUES {
            assert_eq!(capacity.to_string().parse(), Ok(capacity));
        }
    }
}
