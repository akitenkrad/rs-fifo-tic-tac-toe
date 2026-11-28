//! 画面遷移・入力・アニメーションの状態管理．

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::ai::{self, Difficulty, Rng};
use crate::analysis::{TrailPoint, evaluation_trail};
use crate::game::{Capacity, Evaluation, Game, Mark, Outcome, Rule, Settings, Side};
use crate::graphics::{GraphicsDetection, TerminalPixelSize, update_cell_pixels};
use crate::i18n::{Lang, Msg};
use crate::record::{Record, to_text};
use crate::solver::{Solution, solve_configuration};
use crate::ui::board_image::BoardImageCache;
use crate::ui::result_image::ResultImageCache;
use crate::ui::title_image::TitleImageCache;

/// CPU が考えているふりをする時間．
const CPU_THINK: Duration = Duration::from_millis(650);
/// CPU が選んだマスを見せる時間．
const CPU_SHOW: Duration = Duration::from_millis(500);
/// マークが現れるアニメーションの長さ．
pub const PLACEMENT_ANIM: Duration = Duration::from_millis(480);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Title,
    About,
    Playing,
    GameOver,
}

/// 通常対局または棋譜リプレイの実行モード．
pub enum Mode {
    Normal,
    Replay(ReplayState),
}

pub struct ReplayState {
    pub record: Record,
    pub position: usize,
    pub paused: bool,
    pub interval: Duration,
    pub exit_on_end: bool,
    next_advance_at: Instant,
}

/// 置いたマークが現れるアニメーション．
pub struct Placement {
    pub cell: usize,
    pub mark: Mark,
    pub by: Side,
    pub vanished: Option<usize>,
    pub started: Instant,
}

impl Placement {
    pub fn progress(&self) -> f32 {
        (self.started.elapsed().as_secs_f32() / PLACEMENT_ANIM.as_secs_f32()).min(1.0)
    }
}

pub struct CpuTurn {
    pub cell: usize,
    pub started: Instant,
    pub showing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Hint {
    None,
    Solving,
    Moves { cells: Vec<usize>, evaluation: Evaluation },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvaluationPanel {
    Hidden,
    Solving,
    Ready([Option<Evaluation>; 9]),
    Failed,
}

/// 結果画面の評価の推移の帯の状態．
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResultTrail {
    /// ソルバの解析を待っている．
    Solving,
    /// 帯の値．`perspective` はどちらの側から見た値か．
    Ready { points: Vec<TrailPoint>, perspective: Mark },
    /// 解析に失敗した（帯を出さない）．
    Failed,
}

type SolverResult = (Settings, Result<Arc<Solution>, String>);

struct SolverCache {
    ready: HashMap<Settings, Arc<Solution>>,
    in_flight: HashSet<Settings>,
    failed: HashSet<Settings>,
    sender: mpsc::Sender<SolverResult>,
    receiver: mpsc::Receiver<SolverResult>,
}

impl SolverCache {
    fn new() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            ready: HashMap::new(),
            in_flight: HashSet::new(),
            failed: HashSet::new(),
            sender,
            receiver,
        }
    }

    fn request(&mut self, settings: Settings) {
        if self.ready.contains_key(&settings) || self.in_flight.contains(&settings) || self.failed.contains(&settings) {
            return;
        }
        self.in_flight.insert(settings);
        let sender = self.sender.clone();
        thread::spawn(move || {
            let result = std::panic::catch_unwind(|| solve_configuration(settings)).map_err(|_| "solver thread panicked".to_string());
            let _ = sender.send((settings, result));
        });
    }

    fn poll(&mut self) {
        while let Ok((settings, result)) = self.receiver.try_recv() {
            self.in_flight.remove(&settings);
            match result {
                Ok(solution) => {
                    self.ready.insert(settings, solution);
                }
                Err(_) => {
                    self.failed.insert(settings);
                }
            }
        }
    }

    fn get(&self, settings: Settings) -> Option<&Arc<Solution>> {
        self.ready.get(&settings)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

/// 紙吹雪や雨粒．座標は画面全体を `[0, 1]` に正規化する．
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub glyph: char,
    pub color: (u8, u8, u8),
}

pub struct App {
    pub lang: Lang,
    pub mode: Mode,
    pub screen: Screen,
    pub game: Game,
    pub settings: Settings,
    pub difficulty: Difficulty,
    pub first: Side,
    pub cursor: usize,
    pub show_evaluation: bool,
    pub hint: Hint,
    pub log: Vec<(Side, Mark, usize, Option<usize>)>,
    pub message: String,
    pub placement: Option<Placement>,
    pub cpu: Option<CpuTurn>,
    pub particles: Vec<Particle>,
    pub frame: u64,
    pub game_over_at: Option<Instant>,
    pub stats: Stats,
    pub should_quit: bool,
    pub graphics: GraphicsDetection,
    /// 盤面の画像と protocol のキャッシュ（描画は `&App` で行うので内部可変）．
    pub board_images: RefCell<BoardImageCache>,
    /// タイトルロゴの画像と protocol のキャッシュ．画面を移っても捨てない（タイトル画面に戻るたびに作り直さない）．
    pub title_images: RefCell<TitleImageCache>,
    /// 結果画面の画像（縮図と帯）と protocol のキャッシュ．
    pub result_images: RefCell<ResultImageCache>,
    record_dir: PathBuf,
    rng: Rng,
    solver: SolverCache,
}

const CONFETTI: [(u8, u8, u8); 6] = [
    (236, 112, 99),
    (245, 176, 65),
    (72, 201, 176),
    (93, 173, 226),
    (165, 105, 189),
    (240, 98, 146),
];

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self::with_settings(Lang::default(), Settings::default())
    }

    pub fn with_settings(lang: Lang, settings: Settings) -> Self {
        Self {
            lang,
            mode: Mode::Normal,
            screen: Screen::Title,
            game: Game::with_settings(Side::Human, settings),
            settings,
            difficulty: Difficulty::Normal,
            first: Side::Human,
            cursor: 4,
            show_evaluation: false,
            hint: Hint::None,
            log: Vec::new(),
            message: String::new(),
            placement: None,
            cpu: None,
            particles: Vec::new(),
            frame: 0,
            game_over_at: None,
            stats: Stats::default(),
            should_quit: false,
            graphics: GraphicsDetection::default(),
            board_images: RefCell::new(BoardImageCache::new()),
            title_images: RefCell::new(TitleImageCache::new()),
            result_images: RefCell::new(ResultImageCache::new()),
            record_dir: PathBuf::from("."),
            rng: Rng::seeded(),
            solver: SolverCache::new(),
        }
    }

    pub fn with_lang(lang: Lang) -> Self {
        Self::with_settings(lang, Settings::default())
    }

    /// 棋譜を先頭局面から再生する App を作る．
    pub fn new_replay(record: Record, interval: Duration, paused: bool, exit_on_end: bool, lang: Lang) -> Self {
        let interval = interval.max(PLACEMENT_ANIM);
        let game = record.game_at(0).expect("parsed records have an initial position");
        let mut app = Self::with_lang(lang);
        app.screen = Screen::Playing;
        app.first = record.first;
        app.settings = record.settings;
        app.game = game;
        app.message = Msg::RecordStart.text(lang).into();
        app.mode = Mode::Replay(ReplayState {
            record,
            position: 0,
            paused,
            interval,
            exit_on_end,
            next_advance_at: Instant::now() + interval,
        });
        app
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        if self.screen == Screen::Title {
            self.game = Game::with_settings(self.first, settings);
        }
    }

    pub fn set_record_dir(&mut self, dir: impl Into<PathBuf>) {
        self.record_dir = dir.into();
    }

    pub fn set_graphics_detection(&mut self, detection: GraphicsDetection) {
        self.graphics = detection;
        self.board_images.get_mut().clear();
        self.title_images.get_mut().clear();
        self.result_images.get_mut().clear();
    }

    pub fn update_graphics_cell_pixels(&mut self, size: TerminalPixelSize) {
        self.graphics.cell_pixels = update_cell_pixels(self.graphics.cell_pixels, size);
        // 端末の大きさか 1 セルの画素数が変わったので，盤面・ロゴ・結果画面の画像を作り直す．
        self.board_images.get_mut().clear();
        self.title_images.get_mut().clear();
        self.result_images.get_mut().clear();
    }

    pub fn replay(&self) -> Option<&ReplayState> {
        match &self.mode {
            Mode::Normal => None,
            Mode::Replay(replay) => Some(replay),
        }
    }

    fn replay_mut(&mut self) -> Option<&mut ReplayState> {
        match &mut self.mode {
            Mode::Normal => None,
            Mode::Replay(replay) => Some(replay),
        }
    }

    pub fn side_name(&self, side: Side) -> &str {
        match &self.mode {
            Mode::Normal => side.label(self.lang),
            Mode::Replay(replay) => replay.record.name(side, self.lang),
        }
    }

    pub fn human_mark(&self) -> Mark {
        self.game.mark_for(Side::Human)
    }

    pub fn human_can_act(&self) -> bool {
        matches!(self.mode, Mode::Normal)
            && self.screen == Screen::Playing
            && self.game.to_move == Side::Human
            && self.placement.is_none()
            && self.cpu.is_none()
            && self.game.outcome().is_none()
    }

    pub fn evaluation_panel(&self) -> EvaluationPanel {
        if !self.show_evaluation {
            return EvaluationPanel::Hidden;
        }
        if self.solver.failed.contains(&self.game.settings) {
            return EvaluationPanel::Failed;
        }
        match self.solver.get(self.game.settings) {
            Some(solution) => EvaluationPanel::Ready(solution.evaluations(&self.game)),
            None => EvaluationPanel::Solving,
        }
    }

    /// 結果画面の帯を見る側．通常の対局は人間の側，リプレイは X の側．
    pub fn trail_perspective(&self) -> Mark {
        match self.mode {
            Mode::Normal => self.human_mark(),
            Mode::Replay(_) => Mark::X,
        }
    }

    /// 結果画面の評価の推移の帯．ソルバが未解決なら `Solving`（解析は終局時に依頼する）．
    pub fn result_trail(&self) -> ResultTrail {
        let settings = self.game.settings;
        if self.solver.failed.contains(&settings) {
            return ResultTrail::Failed;
        }
        match self.solver.get(settings) {
            Some(solution) => {
                let perspective = self.trail_perspective();
                ResultTrail::Ready {
                    points: evaluation_trail(solution, settings, &self.game.history, perspective),
                    perspective,
                }
            }
            None => ResultTrail::Solving,
        }
    }

    /// 解析済みのソルバの結果を渡す（テスト用．背景の解析を待たずに帯を出す）．
    #[doc(hidden)]
    pub fn provide_solution(&mut self, solution: Arc<Solution>) {
        let settings = solution.settings();
        self.solver.in_flight.remove(&settings);
        self.solver.ready.insert(settings, solution);
    }

    /// 解析に失敗したことにする（テスト用）．
    #[doc(hidden)]
    pub fn mark_solution_failed(&mut self, settings: Settings) {
        self.solver.in_flight.remove(&settings);
        self.solver.failed.insert(settings);
    }

    pub fn on_key(&mut self, key: KeyEvent) {
        let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c');
        if ctrl_c {
            self.should_quit = true;
            return;
        }
        if self.screen == Screen::About {
            if matches!(key.code, KeyCode::Esc | KeyCode::Char('a') | KeyCode::Char('q')) {
                self.screen = Screen::Title;
            }
            return;
        }
        if key.code == KeyCode::Char('q') {
            self.should_quit = true;
            return;
        }
        if matches!(self.mode, Mode::Replay(_)) {
            match key.code {
                KeyCode::Esc => self.should_quit = true,
                KeyCode::Char('t') => self.leave_replay_to_title(),
                _ => self.on_replay_key(key.code),
            }
            return;
        }
        match self.screen {
            Screen::Title => self.on_title_key(key.code),
            Screen::About => unreachable!("About input is handled before mode-specific input"),
            Screen::Playing => self.on_play_key(key.code),
            Screen::GameOver => match key.code {
                KeyCode::Enter | KeyCode::Char(' ') | KeyCode::Char('n') => self.start(),
                KeyCode::Char('t') | KeyCode::Esc => self.screen = Screen::Title,
                KeyCode::Char('s') => self.save_record(),
                _ => {}
            },
        }
    }

    fn on_title_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter | KeyCode::Char(' ') => self.start(),
            KeyCode::Char('r') => self.settings.rule = next_rule(self.settings.rule),
            KeyCode::Char('x') => self.settings.kx = next_capacity(self.settings.kx),
            KeyCode::Char('o') => self.settings.ko = next_capacity(self.settings.ko),
            KeyCode::Char('d') => self.difficulty = self.difficulty.next(),
            KeyCode::Char('f') => self.first = self.first.other(),
            KeyCode::Char('l') => self.lang = self.lang.toggle(),
            KeyCode::Char('a') => self.screen = Screen::About,
            _ => {}
        }
    }

    fn on_play_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('e') => {
                self.show_evaluation = !self.show_evaluation;
                if self.show_evaluation {
                    self.solver.request(self.game.settings);
                }
            }
            KeyCode::Char('s') => self.save_record(),
            KeyCode::Char('n') => self.start(),
            KeyCode::Char('t') | KeyCode::Esc => self.screen = Screen::Title,
            _ if !self.human_can_act() => {}
            KeyCode::Left => self.move_cursor(-1, 0),
            KeyCode::Right => self.move_cursor(1, 0),
            KeyCode::Up => self.move_cursor(0, -1),
            KeyCode::Down => self.move_cursor(0, 1),
            KeyCode::Char(c @ '1'..='9') => {
                let cell = usize::from(c as u8 - b'1');
                self.cursor = cell;
                self.perform(cell);
            }
            KeyCode::Enter | KeyCode::Char(' ') => self.perform(self.cursor),
            KeyCode::Char('h') => self.show_hint(),
            _ => {}
        }
    }

    fn move_cursor(&mut self, dx: isize, dy: isize) {
        let col = (self.cursor % 3) as isize;
        let row = (self.cursor / 3) as isize;
        let col = (col + dx).rem_euclid(3);
        let row = (row + dy).rem_euclid(3);
        self.cursor = (row * 3 + col) as usize;
    }

    fn show_hint(&mut self) {
        self.solver.request(self.game.settings);
        let Some(solution) = self.solver.get(self.game.settings) else {
            self.hint = Hint::Solving;
            self.message = Msg::Solving.text(self.lang).into();
            return;
        };
        let cells = solution.best_moves(&self.game);
        let evaluations = solution.evaluations(&self.game);
        let Some(evaluation) = cells.first().and_then(|&cell| evaluations[cell]) else {
            return;
        };
        self.cursor = cells[0];
        self.hint = Hint::Moves { cells, evaluation };
    }

    pub fn start(&mut self) {
        self.mode = Mode::Normal;
        self.game = Game::with_settings(self.first, self.settings);
        self.cursor = 4;
        self.hint = Hint::None;
        self.log.clear();
        self.placement = None;
        self.cpu = None;
        self.particles.clear();
        self.game_over_at = None;
        self.screen = Screen::Playing;
        if self.show_evaluation || self.game.to_move == Side::Cpu {
            self.solver.request(self.settings);
        }
        self.update_message();
    }

    fn perform(&mut self, cell: usize) {
        let by = self.game.to_move;
        let mark = self.game.mark_for(by);
        if self.game.apply(cell).is_err() {
            self.message = Msg::CellUnavailable.text(self.lang).into();
            return;
        }
        let vanished = self.game.last_vanished();
        self.log.push((by, mark, cell, vanished));
        self.cursor = cell;
        self.hint = Hint::None;
        self.cpu = None;
        self.placement = Some(Placement {
            cell,
            mark,
            by,
            vanished,
            started: Instant::now(),
        });
        self.message = self
            .lang
            .placed_with_vanished(self.side_name(by), &crate::game::cell_name(cell), vanished);
    }

    fn update_message(&mut self) {
        self.message = match self.game.to_move {
            Side::Human => Msg::HumanTurn.text(self.lang).into(),
            Side::Cpu => Msg::CpuThinking.text(self.lang).into(),
        };
    }

    pub fn on_tick(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        self.solver.poll();
        if matches!(self.hint, Hint::Solving) && self.solver.get(self.game.settings).is_some() {
            self.show_hint();
        }
        self.update_particles();

        if self.screen == Screen::GameOver
            && self.replay().is_some_and(|replay| replay.exit_on_end)
            && self.game.outcome().is_some()
            && self.game_over_at.is_some_and(|at| at.elapsed() >= Duration::from_secs(3))
        {
            self.should_quit = true;
        }
        if self.screen != Screen::Playing {
            return;
        }
        if matches!(self.mode, Mode::Replay(_)) {
            self.on_replay_tick();
            return;
        }
        if let Some(placement) = &self.placement {
            if placement.started.elapsed() >= PLACEMENT_ANIM {
                self.placement = None;
                if self.game.outcome().is_some() {
                    self.finish_normal();
                } else {
                    self.update_message();
                }
            }
            return;
        }
        if self.game.to_move == Side::Cpu {
            let Some(solution) = self.solver.get(self.game.settings).cloned() else {
                self.solver.request(self.game.settings);
                self.message = Msg::Solving.text(self.lang).into();
                return;
            };
            match &mut self.cpu {
                None => {
                    if let Some(cell) = ai::choose(&self.game, &solution, self.difficulty, &mut self.rng) {
                        self.cpu = Some(CpuTurn {
                            cell,
                            started: Instant::now(),
                            showing: false,
                        });
                    }
                }
                Some(turn) => {
                    let elapsed = turn.started.elapsed();
                    if !turn.showing && elapsed >= CPU_THINK {
                        turn.showing = true;
                        self.cursor = turn.cell;
                    } else if turn.showing && elapsed >= CPU_THINK + CPU_SHOW {
                        let cell = turn.cell;
                        self.perform(cell);
                    }
                }
            }
        }
    }

    fn finish_normal(&mut self) {
        if self.screen == Screen::GameOver {
            return;
        }
        let Some(outcome) = self.game.outcome() else {
            return;
        };
        self.screen = Screen::GameOver;
        self.game_over_at = Some(Instant::now());
        // 結果画面の評価の推移の帯のために解析を依頼する（済んでいれば何もしない）．
        self.solver.request(self.game.settings);
        match outcome {
            Outcome::Win { side: Side::Human, .. } => {
                self.stats.wins += 1;
                self.message = Msg::HumanWins.text(self.lang).into();
                for _ in 0..140 {
                    self.spawn_confetti(-0.6);
                }
            }
            Outcome::Win { side: Side::Cpu, .. } => {
                self.stats.losses += 1;
                self.message = Msg::CpuWins.text(self.lang).into();
            }
            Outcome::Draw => {
                self.stats.draws += 1;
                self.message = Msg::Draw.text(self.lang).into();
            }
        }
    }

    /// リプレイを抜けてタイトル画面へ移る．以後は普通の対局のモードで，リプレイの状態（棋譜とその設定・
    /// 再生位置・アニメーション・結果画面の画像のキャッシュ）は持ち越さない．設定と先手は通常の起動と同じ既定に戻す．
    fn leave_replay_to_title(&mut self) {
        if !matches!(self.mode, Mode::Replay(_)) {
            return;
        }
        self.mode = Mode::Normal;
        self.first = Side::Human;
        self.settings = Settings::default();
        self.game = Game::with_settings(self.first, self.settings);
        self.cursor = 4;
        self.hint = Hint::None;
        self.log.clear();
        self.message.clear();
        self.placement = None;
        self.cpu = None;
        self.particles.clear();
        self.game_over_at = None;
        self.result_images.get_mut().clear();
        self.board_images.get_mut().clear();
        self.screen = Screen::Title;
    }

    fn on_replay_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char(' ') => {
                let now = Instant::now();
                let placement_active = self.placement.is_some();
                if let Some(replay) = self.replay_mut() {
                    replay.paused = !replay.paused;
                    if !replay.paused && !placement_active {
                        replay.next_advance_at = now + replay.interval;
                    }
                }
            }
            KeyCode::Right | KeyCode::Char('l') if self.placement.is_none() => self.replay_step_forward(),
            KeyCode::Left | KeyCode::Char('h') => {
                let position = self.replay().map_or(0, |state| state.position.saturating_sub(1));
                self.replay_go_to(position);
            }
            KeyCode::Home | KeyCode::Char('g') => self.replay_go_to(0),
            KeyCode::End | KeyCode::Char('G') => {
                let end = self.replay().map_or(0, |state| state.record.moves.len());
                self.replay_go_to(end);
            }
            KeyCode::Char('+') | KeyCode::Char('=') => self.change_replay_speed(true),
            KeyCode::Char('-') => self.change_replay_speed(false),
            KeyCode::Char('e') => {
                self.show_evaluation = !self.show_evaluation;
                if self.show_evaluation {
                    self.solver.request(self.game.settings);
                }
            }
            _ => {}
        }
    }

    fn change_replay_speed(&mut self, faster: bool) {
        const STEP: Duration = Duration::from_millis(250);
        let now = Instant::now();
        if let Some(replay) = self.replay_mut() {
            replay.interval = if faster {
                replay.interval.saturating_sub(STEP).max(PLACEMENT_ANIM)
            } else {
                replay.interval.saturating_add(STEP)
            };
            replay.next_advance_at = now + replay.interval;
        }
    }

    fn replay_step_forward(&mut self) {
        let Some((position, cell)) = self
            .replay()
            .and_then(|state| state.record.moves.get(state.position).copied().map(|cell| (state.position, cell)))
        else {
            return;
        };
        self.perform(cell);
        if let Some(replay) = self.replay_mut() {
            replay.position = position + 1;
        }
    }

    fn replay_go_to(&mut self, position: usize) {
        let Some((position, game, log, interval, at_end)) = self.replay().map(|state| {
            let position = position.min(state.record.moves.len());
            let game = state.record.game_at(position).expect("position is within the parsed record");
            let log = game
                .history
                .iter()
                .zip(&game.vanished)
                .map(|(&(side, cell), &vanished)| (side, game.mark_for(side), cell, vanished))
                .collect();
            (position, game, log, state.interval, position == state.record.moves.len())
        }) else {
            return;
        };
        self.game = game;
        self.log = log;
        self.cursor = self.game.history.last().map_or(4, |&(_, cell)| cell);
        self.placement = None;
        self.cpu = None;
        self.hint = Hint::None;
        self.particles.clear();
        self.game_over_at = None;
        self.screen = Screen::Playing;
        if let Some(replay) = self.replay_mut() {
            replay.position = position;
            replay.next_advance_at = Instant::now() + interval;
        }
        if at_end {
            self.finish_replay();
        } else {
            self.message = self.lang.showing_move(position);
        }
    }

    fn on_replay_tick(&mut self) {
        if let Some(placement) = &self.placement {
            if placement.started.elapsed() < PLACEMENT_ANIM {
                return;
            }
            self.placement = None;
            let Some((at_end, interval)) = self.replay().map(|state| (state.position == state.record.moves.len(), state.interval)) else {
                return;
            };
            if at_end {
                self.finish_replay();
            } else if let Some(replay) = self.replay_mut() {
                replay.next_advance_at = Instant::now() + interval;
            }
            return;
        }

        let due = self
            .replay()
            .is_some_and(|state| !state.paused && Instant::now() >= state.next_advance_at);
        if !due {
            return;
        }
        let at_end = self.replay().is_some_and(|state| state.position == state.record.moves.len());
        if at_end {
            self.finish_replay();
        } else {
            self.replay_step_forward();
        }
    }

    fn finish_replay(&mut self) {
        self.screen = Screen::GameOver;
        self.game_over_at = Some(Instant::now());
        self.solver.request(self.game.settings);
        self.cpu = None;
        self.placement = None;
        self.message = match self.game.outcome() {
            Some(Outcome::Win { side, .. }) => self.lang.winner(self.side_name(side)),
            Some(Outcome::Draw) => Msg::Draw.text(self.lang).into(),
            None => Msg::EndOfRecord.text(self.lang).into(),
        };
    }

    fn save_record(&mut self) {
        if !matches!(self.mode, Mode::Normal) {
            return;
        }
        let record = Record {
            settings: self.settings,
            first: self.first,
            names: [None, None],
            moves: self.game.history.iter().map(|&(_, cell)| cell).collect(),
        };
        let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        let path = self.record_dir.join(format!("fttt-{seconds}.fttrec"));
        self.message = match std::fs::write(&path, to_text(&record)) {
            Ok(()) => self.lang.record_saved(&display_path(&path)),
            Err(error) => self.lang.record_save_failed(error),
        };
    }

    fn spawn_confetti(&mut self, min_y: f32) {
        const GLYPHS: [char; 6] = ['*', '+', 'o', 'x', '%', '#'];
        let color = CONFETTI[self.rng.range(0, CONFETTI.len() - 1)];
        let glyph = GLYPHS[self.rng.range(0, GLYPHS.len() - 1)];
        let x = rng_unit(&mut self.rng);
        let y = min_y * rng_unit(&mut self.rng);
        let vx = (rng_unit(&mut self.rng) - 0.5) * 0.008;
        let vy = 0.004 + rng_unit(&mut self.rng) * 0.01;
        self.particles.push(Particle { x, y, vx, vy, glyph, color });
    }

    fn spawn_rain(&mut self) {
        let x = rng_unit(&mut self.rng);
        let vy = 0.01 + rng_unit(&mut self.rng) * 0.01;
        let glyph = if self.rng.chance(50) { '.' } else { ':' };
        self.particles.push(Particle {
            x,
            y: -0.05,
            vx: 0.0,
            vy,
            glyph,
            color: (90, 105, 140),
        });
    }

    fn update_particles(&mut self) {
        if self.screen == Screen::GameOver
            && matches!(self.mode, Mode::Normal)
            && self.game_over_at.is_some_and(|at| at.elapsed() < Duration::from_secs(4))
        {
            match self.game.outcome() {
                Some(Outcome::Win { side: Side::Human, .. }) if self.particles.len() < 260 => {
                    for _ in 0..3 {
                        self.spawn_confetti(-0.05);
                    }
                }
                Some(Outcome::Win { side: Side::Cpu, .. }) if self.particles.len() < 120 => {
                    self.spawn_rain();
                }
                _ => {}
            }
        } else if self.screen == Screen::Title {
            self.particles.clear();
        }
        for particle in &mut self.particles {
            particle.vy += 0.0004;
            particle.x += particle.vx;
            particle.y += particle.vy;
            particle.vx *= 0.99;
        }
        self.particles.retain(|particle| particle.y < 1.05 && (-0.1..1.1).contains(&particle.x));
    }
}

fn display_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn rng_unit(rng: &mut Rng) -> f32 {
    (rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
}

fn next_rule(rule: Rule) -> Rule {
    match rule {
        Rule::T1 => Rule::T2,
        Rule::T2 => Rule::T3,
        Rule::T3 => Rule::T1,
    }
}

fn next_capacity(capacity: Capacity) -> Capacity {
    match capacity {
        Capacity::Finite(1) => Capacity::Finite(2),
        Capacity::Finite(2) => Capacity::Finite(3),
        Capacity::Finite(3) => Capacity::Finite(4),
        Capacity::Finite(4) => Capacity::Infinite,
        Capacity::Infinite | Capacity::Finite(_) => Capacity::Finite(1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Game, Mark, Outcome, Side};
    use crate::i18n::Lang;
    use crate::record::{Record, parse};
    use ratatui::crossterm::event::{KeyCode, KeyEvent};
    use std::fs;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::from(code)
    }

    fn complete_record() -> Record {
        Record {
            settings: Settings::default(),
            first: Side::Human,
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: vec![0, 3, 1, 4, 2],
        }
    }

    fn unfinished_record() -> Record {
        Record {
            settings: Settings::default(),
            first: Side::Cpu,
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: vec![4, 0, 8],
        }
    }

    fn assert_game_matches(actual: &Game, expected: &Game) {
        assert_eq!(actual.board, expected.board);
        assert_eq!(actual.first, expected.first);
        assert_eq!(actual.to_move, expected.to_move);
        assert_eq!(actual.history, expected.history);
    }

    #[test]
    fn number_keys_place_the_numbered_cell_immediately() {
        let mut app = App::new();
        app.start();

        app.on_key(key(KeyCode::Char('5')));
        assert_eq!(app.cursor, 4);
        assert_eq!(app.game.board[4], Some(Mark::X));
        assert!(app.placement.is_some());
    }

    #[test]
    fn starting_a_new_game_keeps_a_visible_evaluation_panel_live() {
        let mut app = App::new();
        app.show_evaluation = true;
        app.start();

        assert!(app.solver.in_flight.contains(&app.settings));
        assert_eq!(app.evaluation_panel(), EvaluationPanel::Solving);
    }

    #[test]
    fn a_pending_hint_is_filled_when_the_background_solution_arrives() {
        let mut app = App::new();
        app.start();
        app.hint = Hint::Solving;
        app.solver.ready.insert(app.settings, solve_configuration(app.settings));

        app.on_tick();

        assert!(matches!(app.hint, Hint::Moves { .. }));
    }

    #[test]
    fn replay_navigation_reconstructs_board_and_history() {
        let record = complete_record();
        let mut app = App::new_replay(record.clone(), Duration::from_millis(10), true, false, Lang::En);

        assert_game_matches(&app.game, &record.game_at(0).unwrap());
        app.on_key(key(KeyCode::Right));
        assert_eq!(app.replay().unwrap().position, 1);
        assert_game_matches(&app.game, &record.game_at(1).unwrap());

        app.on_key(key(KeyCode::Left));
        assert_eq!(app.replay().unwrap().position, 0);
        assert_game_matches(&app.game, &record.game_at(0).unwrap());

        app.on_key(key(KeyCode::End));
        assert_eq!(app.replay().unwrap().position, record.moves.len());
        assert_game_matches(&app.game, &record.game_at(record.moves.len()).unwrap());

        app.on_key(key(KeyCode::Home));
        assert_eq!(app.replay().unwrap().position, 0);
        assert_game_matches(&app.game, &record.game_at(0).unwrap());
    }

    #[test]
    fn autoplay_waits_for_interval_and_placement_without_cpu_thinking() {
        let mut app = App::new_replay(complete_record(), PLACEMENT_ANIM + Duration::from_millis(200), false, false, Lang::En);
        app.replay_mut().unwrap().next_advance_at = Instant::now() - Duration::from_millis(1);

        app.on_tick();
        assert_eq!(app.replay().unwrap().position, 1);
        assert!(app.placement.is_some());
        assert!(app.cpu.is_none());

        app.placement.as_mut().unwrap().started = Instant::now() - PLACEMENT_ANIM;
        app.on_tick();
        assert!(app.placement.is_none());
        assert_eq!(app.replay().unwrap().position, 1);
        app.on_tick();
        assert_eq!(app.replay().unwrap().position, 1);

        app.replay_mut().unwrap().next_advance_at = Instant::now() - Duration::from_millis(1);
        app.on_tick();
        assert_eq!(app.replay().unwrap().position, 2);
        assert!(app.cpu.is_none());
    }

    #[test]
    fn replay_interval_is_clamped_to_placement_animation() {
        let mut app = App::new_replay(complete_record(), Duration::from_millis(1), true, false, Lang::En);
        assert_eq!(app.replay().unwrap().interval, PLACEMENT_ANIM);
        app.on_key(key(KeyCode::Char('+')));
        assert_eq!(app.replay().unwrap().interval, PLACEMENT_ANIM);
        app.on_key(key(KeyCode::Char('-')));
        assert!(app.replay().unwrap().interval > PLACEMENT_ANIM);
    }

    #[test]
    fn replay_end_distinguishes_winner_and_unfinished_record() {
        let mut complete = App::new_replay(complete_record(), Duration::from_millis(1_500), true, false, Lang::En);
        complete.on_key(key(KeyCode::End));
        assert_eq!(complete.screen, Screen::GameOver);
        assert_eq!(complete.message, "Alice wins");

        let mut unfinished = App::new_replay(unfinished_record(), Duration::from_millis(1_500), true, false, Lang::En);
        unfinished.on_key(key(KeyCode::End));
        assert_eq!(unfinished.screen, Screen::GameOver);
        assert_eq!(unfinished.message, "End of record");
        assert_eq!(unfinished.game.outcome(), None);
    }

    #[test]
    fn exit_on_end_only_quits_after_a_finished_record() {
        let mut complete = App::new_replay(complete_record(), Duration::from_millis(1_500), true, true, Lang::En);
        complete.on_key(key(KeyCode::End));
        complete.game_over_at = Some(Instant::now() - Duration::from_secs(3));
        complete.on_tick();
        assert!(complete.should_quit);

        let mut unfinished = App::new_replay(unfinished_record(), Duration::from_millis(1_500), true, true, Lang::En);
        unfinished.on_key(key(KeyCode::End));
        unfinished.game_over_at = Some(Instant::now() - Duration::from_secs(3));
        unfinished.on_tick();
        assert!(!unfinished.should_quit);
    }

    #[test]
    fn t_leaves_replay_for_title_from_midway_and_result_then_enter_starts_a_game() {
        for to_result in [false, true] {
            let record = Record {
                settings: Settings {
                    rule: Rule::T1,
                    ..Settings::default()
                },
                ..unfinished_record()
            };
            let mut app = App::new_replay(record, Duration::from_millis(1_500), false, true, Lang::En);
            app.on_key(key(KeyCode::Right));
            if to_result {
                app.on_key(key(KeyCode::End));
                assert_eq!(app.screen, Screen::GameOver);
            } else {
                assert!(app.placement.is_some());
            }

            app.on_key(key(KeyCode::Char('t')));
            assert!(!app.should_quit);
            assert!(app.replay().is_none(), "to_result={to_result}: still in replay mode");
            assert!(matches!(app.mode, Mode::Normal));
            assert_eq!(app.screen, Screen::Title);
            assert!(app.placement.is_none());
            assert!(app.cpu.is_none());
            assert!(app.particles.is_empty());
            assert!(app.game_over_at.is_none());
            assert!(app.log.is_empty());
            assert!(app.game.history.is_empty());
            assert_eq!(app.first, Side::Human);
            assert_eq!(app.settings, Settings::default());
            assert_eq!(app.game.settings, Settings::default());
            // 終了時に抜ける設定のリプレイでも，タイトルでは時間が経っても終わらない．
            app.on_tick();
            assert!(!app.should_quit);

            app.on_key(key(KeyCode::Enter));
            assert_eq!(app.screen, Screen::Playing);
            assert!(matches!(app.mode, Mode::Normal));
            assert!(app.human_can_act());
            assert_eq!(app.side_name(Side::Human), Side::Human.label(Lang::En));
            app.on_key(key(KeyCode::Enter));
            assert_eq!(app.game.board[4], Some(Mark::X));
        }
    }

    #[test]
    fn esc_and_q_still_quit_replay() {
        for code in [KeyCode::Esc, KeyCode::Char('q')] {
            for to_result in [false, true] {
                let mut app = App::new_replay(complete_record(), Duration::from_millis(1_500), true, false, Lang::En);
                if to_result {
                    app.on_key(key(KeyCode::End));
                }
                app.on_key(key(code));
                assert!(app.should_quit, "{code:?} to_result={to_result}");
            }
        }
    }

    #[test]
    fn saving_with_s_writes_a_parseable_record() {
        let nonce = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("rs-ttt-app-test-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();

        let mut app = App::new();
        app.set_record_dir(&dir);
        app.start();
        app.on_key(key(KeyCode::Char('1')));
        app.on_key(key(KeyCode::Char('1')));
        app.on_key(key(KeyCode::Char('s')));

        let path = fs::read_dir(&dir).unwrap().next().unwrap().unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        assert!(!text.contains("human ="), "{text}");
        assert!(!text.contains("cpu ="), "{text}");
        let saved = parse(&text).unwrap();
        assert_eq!(saved.first, Side::Human);
        assert_eq!(saved.moves, vec![0]);
        assert_eq!(saved.names, [None, None]);

        let not_a_directory = dir.join("file");
        fs::write(&not_a_directory, "x").unwrap();
        app.set_record_dir(not_a_directory);
        app.on_key(key(KeyCode::Char('s')));
        assert!(app.message.contains("Failed to save"), "{}", app.message);

        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn normal_finish_updates_session_stats_once() {
        let mut app = App::new();
        app.start();
        app.game = complete_record().game_at(5).unwrap();
        app.finish_normal();
        app.finish_normal();
        assert_eq!(app.stats.wins, 1);
        assert_eq!(app.stats.losses, 0);
        assert_eq!(app.stats.draws, 0);
        assert!(matches!(app.game.outcome(), Some(Outcome::Win { side: Side::Human, .. })));
    }
}
