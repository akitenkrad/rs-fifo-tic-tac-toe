//! ターミナル画面の描画．

pub mod board_image;
pub mod result_image;
pub mod title_image;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};

use term_graphics::image_cache::{ImageRegions, place_image};

use crate::analysis::blunder_counts;
use crate::app::{App, EvaluationPanel, Hint, Placement, ResultTrail, Screen};
use crate::build_info;
use crate::game::{Capacity, Evaluation, Mark, Outcome, Side, cell_name};
use crate::i18n::{Lang, Msg};

type Rgb = (u8, u8, u8);

const BG: Rgb = (16, 16, 26);
const CELL_BG: Rgb = (35, 35, 57);
const CELL_EDGE: Rgb = (65, 65, 92);
const DIM: Rgb = (110, 110, 140);
const TEXT: Rgb = (222, 222, 236);
const ACCENT: Rgb = (120, 200, 255);
const X_COLOR: Rgb = (110, 220, 160);
const O_COLOR: Rgb = (245, 176, 65);
const DANGER: Rgb = (255, 88, 110);
const PURPLE: Rgb = (165, 150, 255);

pub const MIN_WIDTH: u16 = 80;
pub const MIN_HEIGHT: u16 = 24;

fn c(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

fn fg(rgb: Rgb) -> Style {
    Style::new().fg(c(rgb))
}

fn shade(rgb: Rgb, delta: i16) -> Rgb {
    let shift = |value: u8| (i16::from(value) + delta).clamp(0, 255) as u8;
    (shift(rgb.0), shift(rgb.1), shift(rgb.2))
}

fn mark_color(mark: Mark) -> Rgb {
    match mark {
        Mark::X => X_COLOR,
        Mark::O => O_COLOR,
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}

fn panel(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(DIM))
        .title(Span::styled(title, fg(TEXT).add_modifier(Modifier::BOLD)))
}

fn key(label: &str) -> Span<'static> {
    Span::styled(format!(" {label} "), Style::new().fg(c(BG)).bg(c(ACCENT)).add_modifier(Modifier::BOLD))
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(c(BG)).fg(c(TEXT))), area);
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        let message = app.lang.resize(MIN_WIDTH, MIN_HEIGHT, area.width, area.height);
        frame.render_widget(Paragraph::new(message).alignment(Alignment::Center), centered(area, area.width, 1));
        return;
    }
    let image_area = match app.screen {
        Screen::Title => draw_title(frame, app, area),
        Screen::About => {
            draw_about(frame, app, area);
            None
        }
        Screen::Playing | Screen::GameOver => draw_game(frame, app, area),
    };
    draw_particles(frame.buffer_mut(), app, area, image_area);
    if app.screen == Screen::GameOver {
        // 結果の枠は右の列全体に置き，盤面（画像）とは重ならない（`result_area` のテストを参照）．
        draw_result(frame, app, result_area(area));
    }
}

/// 対局画面の 4 つの領域: 上の状況行，盤面の列，右の列，下のヘルプ．
fn game_areas(area: Rect) -> [Rect; 4] {
    let [status, middle, help] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1), Constraint::Length(4)]).areas(area);
    let [board, side] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(32)]).areas(middle);
    [status, board, side, help]
}

/// 終局の結果の枠の領域（右の列全体）．
fn result_area(area: Rect) -> Rect {
    let [_, _, side, _] = game_areas(area);
    side
}

/// 盤面の列の中で，盤面（35×15 セル）を置く領域．
fn board_cells_area(column: Rect) -> Rect {
    centered(
        Rect::new(column.x, column.y + 1, column.width, column.height.saturating_sub(1)),
        board_image::BOARD_COLUMNS,
        board_image::BOARD_ROWS,
    )
}

/// タイトル画面を描く．ロゴを画像で描いたときはその領域を返す．
fn draw_title(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let [top, logo, subtitle, menu, footer, bottom] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(5),
        Constraint::Length(2),
        Constraint::Length(14),
        Constraint::Length(2),
        Constraint::Fill(1),
    ])
    .areas(area);
    let _ = (top, bottom);
    let logo_image = draw_title_image(frame, app, logo);
    let logo_lines = [
        "FIFO",
        "╔╦╗ ╦ ╔═╗   ╔╦╗ ╔═╗ ╔═╗   ╔╦╗ ╔═╗ ╔═╗",
        " ║  ║ ║      ║  ╠═╣ ║      ║  ║ ║ ║╣ ",
        " ╩  ╩ ╚═╝    ╩  ╩ ╩ ╚═╝    ╩  ╚═╝ ╚═╝",
        "",
    ];
    if logo_image.is_none() {
        frame.render_widget(
            Paragraph::new(
                logo_lines
                    .map(|line| Line::styled(line, fg(ACCENT).add_modifier(Modifier::BOLD)))
                    .to_vec(),
            )
            .alignment(Alignment::Center),
            logo,
        );
    }
    frame.render_widget(
        Paragraph::new(vec![
            Line::styled(
                match app.lang {
                    Lang::En => "FIFO TIC-TAC-TOE",
                    Lang::Ja => "FIFO 三目並べ",
                },
                fg(TEXT).add_modifier(Modifier::BOLD),
            ),
            Line::styled(Msg::TitleSubtitle.text(app.lang), fg(DIM)),
        ])
        .alignment(Alignment::Center),
        subtitle,
    );
    let row = |button: &str, label: &str, value: &str| {
        const LABEL_WIDTH: usize = 20;
        let padding = " ".repeat(LABEL_WIDTH.saturating_sub(Line::raw(label).width()));
        Line::from(vec![
            Span::raw("  "),
            key(button),
            Span::styled(format!("  {label}{padding}  "), fg(DIM)),
            Span::styled(value.to_string(), fg(TEXT).add_modifier(Modifier::BOLD)),
        ])
    };
    let lines = vec![
        row("Enter", Msg::StartGame.text(app.lang), ""),
        row("r", Msg::Rule.text(app.lang), &app.settings.rule.to_string().to_uppercase()),
        row("x", Msg::CapacityX.text(app.lang), capacity_label(app.settings.kx)),
        row("o", Msg::CapacityO.text(app.lang), capacity_label(app.settings.ko)),
        row("d", Msg::Difficulty.text(app.lang), app.difficulty.label(app.lang)),
        row("f", Msg::First.text(app.lang), app.first.label(app.lang)),
        row("l", Msg::Language.text(app.lang), app.lang.label()),
        Line::styled(format!("  {}", app.lang.rule_explanation(app.settings.rule)), fg(DIM)),
        Line::from(vec![
            Span::raw("  "),
            key("q"),
            Span::styled(format!("  {:20}  ", Msg::Quit.text(app.lang)), fg(DIM)),
            key("a"),
            Span::styled(format!("  {}", Msg::About.text(app.lang)), fg(DIM)),
        ]),
    ];
    frame.render_widget(
        Paragraph::new(lines).block(panel(Msg::Settings.text(app.lang)).padding(ratatui::widgets::Padding::vertical(1))),
        centered(menu, 64, 13),
    );
    frame.render_widget(
        Paragraph::new(Span::styled(Msg::StartPrompt.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
        footer,
    );
    frame.render_widget(
        Paragraph::new(Span::styled(build_info::short_version(), fg(DIM))).alignment(Alignment::Right),
        Rect::new(area.x, area.bottom().saturating_sub(1), area.width.saturating_sub(1), 1),
    );
    logo_image
}

/// タイトルロゴの領域（文字のロゴの領域 `logo` の 5 行．画像は «FIFO» に 2 行，«TIC TAC TOE» に 3 行を使う）．
/// 入りきらないときは `None`．
fn title_logo_area(logo: Rect) -> Option<Rect> {
    if logo.width < title_image::LOGO_COLUMNS || logo.height < title_image::LOGO_ROWS {
        return None;
    }
    Some(Rect::new(
        logo.x + (logo.width - title_image::LOGO_COLUMNS) / 2,
        logo.y,
        title_image::LOGO_COLUMNS,
        title_image::LOGO_ROWS,
    ))
}

/// タイトルロゴを画像で置く．画像を使えないときやロゴの領域が無いときは何もせず `None` を返す（文字のロゴで描く）．
fn draw_title_image(frame: &mut Frame, app: &App, logo: Rect) -> Option<Rect> {
    if app.graphics.mode == crate::graphics::GraphicsMode::Off || app.graphics.cell_pixels.is_none() {
        return None;
    }
    let rect = title_logo_area(logo)?;
    let mut cache = app.title_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, rect.width, rect.height)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

fn draw_about(frame: &mut Frame, app: &App, area: Rect) {
    let heading = |message: Msg| Line::styled(message.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD));
    let text = |message: Msg| Line::styled(format!("  {}", message.text(app.lang)), fg(TEXT));
    let lines = vec![
        text(Msg::AboutDescription),
        Line::raw(""),
        heading(Msg::AboutRules),
        text(Msg::AboutRuleSteps),
        Line::raw(""),
        heading(Msg::AboutTiming),
        text(Msg::AboutT1),
        text(Msg::AboutT2),
        text(Msg::AboutT3),
        Line::raw(""),
        heading(Msg::AboutControls),
        text(Msg::AboutControlMove),
        text(Msg::AboutControlAssist),
        text(Msg::AboutControlSession),
        text(Msg::AboutControlTitle),
        Line::raw(""),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutVersion.text(app.lang)), fg(DIM)),
            Span::styled(build_info::short_version(), fg(TEXT)),
        ]),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutRepository.text(app.lang)), fg(DIM)),
            Span::styled(env!("CARGO_PKG_REPOSITORY"), fg(TEXT)),
        ]),
    ];
    let block = panel(Msg::About.text(app.lang));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [content, footer] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), content);
    frame.render_widget(
        Paragraph::new(Span::styled(Msg::AboutBack.text(app.lang), fg(ACCENT))).alignment(Alignment::Center),
        footer,
    );
}

/// 対局画面を描く．盤面を画像で描いたときはその領域を返す．
fn draw_game(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let [status, board, side, help] = game_areas(area);
    draw_status(frame, app, status);
    let image_area = draw_board(frame, app, board);
    // 終局中は右の列全体を結果の枠にする（`draw_result`）ので，Status・Session score・Move log は出さない．
    if app.screen != Screen::GameOver {
        draw_side(frame, app, side);
    }
    draw_help(frame, app, help);
    image_area
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![Span::styled(
        match app.lang {
            Lang::En => " FIFO TIC-TAC-TOE ",
            Lang::Ja => " FIFO 三目並べ ",
        },
        Style::new().fg(c(BG)).bg(c(ACCENT)).add_modifier(Modifier::BOLD),
    )];
    if let Some(replay) = app.replay() {
        let state = if replay.position == replay.record.moves.len() {
            Msg::Finished
        } else if replay.paused {
            Msg::Paused
        } else {
            Msg::Playing
        };
        spans.extend([
            Span::styled(format!("  {}", state.text(app.lang)), fg(ACCENT).add_modifier(Modifier::BOLD)),
            Span::styled(
                format!("  {} ", app.lang.replay_progress(replay.position, replay.record.moves.len())),
                fg(TEXT),
            ),
            Span::styled(format!(" {} ", Msg::Speed.text(app.lang)), fg(DIM)),
            Span::styled(format!("{}ms", replay.interval.as_millis()), fg(TEXT)),
        ]);
    } else {
        let mark = app.game.mark_for(app.game.to_move);
        spans.extend([
            Span::styled(
                format!("  {}", app.lang.turn(app.side_name(app.game.to_move), mark_label(mark))),
                fg(mark_color(mark)).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {} ", Msg::Difficulty.text(app.lang)), fg(DIM)),
            Span::styled(app.difficulty.label(app.lang), fg(TEXT)),
            Span::styled(format!("  {}", app.lang.moves_count(app.game.history.len())), fg(TEXT)),
        ]);
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).block(panel("")), area);
}

/// 盤面を描く．画像で描いたときはその領域を返す．
fn draw_board(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let panel = app.evaluation_panel();
    let title = match panel {
        EvaluationPanel::Hidden => Msg::Board.text(app.lang).to_string(),
        EvaluationPanel::Solving => format!("{} — {}", Msg::BoardEvaluation.text(app.lang), Msg::Solving.text(app.lang)),
        EvaluationPanel::Ready(_) => Msg::BoardEvaluation.text(app.lang).to_string(),
        EvaluationPanel::Failed => format!("{} — !", Msg::BoardEvaluation.text(app.lang)),
    };
    frame.render_widget(
        Paragraph::new(Span::styled(title, fg(TEXT).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
        Rect::new(area.x, area.y, area.width, 1),
    );
    let board = board_cells_area(area);
    if draw_board_image(frame, app, board) {
        if let EvaluationPanel::Ready(_) = panel
            && board.bottom() < area.bottom()
        {
            frame.render_widget(
                Paragraph::new(evaluation_legend(app.lang)).alignment(Alignment::Center),
                Rect::new(area.x, board.bottom(), area.width, 1),
            );
        }
        return Some(board);
    }
    let evaluations = match panel {
        EvaluationPanel::Ready(evaluations) => Some(evaluations),
        _ => None,
    };
    let winning = match app.game.outcome() {
        Some(Outcome::Win { line, .. }) => Some(line),
        _ => None,
    };
    for cell in 0..9 {
        let col = cell % 3;
        let row = cell / 3;
        let rect = Rect::new(board.x + col as u16 * 12, board.y + row as u16 * 5, 11, 5);
        draw_cell(frame.buffer_mut(), app, cell, rect, evaluations.as_ref(), winning);
    }
    None
}

/// 盤面を画像で置く．画像を使えないときは何もせず `false` を返す（文字の受け皿で描く）．
fn draw_board_image(frame: &mut Frame, app: &App, board: Rect) -> bool {
    if app.graphics.mode == crate::graphics::GraphicsMode::Off
        || app.graphics.cell_pixels.is_none()
        || board.width < board_image::BOARD_COLUMNS
        || board.height < board_image::BOARD_ROWS
    {
        return false;
    }
    let scene = board_image::BoardScene::from_app(app);
    let mut cache = app.board_images.borrow_mut();
    let Some(protocol) = cache.protocol(&app.graphics, &scene) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, board);
    true
}

/// 画像の盤面の下に出す評価の凡例（輪の色と数字の読み方）．
fn evaluation_legend(lang: Lang) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{} n", Msg::EvalWin.text(lang)), fg(X_COLOR).add_modifier(Modifier::BOLD)),
        Span::styled(" / ", fg(DIM)),
        Span::styled(Msg::EvalDraw.text(lang), fg(PURPLE).add_modifier(Modifier::BOLD)),
        Span::styled(" / ", fg(DIM)),
        Span::styled(format!("{} n", Msg::EvalLoss.text(lang)), fg(DANGER).add_modifier(Modifier::BOLD)),
        Span::styled(format!("  {}", Msg::EvalLegendMoves.text(lang)), fg(DIM)),
    ])
}

/// マスの枠を決める条件．
struct CellFlags {
    selected: bool,
    hinted: bool,
    winning: bool,
}

fn cell_flags(app: &App, cell: usize, winning: Option<[usize; 3]>) -> CellFlags {
    CellFlags {
        selected: app.cursor == cell && (app.human_can_act() || app.cpu.as_ref().is_some_and(|turn| turn.showing)),
        hinted: matches!(&app.hint, Hint::Moves { cells, .. } if cells.contains(&cell)),
        winning: winning.is_some_and(|line| line.contains(&cell)),
    }
}

/// 次に消えるマーク（いちばん古く，置ける数が上限に達している側）か．
fn is_oldest(app: &App, cell: usize, mark: Mark) -> bool {
    app.screen == Screen::Playing && app.game.outcome().is_none() && app.game.oldest(mark) == Some(cell) && at_capacity(&app.game, mark)
}

/// `cell` で消えていくマークのアニメーション．
fn vanishing_placement(app: &App, cell: usize) -> Option<&Placement> {
    app.placement
        .as_ref()
        .filter(|placement| app.screen == Screen::Playing && placement.vanished == Some(cell))
}

fn draw_cell(buffer: &mut Buffer, app: &App, cell: usize, area: Rect, evaluations: Option<&[Option<Evaluation>; 9]>, winning: Option<[usize; 3]>) {
    let flags = cell_flags(app, cell, winning);
    let edge = if flags.winning {
        DANGER
    } else if flags.hinted {
        X_COLOR
    } else if flags.selected {
        ACCENT
    } else {
        CELL_EDGE
    };
    for dy in 0..area.height {
        for dx in 0..area.width {
            let border = dy == 0 || dy + 1 == area.height || dx == 0 || dx + 1 == area.width;
            let color = if border {
                if dx == 0 || dy == 0 { shade(edge, 24) } else { shade(edge, -32) }
            } else {
                CELL_BG
            };
            buffer[(area.x + dx, area.y + dy)].set_char(' ').set_bg(c(color));
        }
    }

    if let Some(mark) = app.game.board[cell] {
        let progress = app
            .placement
            .as_ref()
            .filter(|placement| placement.cell == cell)
            .map_or(1.0, Placement::progress);
        let oldest = is_oldest(app, cell, mark);
        draw_mark(buffer, area, mark, progress, oldest);
        if oldest {
            buffer.set_string(area.right().saturating_sub(2), area.y, "−", fg(DANGER).add_modifier(Modifier::BOLD));
        }
    } else if let Some(placement) = vanishing_placement(app, cell) {
        draw_mark(buffer, area, placement.mark, 1.0 - placement.progress(), true);
        buffer.set_string(area.right().saturating_sub(2), area.y, "−", fg(DANGER).add_modifier(Modifier::BOLD));
    } else if let Some(evaluation) = evaluations.and_then(|items| items[cell]) {
        let (label, color) = evaluation_label(evaluation, app.lang);
        let label_width = Line::raw(&label).width() as u16;
        let x = area.x + area.width.saturating_sub(label_width) / 2;
        buffer.set_string(x, area.y + 2, label, fg(color).add_modifier(Modifier::BOLD));
    } else {
        let label = format!("{}", cell + 1);
        buffer.set_string(area.x + 5, area.y + 2, label, fg(DIM));
    }
}

fn draw_mark(buffer: &mut Buffer, area: Rect, mark: Mark, progress: f32, dimmed: bool) {
    let color = if dimmed { shade(mark_color(mark), -85) } else { mark_color(mark) };
    for dy in 0..3u16 {
        if f32::from(dy + 1) / 3.0 > progress {
            continue;
        }
        for dx in 0..9u16 {
            let group = dx / 3;
            let filled = match mark {
                Mark::X => group == dy || group + dy == 2,
                Mark::O => dy == 0 || dy == 2 || group == 0 || group == 2,
            };
            if filled {
                let tint = if dx % 3 == 0 {
                    shade(color, 38)
                } else if dx % 3 == 2 {
                    shade(color, -38)
                } else {
                    color
                };
                buffer[(area.x + 1 + dx, area.y + 1 + dy)].set_char(' ').set_bg(c(tint));
            }
        }
    }
}

fn evaluation_label(evaluation: Evaluation, lang: Lang) -> (String, Rgb) {
    match evaluation {
        Evaluation::Win(turns) => (lang.evaluation(Msg::EvalWin, turns), X_COLOR),
        Evaluation::Draw => (Msg::EvalDraw.text(lang).into(), PURPLE),
        Evaluation::Loss(turns) => (lang.evaluation(Msg::EvalLoss, turns), DANGER),
    }
}

fn draw_side(frame: &mut Frame, app: &App, area: Rect) {
    if app.replay().is_some() {
        let [queues, log] = Layout::vertical([Constraint::Length(6), Constraint::Fill(1)]).areas(area);
        draw_queue_status(frame, app, queues);
        draw_move_log(frame, app, log);
        return;
    }

    let [info, stats, log] = Layout::vertical([Constraint::Length(10), Constraint::Length(4), Constraint::Fill(1)]).areas(area);
    let human_mark = app.human_mark();
    let hint = match &app.hint {
        Hint::None => format!("h: {}", Msg::Hint.text(app.lang)),
        Hint::Solving => Msg::Solving.text(app.lang).into(),
        Hint::Moves { evaluation, .. } => match evaluation {
            Evaluation::Win(_) => Msg::HighlightWinning.text(app.lang).into(),
            Evaluation::Draw => Msg::OnlyDraw.text(app.lang).into(),
            Evaluation::Loss(_) => Msg::CannotAvoidLoss.text(app.lang).into(),
        },
    };
    let info_lines = vec![
        Line::styled(format!(" {}", settings_status(app)), fg(TEXT)),
        Line::from(vec![
            Span::styled(format!(" {} ", app.side_name(Side::Human)), fg(DIM)),
            Span::styled(mark_label(human_mark), fg(mark_color(human_mark))),
        ]),
        Line::from(vec![
            Span::styled(format!(" {} ", app.side_name(Side::Cpu)), fg(DIM)),
            Span::styled(mark_label(app.game.mark_for(Side::Cpu)), fg(mark_color(app.game.mark_for(Side::Cpu)))),
        ]),
        Line::from(vec![
            Span::styled(format!(" {} ", Msg::Difficulty.text(app.lang)), fg(DIM)),
            Span::styled(app.difficulty.label(app.lang), fg(TEXT)),
        ]),
        Line::styled(format!(" X: {}", queue_label(&app.game, Mark::X)), fg(X_COLOR)),
        Line::styled(format!(" O: {}", queue_label(&app.game, Mark::O)), fg(O_COLOR)),
        Line::styled(format!(" {}", vanish_legend(app.lang)), fg(DANGER)),
        Line::styled(format!(" {hint}"), fg(ACCENT)),
    ];
    frame.render_widget(Paragraph::new(info_lines).block(panel(Msg::Status.text(app.lang))), info);

    let stats_line = app.lang.stats(app.stats.wins, app.stats.losses, app.stats.draws);
    frame.render_widget(
        Paragraph::new(vec![Line::raw(""), Line::styled(stats_line, fg(TEXT).add_modifier(Modifier::BOLD))])
            .block(panel(Msg::SessionScore.text(app.lang))),
        stats,
    );

    draw_move_log(frame, app, log);
}

fn draw_queue_status(frame: &mut Frame, app: &App, area: Rect) {
    let lines = vec![
        Line::styled(format!(" {}", settings_status(app)), fg(TEXT)),
        Line::from(vec![
            Span::styled(format!(" {} X  ", app.side_name(app.game.side_for(Mark::X))), fg(DIM)),
            Span::styled(queue_label(&app.game, Mark::X), fg(X_COLOR)),
        ]),
        Line::from(vec![
            Span::styled(format!(" {} O  ", app.side_name(app.game.side_for(Mark::O))), fg(DIM)),
            Span::styled(queue_label(&app.game, Mark::O), fg(O_COLOR)),
        ]),
        Line::styled(format!(" {}", vanish_legend(app.lang)), fg(DANGER)),
    ];
    frame.render_widget(Paragraph::new(lines).block(panel(Msg::Status.text(app.lang))), area);
}

fn settings_status(app: &App) -> String {
    let settings = app.game.settings;
    let rule = settings.rule.to_string().to_uppercase();
    match app.lang {
        Lang::En => format!(
            "Rule {rule}  X keeps {}  O keeps {}",
            capacity_label(settings.kx),
            capacity_label(settings.ko)
        ),
        Lang::Ja => format!("{rule}　X {} 手　O {} 手", capacity_label(settings.kx), capacity_label(settings.ko)),
    }
}

fn vanish_legend(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "− Next to vanish",
        Lang::Ja => "− 次に消える手",
    }
}

fn draw_move_log(frame: &mut Frame, app: &App, area: Rect) {
    let rows = area.height.saturating_sub(2) as usize;
    let start = app.log.len().saturating_sub(rows);
    let lines = app.log[start..]
        .iter()
        .enumerate()
        .map(|(offset, &(side, mark, cell, vanished))| {
            let vanished = vanished.map_or_else(String::new, |cell| format!(" (−{})", cell + 1));
            Line::from(vec![
                Span::styled(format!(" {:>2}. ", start + offset + 1), fg(DIM)),
                Span::styled(format!("{} ", app.side_name(side)), fg(mark_color(mark))),
                Span::styled(format!("{} {}{vanished}", mark_label(mark), cell_name(cell)), fg(TEXT)),
            ])
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines).block(panel(Msg::MoveLog.text(app.lang))), area);
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let (items, split): (&[(&str, &str)], usize) = if app.replay().is_some() {
        (
            &[
                ("Space", Msg::PlayPause.text(app.lang)),
                ("←→", Msg::PreviousNext.text(app.lang)),
                ("g/G", Msg::BeginningEnd.text(app.lang)),
                ("+/-", Msg::Speed.text(app.lang)),
                ("e", Msg::Evaluation.text(app.lang)),
                ("t", Msg::Title.text(app.lang)),
                ("q", Msg::Quit.text(app.lang)),
            ],
            3,
        )
    } else if app.screen == Screen::GameOver {
        (
            &[
                ("Enter", Msg::NewGame.text(app.lang)),
                ("s", Msg::Save.text(app.lang)),
                ("t", Msg::Title.text(app.lang)),
                ("q", Msg::Quit.text(app.lang)),
            ],
            4,
        )
    } else {
        (
            &[
                (Msg::ArrowKeys.text(app.lang), Msg::Select.text(app.lang)),
                ("Enter", Msg::Place.text(app.lang)),
                ("h", Msg::Hint.text(app.lang)),
                ("e", Msg::Evaluation.text(app.lang)),
                ("s", Msg::Save.text(app.lang)),
                ("n", Msg::New.text(app.lang)),
                ("t", Msg::Title.text(app.lang)),
                ("q", Msg::Quit.text(app.lang)),
            ],
            4,
        )
    };
    let help_line = |row: &[(&str, &str)]| {
        let mut spans = Vec::new();
        for (button, description) in row {
            spans.push(key(button));
            spans.push(Span::styled(format!(" {description} "), fg(DIM)));
        }
        Line::from(spans)
    };
    let mut lines = vec![help_line(&items[..split])];
    if split < items.len() {
        lines.push(help_line(&items[split..]));
    }
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(panel("")), area);
}

/// 終局のパーティクルを描く．盤面の画像を置いた領域（`image_area`）には書かない．
fn draw_particles(buffer: &mut Buffer, app: &App, area: Rect, image_area: Option<Rect>) {
    let images = ImageRegions::from(image_area);
    for particle in &app.particles {
        if !(0.0..1.0).contains(&particle.x) || !(0.0..1.0).contains(&particle.y) {
            continue;
        }
        let x = area.x + (particle.x * f32::from(area.width)) as u16;
        let y = area.y + (particle.y * f32::from(area.height)) as u16;
        if x < area.right() && y < area.bottom() && buffer[(x, y)].symbol() == " " {
            images.set_char(buffer, ratatui::layout::Position::new(x, y), particle.glyph, fg(particle.color));
        }
    }
}

/// 結果の枠の中の配置（`result_layout` を参照）．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResultLayout {
    headline: Rect,
    /// 最終盤面の縮図（画像のときだけ使う）．
    mini: Rect,
    /// 手数・戦績・規則のカード（画像のとき）．
    card: Rect,
    /// 手数・戦績・規則のカード（画像を使わないとき．縮図が無いので左に寄せる）．
    text_card: Rect,
    band: Rect,
    legend: Rect,
    blunders: Rect,
    keys: Rect,
}

/// 結果の枠（`rect`）の中の配置．上から見出し，縮図とカード，帯（2 行），凡例，悪手の数，キー．
/// 80×24 では右の列の高さは 17 行（枠の内側は 15 行）で，ちょうど収まる．
fn result_layout(rect: Rect) -> ResultLayout {
    let inner = Rect::new(rect.x + 1, rect.y + 1, rect.width.saturating_sub(2), rect.height.saturating_sub(2));
    let row = |offset: u16, height: u16| {
        let y = (inner.y + offset).min(inner.bottom());
        Rect::new(inner.x, y, inner.width, height.min(inner.bottom().saturating_sub(y)))
    };
    let mini_row = row(2, result_image::MINI_ROWS);
    let mini = Rect::new(
        mini_row.x + 1,
        mini_row.y,
        result_image::MINI_COLUMNS.min(mini_row.width.saturating_sub(1)),
        mini_row.height,
    );
    let card_x = mini.right() + 2;
    let card = Rect::new(card_x, mini_row.y, inner.right().saturating_sub(card_x), mini_row.height);
    let text_card = Rect::new(inner.x + 1, mini_row.y, inner.width.saturating_sub(1), mini_row.height);
    ResultLayout {
        headline: row(0, 1),
        mini,
        card,
        text_card,
        band: row(8, result_image::BAND_ROWS),
        legend: row(10, 1),
        blunders: row(11, 1),
        keys: row(13, 2),
    }
}

/// 結果画面に画像を使うか．
fn result_images_enabled(app: &App) -> bool {
    app.graphics.mode != crate::graphics::GraphicsMode::Off && app.graphics.cell_pixels.is_some()
}

fn draw_result(frame: &mut Frame, app: &App, rect: Rect) {
    let color = match app.game.outcome() {
        Some(Outcome::Win { side, .. }) => mark_color(app.game.mark_for(side)),
        Some(Outcome::Draw) => PURPLE,
        None => ACCENT,
    };
    let pulse = if (app.frame / 8).is_multiple_of(2) { color } else { shade(color, -70) };
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Block::bordered()
            .border_type(BorderType::Double)
            .border_style(fg(pulse))
            .style(Style::new().bg(c(BG))),
        rect,
    );
    let layout = result_layout(rect);
    frame.render_widget(
        Paragraph::new(Line::styled(app.message.clone(), fg(color).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
        layout.headline,
    );

    let mini = draw_result_mini(frame, app, layout.mini);
    let card = if mini { layout.card } else { layout.text_card };
    frame.render_widget(Paragraph::new(result_card(app)), card);

    match app.result_trail() {
        ResultTrail::Solving => {
            frame.render_widget(
                Paragraph::new(Span::styled(Msg::Solving.text(app.lang), fg(ACCENT))).alignment(Alignment::Center),
                Rect::new(layout.band.x, layout.band.y, layout.band.width, layout.band.height.min(1)),
            );
        }
        ResultTrail::Failed => {}
        ResultTrail::Ready { points, perspective } => {
            let segments = result_image::band_segments(&points, perspective);
            if !draw_result_band(frame, app, layout.band, &segments) {
                frame.render_widget(Paragraph::new(text_band(&points, &segments, layout.band.width)), layout.band);
            }
            frame.render_widget(Paragraph::new(trail_legend(app.lang)).alignment(Alignment::Center), layout.legend);
            let (x, o) = blunder_counts(&points);
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(format!("{}  ", Msg::Blunders.text(app.lang)), fg(DIM)),
                    Span::styled(format!("X {x}"), fg(X_COLOR).add_modifier(Modifier::BOLD)),
                    Span::raw("  "),
                    Span::styled(format!("O {o}"), fg(O_COLOR).add_modifier(Modifier::BOLD)),
                ]))
                .alignment(Alignment::Center),
                layout.blunders,
            );
        }
    }

    let items: &[(&str, &str)] = if app.replay().is_some() {
        &[
            ("←", Msg::Back.text(app.lang)),
            ("t", Msg::Title.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    } else {
        &[("Enter", Msg::NewGame.text(app.lang)), ("t", Msg::Title.text(app.lang))]
    };
    let keys = result_key_lines(items, layout.keys.width);
    frame.render_widget(Paragraph::new(keys).alignment(Alignment::Center), layout.keys);
}

/// 結果の枠のキーの案内．1 行に入りきらないとき（日本語の 80×24 など）は，入るだけ前の行に詰めて
/// 次の行へ折り返し，文言を切らない．
fn result_key_lines(items: &[(&str, &str)], width: u16) -> Vec<Line<'static>> {
    const GAP: &str = "   ";
    let line_of = |row: &[(&str, &str)]| {
        let mut spans = Vec::new();
        for (index, (button, description)) in row.iter().enumerate() {
            spans.push(key(button));
            let gap = if index + 1 < row.len() { GAP } else { "" };
            spans.push(Span::styled(format!(" {description}{gap}"), fg(DIM)));
        }
        Line::from(spans)
    };
    let width = usize::from(width);
    let mut lines = Vec::new();
    let mut start = 0;
    while start < items.len() {
        let mut end = start + 1;
        while end < items.len() && line_of(&items[start..=end]).width() <= width {
            end += 1;
        }
        lines.push(line_of(&items[start..end]));
        start = end;
    }
    lines
}

/// 結果のカード: 手数，セッション戦績（通常の対局だけ），規則と残せる数．
fn result_card(app: &App) -> Vec<Line<'static>> {
    let settings = app.game.settings;
    let mut lines = vec![Line::styled(
        app.lang.moves_count(app.game.history.len()),
        fg(TEXT).add_modifier(Modifier::BOLD),
    )];
    if app.replay().is_none() {
        lines.push(Line::styled(Msg::SessionScore.text(app.lang), fg(DIM)));
        lines.push(Line::styled(
            app.lang.compact_stats(app.stats.wins, app.stats.losses, app.stats.draws),
            fg(TEXT),
        ));
    }
    lines.push(Line::from(vec![
        Span::styled(format!("{}  ", settings.rule.to_string().to_uppercase()), fg(TEXT)),
        Span::styled(format!("X{}", capacity_label(settings.kx)), fg(X_COLOR)),
        Span::raw(" "),
        Span::styled(format!("O{}", capacity_label(settings.ko)), fg(O_COLOR)),
    ]));
    lines
}

/// 最終盤面の縮図を画像で置く．画像を使えないときは何もせず `false` を返す（縮図は出さない）．
fn draw_result_mini(frame: &mut Frame, app: &App, rect: Rect) -> bool {
    if !result_images_enabled(app) || rect.width < result_image::MINI_COLUMNS || rect.height < result_image::MINI_ROWS {
        return false;
    }
    let scene = board_image::BoardScene::final_position(&app.game);
    let mut cache = app.result_images.borrow_mut();
    let Some(protocol) = cache.mini_protocol(&app.graphics, &scene, rect.width, rect.height) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, rect);
    true
}

/// 評価の推移の帯を画像で置く．画像を使えないときは何もせず `false` を返す（文字の帯で描く）．
fn draw_result_band(frame: &mut Frame, app: &App, rect: Rect, segments: &[result_image::BandSegment]) -> bool {
    let Some(cell_pixels) = app.graphics.cell_pixels else {
        return false;
    };
    if !result_images_enabled(app) || rect.width < 2 || rect.height < result_image::BAND_ROWS || segments.is_empty() {
        return false;
    }
    let window = result_image::band_window(segments.len(), rect.width, cell_pixels);
    let image_rect = Rect::new(rect.right() - window.columns, rect.y, window.columns, result_image::BAND_ROWS);
    let mut cache = app.result_images.borrow_mut();
    let Some(protocol) = cache.band_protocol(&app.graphics, &segments[window.start..], image_rect.width, image_rect.height) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, image_rect);
    if window.ellipsis {
        frame.render_widget(Paragraph::new(Span::styled("…", fg(DIM))), Rect::new(rect.x, rect.bottom() - 1, 1, 1));
    }
    true
}

/// 画像を使わないときの帯: 1 手 1 字の色付き «■»（悪手は «▲»）．折り返さず，入りきらない分は前を省いて «…» を付ける．
fn text_band(points: &[crate::analysis::TrailPoint], segments: &[result_image::BandSegment], width: u16) -> Line<'static> {
    let width = usize::from(width);
    let (ellipsis, start) = if points.len() > width {
        (true, points.len() - width.saturating_sub(1))
    } else {
        (false, 0)
    };
    let mut spans = Vec::with_capacity(points.len() - start + 1);
    if ellipsis {
        spans.push(Span::styled("…", fg(DIM)));
    }
    for (point, segment) in points[start..].iter().zip(&segments[start..]) {
        spans.push(Span::styled(if point.blunder { "▲" } else { "■" }, fg(segment.color)));
    }
    Line::from(spans)
}

/// 帯の凡例（色は有利な側のマークの色．悪手は指した側の色の三角）．
fn trail_legend(lang: Lang) -> Line<'static> {
    Line::from(vec![
        Span::styled("■", fg(X_COLOR)),
        Span::styled(format!("{} ", lang.side_wins_short("X")), fg(DIM)),
        Span::styled("■", fg(PURPLE)),
        Span::styled(format!("{} ", Msg::EvalDraw.text(lang)), fg(DIM)),
        Span::styled("■", fg(O_COLOR)),
        Span::styled(format!("{} ", lang.side_wins_short("O")), fg(DIM)),
        Span::styled("▲", fg(TEXT)),
        Span::styled(Msg::Blunder.text(lang), fg(DIM)),
    ])
}

fn mark_label(mark: Mark) -> &'static str {
    match mark {
        Mark::X => "X",
        Mark::O => "O",
    }
}

fn capacity_label(capacity: Capacity) -> &'static str {
    match capacity {
        Capacity::Finite(1) => "1",
        Capacity::Finite(2) => "2",
        Capacity::Finite(3) => "3",
        Capacity::Finite(4) => "4",
        Capacity::Finite(_) => "?",
        Capacity::Infinite => "∞",
    }
}

fn at_capacity(game: &crate::game::Game, mark: Mark) -> bool {
    match game.settings.cap(mark) {
        Capacity::Finite(limit) => game.queue(mark).len() == usize::from(limit),
        Capacity::Infinite => false,
    }
}

fn queue_label(game: &crate::game::Game, mark: Mark) -> String {
    let queue = game.queue(mark);
    if queue.is_empty() {
        return "—".into();
    }
    queue.iter().map(|cell| (cell + 1).to_string()).collect::<Vec<_>>().join(" → ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::{App, Screen};
    use crate::game::{Capacity, Evaluation, Game, Rule, Settings, Side};
    use crate::i18n::{Lang, Msg};
    use crate::record::Record;
    use ratatui::crossterm::event::{KeyCode, KeyEvent};
    use ratatui::{Terminal, backend::TestBackend};
    use std::time::Duration;

    fn render(app: &App, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        let buffer = terminal.backend().buffer();
        let mut output = String::new();
        for y in 0..height {
            let mut skip = 0;
            for x in 0..width {
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                let symbol = buffer[(x, y)].symbol();
                output.push_str(symbol);
                skip = symbol
                    .chars()
                    .map(|character| {
                        if !character.is_ascii() && character as u32 >= 0x1100 && character as u32 > 0x2fff {
                            2
                        } else {
                            1
                        }
                    })
                    .sum::<usize>()
                    .saturating_sub(1);
            }
            output.push('\n');
        }
        output
    }

    fn render_buffer(app: &App, width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal.backend().buffer().clone()
    }

    fn value_column(screen: &str, label: &str, value: &str) -> usize {
        let line = screen
            .lines()
            .find(|line| line.contains(label))
            .unwrap_or_else(|| panic!("missing settings label {label:?}: {screen}"));
        let value_start = line.rfind(value).unwrap_or_else(|| panic!("missing settings value {value:?}: {line}"));
        Line::raw(&line[..value_start]).width()
    }

    fn assert_within_width(screen: &str, width: u16) {
        for line in screen.lines() {
            assert!(Line::raw(line).width() <= usize::from(width), "line exceeds {width} columns: {line:?}");
        }
    }

    fn completed_app(first: Side, moves: &[usize], message: &str, lang: Lang) -> App {
        let mut app = App::with_lang(lang);
        app.first = first;
        app.game = Game::new(first);
        for &cell in moves {
            app.game.apply(cell).unwrap();
        }
        app.screen = Screen::GameOver;
        app.message = message.into();
        app
    }

    const FIFO_WINNING_MOVES: [usize; 13] = [1, 6, 4, 7, 8, 0, 2, 5, 6, 4, 3, 1, 0];

    fn fifo_winning_record() -> Record {
        Record {
            settings: Settings::default(),
            first: Side::Human,
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: FIFO_WINNING_MOVES.to_vec(),
        }
    }

    #[test]
    fn title_logo_subtitle_and_start_prompt_are_consistent() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::with_lang(lang);
            app.frame = 18;
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            let logo = screen.lines().take(6).collect::<Vec<_>>().join("\n");
            assert!(logo.contains("FIFO"), "logo did not contain FIFO: {screen}");
            assert!(screen.contains(Msg::StartPrompt.text(lang)), "missing start prompt: {screen}");
        }

        let screen = render(&App::with_lang(Lang::Ja), MIN_WIDTH, MIN_HEIGHT);
        assert_eq!(screen.matches("FIFO 三目並べ").count(), 1, "{screen}");
        assert_eq!(screen.matches("古い手が消える三目並べ").count(), 1, "{screen}");
    }

    #[test]
    fn japanese_title_setting_values_share_a_display_column() {
        let settings = Settings::new(Rule::T2, Capacity::Infinite, Capacity::Finite(4));
        let screen = render(&App::with_settings(Lang::Ja, settings), MIN_WIDTH, MIN_HEIGHT);
        let columns = [
            value_column(&screen, Msg::Rule.text(Lang::Ja), "T2"),
            value_column(&screen, Msg::CapacityX.text(Lang::Ja), "∞"),
            value_column(&screen, Msg::CapacityO.text(Lang::Ja), "4"),
        ];
        assert_eq!(columns, [columns[0]; 3], "{screen}");
    }

    #[test]
    fn status_shows_rule_and_capacities_in_normal_and_replay() {
        let settings = Settings::new(Rule::T2, Capacity::Infinite, Capacity::Finite(4));
        for (lang, expected, legend) in [
            (Lang::En, "Rule T2  X keeps ∞  O keeps 4", "− Next to vanish"),
            (Lang::Ja, "T2　X ∞ 手　O 4 手", "− 次に消える手"),
        ] {
            let mut normal = App::with_settings(lang, settings);
            normal.start();
            let screen = render(&normal, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(expected), "missing {expected:?}: {screen}");
            assert!(screen.contains(legend), "missing {legend:?}: {screen}");
            assert_within_width(&screen, MIN_WIDTH);

            let replay = App::new_replay(
                Record {
                    settings,
                    first: Side::Human,
                    names: [None, None],
                    moves: vec![0],
                },
                Duration::from_millis(1_500),
                true,
                false,
                lang,
            );
            let screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(expected), "missing {expected:?}: {screen}");
            assert!(screen.contains(legend), "missing {legend:?}: {screen}");
            assert!(screen.contains(Msg::Status.text(lang)), "missing replay status title: {screen}");
            assert!(
                !screen.contains(Msg::Queue.text(lang)),
                "replay side panel retained queue-only title: {screen}"
            );
            assert_within_width(&screen, MIN_WIDTH);
        }
    }

    #[test]
    fn every_empty_cell_number_is_drawn_once() {
        let mut app = App::with_lang(Lang::En);
        app.start();
        let buffer = render_buffer(&app, MIN_WIDTH, MIN_HEIGHT);
        let board_origin = (6, 4);
        for cell in 0..9 {
            let x = board_origin.0 + (cell % 3) as u16 * 12;
            let y = board_origin.1 + (cell / 3) as u16 * 5;
            let label = (cell + 1).to_string();
            let count = (y..y + 5)
                .flat_map(|row| (x..x + 11).map(move |column| (column, row)))
                .filter(|&(column, row)| buffer[(column, row)].symbol() == label)
                .count();
            assert_eq!(count, 1, "cell {} label count was {count}", cell + 1);
        }
    }

    #[test]
    fn game_over_highlights_the_winning_line_without_vanishing_styles() {
        let mut normal = completed_app(Side::Human, &FIFO_WINNING_MOVES, Msg::HumanWins.text(Lang::En), Lang::En);
        normal.frame = 8;
        let mut replay = App::new_replay(fifo_winning_record(), Duration::from_millis(1_500), true, false, Lang::En);
        replay.on_key(KeyEvent::from(KeyCode::End));
        replay.frame = 8;

        for app in [&normal, &replay] {
            let buffer = render_buffer(app, MIN_WIDTH, MIN_HEIGHT);
            let board_origin = (6, 4);
            for cell in [0, 3, 6] {
                let x = board_origin.0 + (cell % 3) as u16 * 12;
                let y = board_origin.1 + (cell / 3) as u16 * 5;
                assert_eq!(buffer[(x, y)].bg, c(shade(DANGER, 24)), "winning cell {cell} was not highlighted");
            }

            for cell in 0..9 {
                let x = board_origin.0 + (cell % 3) as u16 * 12;
                let y = board_origin.1 + (cell / 3) as u16 * 5;
                assert_ne!(buffer[(x + 9, y)].symbol(), "−", "cell {cell} retained a vanish marker");
            }
            assert_eq!(buffer[(8, 15)].bg, c(X_COLOR), "oldest winning mark remained dimmed");
        }
    }

    #[test]
    fn minimum_size_renders_title_playing_and_evaluation_panel() {
        for (lang, start, turn, score, title_label, quit, evaluation_label, _draw_label) in [
            (Lang::En, "Start game", "Your turn", "Session score", "Title", "Quit", "Position", "Draw"),
            (
                Lang::Ja,
                "ゲーム開始",
                "あなたの番",
                "セッション戦績",
                "タイトル",
                "終了",
                "局面評価",
                "引分",
            ),
        ] {
            let mut app = App::with_lang(lang);
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert!(
                screen.contains(if lang == Lang::En { "FIFO TIC-TAC-TOE" } else { "FIFO 三目並べ" }),
                "{screen}"
            );
            assert!(screen.contains(start), "{screen}");
            assert!(screen.contains(Msg::Language.text(lang)), "{screen}");
            if lang == Lang::En {
                assert!(
                    screen.lines().any(|line| line.contains("First player") && line.contains("You")),
                    "{screen}"
                );
            }
            assert_within_width(&screen, MIN_WIDTH);

            app.start();
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            for expected in [turn, score, title_label, quit] {
                assert!(screen.contains(expected), "missing {expected:?}: {screen}");
            }
            if lang == Lang::En {
                assert!(!screen.contains("Turn Your turn"), "{screen}");
            }
            assert_within_width(&screen, MIN_WIDTH);

            app.on_key(KeyEvent::from(KeyCode::Char('e')));
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(evaluation_label), "{screen}");
            assert!(screen.contains(Msg::Solving.text(lang)), "{screen}");
            assert_within_width(&screen, MIN_WIDTH);
        }
    }

    #[test]
    fn about_fits_at_minimum_size_in_both_languages() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::with_lang(lang);
            app.on_key(KeyEvent::from(KeyCode::Char('a')));
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            for expected in [
                Msg::About.text(lang),
                Msg::AboutDescription.text(lang),
                Msg::AboutTiming.text(lang),
                Msg::AboutControls.text(lang),
                "https://github.com/akitenkrad/rs-fifo-tic-tac-toe",
            ] {
                assert!(screen.contains(expected), "missing {expected:?}: {screen}");
            }
            assert!(screen.contains(crate::build_info::short_version()), "{screen}");
            assert_within_width(&screen, MIN_WIDTH);
        }
    }

    #[test]
    fn hint_reports_background_solving_without_blocking_play() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::with_lang(lang);
            app.start();
            app.on_key(KeyEvent::from(KeyCode::Char('h')));
            let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(Msg::Solving.text(lang)), "{screen}");
            assert!(app.human_can_act());
        }
    }

    #[test]
    fn fifo_queues_and_vanished_cells_are_visible_in_the_side_column() {
        let settings = Settings::new(Rule::T3, Capacity::Finite(2), Capacity::Finite(2));
        let mut app = App::with_settings(Lang::En, settings);
        app.start();
        for cell in [0, 3, 1, 4, 2] {
            let side = app.game.to_move;
            let mark = app.game.mark_for(side);
            app.game.apply(cell).unwrap();
            app.log.push((side, mark, cell, app.game.last_vanished()));
        }

        let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert!(screen.contains("X: 2 → 3"), "{screen}");
        assert!(screen.contains("O: 4 → 5"), "{screen}");
        assert!(screen.contains("(−1)"), "{screen}");
        assert_within_width(&screen, MIN_WIDTH);
    }

    #[test]
    fn undersized_terminal_shows_resize_message() {
        for (lang, expected) in [(Lang::En, "Resize the terminal"), (Lang::Ja, "以上に広げてください")] {
            let screen = render(&App::with_lang(lang), MIN_WIDTH - 1, MIN_HEIGHT - 1);
            assert!(screen.contains(expected), "{screen}");
            assert_within_width(&screen, MIN_WIDTH - 1);
        }
    }

    #[test]
    fn minimum_size_renders_win_loss_and_draw_results() {
        for lang in [Lang::En, Lang::Ja] {
            let win = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang);
            let screen = render(&win, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(Msg::HumanWins.text(lang)), "{screen}");
            assert_within_width(&screen, MIN_WIDTH);

            let loss = completed_app(Side::Cpu, &[0, 3, 1, 4, 2], Msg::CpuWins.text(lang), lang);
            let screen = render(&loss, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(Msg::CpuWins.text(lang)), "{screen}");
            assert_within_width(&screen, MIN_WIDTH);

            let draw = completed_app(Side::Human, &[0, 1, 2, 4, 3, 5, 7, 6, 8], Msg::Draw.text(lang), lang);
            let screen = render(&draw, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains(Msg::Draw.text(lang)), "{screen}");
            assert_within_width(&screen, MIN_WIDTH);
        }
    }

    fn replay_record(complete: bool) -> Record {
        Record {
            settings: Settings::default(),
            first: Side::Human,
            names: [Some("Alice".into()), Some("Bob".into())],
            moves: if complete { vec![0, 3, 1, 4, 2] } else { vec![0, 4, 8] },
        }
    }

    #[test]
    fn minimum_size_renders_replay_midway_complete_and_unfinished() {
        for (lang, paused, winner, end) in [
            (Lang::En, "Paused", "Alice wins", "End of record"),
            (Lang::Ja, "一時停止", "Alice の勝ち", "棋譜の終わり"),
        ] {
            let mut midway = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            midway.on_key(KeyEvent::from(KeyCode::Right));
            let screen = render(&midway, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains("Alice"), "{screen}");
            assert!(screen.contains(paused), "{screen}");
            assert!(screen.contains(if lang == Lang::En { "Move 1/5" } else { "手数 1/5" }), "{screen}");
            assert_within_width(&screen, MIN_WIDTH);

            let mut complete = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            complete.on_key(KeyEvent::from(KeyCode::End));
            assert!(render(&complete, MIN_WIDTH, MIN_HEIGHT).contains(winner));

            let mut unfinished = App::new_replay(replay_record(false), Duration::from_millis(1_500), true, false, lang);
            unfinished.on_key(KeyEvent::from(KeyCode::End));
            assert!(render(&unfinished, MIN_WIDTH, MIN_HEIGHT).contains(end));
        }
    }

    #[test]
    fn game_over_result_stays_in_side_column_and_leaves_winning_cells_visible() {
        for lang in [Lang::En, Lang::Ja] {
            let normal = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang);
            let mut replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            replay.on_key(KeyEvent::from(KeyCode::End));

            for app in [&normal, &replay] {
                let buffer = render_buffer(app, MIN_WIDTH, MIN_HEIGHT);
                let result_left = buffer
                    .content
                    .iter()
                    .enumerate()
                    .filter(|(_, cell)| cell.symbol() == "╔")
                    .map(|(index, _)| index as u16 % MIN_WIDTH)
                    .min()
                    .expect("result panel has a double border");
                let side_left = MIN_WIDTH - 32;
                assert!(result_left >= side_left, "result starts at {result_left}, before side column {side_left}");

                // The winning X marks fill five centre-tint cells in each top-row board cell.
                // A popup over the board clears some of those cells.
                let board_origin = (6, 4);
                for cell in 0..3 {
                    let cell_x = board_origin.0 + cell * 12;
                    let mark_pixels = (board_origin.1..board_origin.1 + 5)
                        .flat_map(|y| (cell_x..cell_x + 11).map(move |x| (x, y)))
                        .filter(|&(x, y)| [c(X_COLOR), c(shade(X_COLOR, -85))].contains(&buffer[(x, y)].bg))
                        .count();
                    assert_eq!(mark_pixels, 5, "winning cell {cell} was obscured");
                }
            }
        }
    }

    #[test]
    fn minimum_size_game_over_result_keeps_all_text_in_both_modes_and_languages() {
        for lang in [Lang::En, Lang::Ja] {
            let normal = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang);
            let normal_screen = render(&normal, MIN_WIDTH, MIN_HEIGHT);
            for expected in [
                Msg::HumanWins.text(lang),
                Msg::NewGame.text(lang),
                Msg::Title.text(lang),
                if lang == Lang::En { "Moves 5" } else { "手数 5" },
            ] {
                assert!(normal_screen.contains(expected), "missing {expected:?}: {normal_screen}");
            }

            let mut replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            replay.on_key(KeyEvent::from(KeyCode::End));
            let replay_screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            for expected in [
                if lang == Lang::En { "Alice wins" } else { "Alice の勝ち" },
                Msg::Back.text(lang),
                Msg::Title.text(lang),
                Msg::Quit.text(lang),
                if lang == Lang::En { "Moves 5" } else { "手数 5" },
            ] {
                assert!(replay_screen.contains(expected), "missing {expected:?}: {replay_screen}");
            }
        }
    }

    #[test]
    fn replay_omits_play_only_side_information_while_normal_play_keeps_it() {
        for lang in [Lang::En, Lang::Ja] {
            let mut normal = App::with_lang(lang);
            normal.start();
            let normal_screen = render(&normal, MIN_WIDTH, MIN_HEIGHT);
            for expected in [
                Msg::Difficulty.text(lang),
                Msg::SessionScore.text(lang),
                if lang == Lang::En { "h: Hint" } else { "h: ヒント" },
            ] {
                assert!(normal_screen.contains(expected), "missing {expected:?}: {normal_screen}");
            }

            let replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            let replay_screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            for absent in [
                Msg::Difficulty.text(lang),
                Msg::SessionScore.text(lang),
                if lang == Lang::En { "h: Hint" } else { "h: ヒント" },
            ] {
                assert!(!replay_screen.contains(absent), "unexpected {absent:?}: {replay_screen}");
            }
        }
    }

    #[test]
    fn replay_header_is_finished_at_end_and_playing_after_step_back() {
        for (lang, finished, playing) in [(Lang::En, "Finished", "Playing"), (Lang::Ja, "再生終了", "再生中")] {
            for paused in [false, true] {
                let mut app = App::new_replay(replay_record(true), Duration::from_millis(1_500), paused, false, lang);
                app.on_key(KeyEvent::from(KeyCode::End));
                let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
                assert!(screen.contains(finished), "missing {finished:?}: {screen}");

                app.on_key(KeyEvent::from(KeyCode::Left));
                let expected = if paused { Msg::Paused.text(lang) } else { playing };
                let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
                assert!(screen.contains(expected), "missing {expected:?}: {screen}");
                assert!(!screen.contains(finished), "unexpected {finished:?}: {screen}");
            }
        }
    }

    #[test]
    fn result_frame_never_overlaps_the_board_image_area() {
        for width in [MIN_WIDTH, 81, 100, 120, 160, 240] {
            for height in [MIN_HEIGHT, 25, 30, 40, 60] {
                let area = Rect::new(0, 0, width, height);
                let [_, column, _, _] = game_areas(area);
                let board = board_cells_area(column);
                let result = result_area(area);
                assert_eq!((board.width, board.height), (35, 15), "{width}x{height}");
                assert!(!board.intersects(result), "{width}x{height}: board {board:?} result {result:?}");
                // 結果の枠は右の列全体．中の画像（縮図と帯）も枠の内側にあり，盤面と重ならない．
                let [_, _, side, _] = game_areas(area);
                assert_eq!(result, side, "{width}x{height}");
                let layout = result_layout(result);
                let inner = Rect::new(result.x + 1, result.y + 1, result.width - 2, result.height - 2);
                for (name, rect) in [("mini", layout.mini), ("band", layout.band)] {
                    assert_eq!(inner.intersection(rect), rect, "{width}x{height}: {name} {rect:?} leaves the frame");
                    assert!(!board.intersects(rect), "{width}x{height}: {name} {rect:?} overlaps the board");
                }
                assert_eq!((layout.mini.width, layout.mini.height), (11, 5), "{width}x{height}");
                assert_eq!((layout.band.width, layout.band.height), (30, 2), "{width}x{height}");
                assert!(!layout.mini.intersects(layout.card), "{width}x{height}");
                assert!(!layout.band.intersects(layout.mini), "{width}x{height}");
            }
        }
    }

    #[test]
    fn particles_are_not_written_over_the_board_image() {
        let mut app = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(Lang::En), Lang::En);
        let area = Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT);
        let [_, column, _, _] = game_areas(area);
        let board = board_cells_area(column);
        app.particles = (0..MIN_WIDTH)
            .flat_map(|x| (0..MIN_HEIGHT).map(move |y| (x, y)))
            .map(|(x, y)| crate::app::Particle {
                x: (f32::from(x) + 0.5) / f32::from(MIN_WIDTH),
                y: (f32::from(y) + 0.5) / f32::from(MIN_HEIGHT),
                vx: 0.0,
                vy: 0.0,
                glyph: '*',
                color: (255, 255, 255),
            })
            .collect();
        let mut buffer = Buffer::empty(area);
        draw_particles(&mut buffer, &app, area, Some(board));
        for y in 0..MIN_HEIGHT {
            for x in 0..MIN_WIDTH {
                let inside = board.contains(ratatui::layout::Position::new(x, y));
                assert_eq!(buffer[(x, y)].symbol() == "*", !inside, "particle at {x},{y}");
            }
        }
    }

    fn graphics_on(app: &mut App) {
        app.set_graphics_detection(crate::graphics::GraphicsDetection {
            mode: crate::graphics::GraphicsMode::Kitty,
            cell_pixels: Some(crate::graphics::CellPixels::new(9, 20)),
            reason: crate::graphics::GraphicsReason::QueryUnavailable,
        });
    }

    #[test]
    fn title_logo_area_matches_the_text_logo_and_falls_back_when_narrow() {
        let logo = Rect::new(3, 7, 80, 5);
        assert_eq!(title_logo_area(logo), Some(Rect::new(3 + (80 - 37) / 2, 7, 37, 5)));
        assert_eq!(title_logo_area(Rect::new(0, 0, 36, 5)), None);
        assert_eq!(title_logo_area(Rect::new(0, 0, 80, 4)), None);
    }

    #[test]
    fn title_logo_is_an_image_when_graphics_are_on_and_is_not_rebuilt_on_return() {
        let mut app = App::with_lang(Lang::En);
        let text_screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert!(text_screen.contains("╔╦╗"), "text logo missing without graphics");
        assert!(app.title_images.borrow().is_empty());

        graphics_on(&mut app);
        // 最小の 80×24 でも 37×5 の画像のロゴが入る．
        let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert!(!screen.contains("╔╦╗"), "text logo drawn under the image: {screen}");
        assert_eq!(app.title_images.borrow().build_count(), 1);

        app.on_key(KeyEvent::from(KeyCode::Char('a')));
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        app.on_key(KeyEvent::from(KeyCode::Esc));
        assert_eq!(app.screen, Screen::Title);
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert_eq!(
            app.title_images.borrow().build_count(),
            1,
            "the logo was rebuilt on returning to the title"
        );
    }

    fn record_app(name: &str, lang: Lang) -> App {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
        let record = crate::record::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
        let mut app = App::with_settings(lang, record.settings);
        app.first = record.first;
        app.game = Game::with_settings(record.first, record.settings);
        for &cell in &record.moves {
            app.game.apply(cell).unwrap();
        }
        app.screen = Screen::GameOver;
        app.message = match app.game.outcome() {
            Some(Outcome::Win { side: Side::Human, .. }) => Msg::HumanWins.text(lang).into(),
            Some(Outcome::Win { side: Side::Cpu, .. }) => Msg::CpuWins.text(lang).into(),
            _ => Msg::Draw.text(lang).into(),
        };
        app.provide_solution(crate::solver::solve_configuration(record.settings));
        app
    }

    fn with_solution(mut app: App) -> App {
        app.provide_solution(crate::solver::solve_configuration(app.game.settings));
        app
    }

    /// 結果の枠（右の列）の文字だけを取り出す．
    fn result_text(app: &App) -> String {
        let buffer = render_buffer(app, MIN_WIDTH, MIN_HEIGHT);
        let result = result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT));
        let mut text = String::new();
        for y in result.y..result.bottom() {
            for x in result.x..result.right() {
                text.push_str(buffer[(x, y)].symbol());
            }
            text.push('\n');
        }
        text
    }

    #[test]
    fn minimum_size_result_frame_keeps_every_text_whole_in_both_languages() {
        for lang in [Lang::En, Lang::Ja] {
            for graphics in [false, true] {
                let mut normal = with_solution(completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang));
                normal.stats = crate::app::Stats {
                    wins: 12,
                    losses: 10,
                    draws: 11,
                };
                let mut replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
                replay.on_key(KeyEvent::from(KeyCode::End));
                let mut replay = with_solution(replay);
                if graphics {
                    graphics_on(&mut normal);
                    graphics_on(&mut replay);
                }
                let stats = lang.compact_stats(12, 10, 11);
                let legend = trail_legend(lang).spans.iter().map(|span| span.content.to_string()).collect::<String>();
                let blunders = Msg::Blunders.text(lang);
                for (app, expected) in [
                    (
                        &normal,
                        vec![
                            Msg::HumanWins.text(lang),
                            Msg::SessionScore.text(lang),
                            stats.as_str(),
                            "T3  X3 O3",
                            legend.as_str(),
                            blunders,
                            Msg::NewGame.text(lang),
                            Msg::Title.text(lang),
                            if lang == Lang::En { "Moves 5" } else { "手数 5" },
                        ],
                    ),
                    (
                        &replay,
                        vec![
                            if lang == Lang::En { "Alice wins" } else { "Alice の勝ち" },
                            "T3  X3 O3",
                            legend.as_str(),
                            blunders,
                            Msg::Back.text(lang),
                            Msg::Title.text(lang),
                            Msg::Quit.text(lang),
                            if lang == Lang::En { "Moves 5" } else { "手数 5" },
                        ],
                    ),
                ] {
                    if !graphics {
                        assert_within_width(&render(app, MIN_WIDTH, MIN_HEIGHT), MIN_WIDTH);
                    }
                    let text = result_text(app);
                    let compact = text.replace(' ', "");
                    for expected in expected {
                        assert!(
                            compact.contains(&expected.replace(' ', "")),
                            "{lang:?} graphics={graphics}: missing {expected:?} in\n{text}"
                        );
                    }
                    // 枠の右の縁が欠けていない（文字が枠を突き抜けていない）．
                    for line in text.lines().skip(1).take(15) {
                        assert!(line.ends_with('║'), "{lang:?} graphics={graphics}: broken frame line {line:?}");
                    }
                }
                // セッション戦績はリプレイでは出さない．
                assert!(!result_text(&replay).contains(Msg::SessionScore.text(lang)));
            }
        }
    }

    #[test]
    fn game_over_hides_status_score_and_move_log_and_replay_restores_them_on_step_back() {
        for lang in [Lang::En, Lang::Ja] {
            let normal = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang);
            let screen = render(&normal, MIN_WIDTH, MIN_HEIGHT);
            for absent in [Msg::Status.text(lang), Msg::MoveLog.text(lang)] {
                assert!(!screen.contains(absent), "{lang:?}: unexpected {absent:?}: {screen}");
            }

            let mut replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            replay.on_key(KeyEvent::from(KeyCode::End));
            let screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            assert!(screen.contains('╔'), "{screen}");
            assert!(!screen.contains(Msg::MoveLog.text(lang)), "{screen}");
            replay.on_key(KeyEvent::from(KeyCode::Left));
            let screen = render(&replay, MIN_WIDTH, MIN_HEIGHT);
            assert!(!screen.contains('╔'), "{screen}");
            assert!(screen.contains(Msg::MoveLog.text(lang)), "{screen}");
            assert!(screen.contains(Msg::Status.text(lang)), "{screen}");
        }
    }

    #[test]
    fn result_band_shows_solving_until_the_solution_arrives_and_nothing_on_failure() {
        let lang = Lang::En;
        let mut app = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang);
        assert!(result_text(&app).contains(Msg::Solving.text(lang)));
        assert!(!result_text(&app).contains(Msg::Blunders.text(lang)));

        app.mark_solution_failed(app.game.settings);
        let text = result_text(&app);
        assert!(!text.contains(Msg::Solving.text(lang)), "{text}");
        assert!(!text.contains('■'), "{text}");

        let app = with_solution(completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang));
        let text = result_text(&app);
        assert!(!text.contains(Msg::Solving.text(lang)), "{text}");
        assert_eq!(text.matches(['■', '▲']).count(), 5 + 4, "five moves plus the legend: {text}");
    }

    #[test]
    fn text_band_colours_squares_by_value_and_marks_blunders() {
        // X が 0 → 3 → 1 → 4 → 2 で勝つ．O の 3・4 は勝ちを止めない手．
        let app = with_solution(completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(Lang::En), Lang::En));
        let ResultTrail::Ready { points, perspective } = app.result_trail() else {
            panic!("trail is not ready");
        };
        assert_eq!(perspective, Mark::X);
        let buffer = render_buffer(&app, MIN_WIDTH, MIN_HEIGHT);
        let layout = result_layout(result_area(Rect::new(0, 0, MIN_WIDTH, MIN_HEIGHT)));
        let cells = (layout.band.x..layout.band.right())
            .map(|x| &buffer[(x, layout.band.y)])
            .filter(|cell| ["■", "▲"].contains(&cell.symbol()))
            .collect::<Vec<_>>();
        assert_eq!(cells.len(), points.len());
        for (cell, point) in cells.iter().zip(&points) {
            assert_eq!(cell.symbol(), if point.blunder { "▲" } else { "■" });
            assert_eq!(cell.fg, c(result_image::trail_color(point.value, perspective)));
        }
        assert_eq!(cells.last().unwrap().fg, c(X_COLOR), "the final position is X's win");
    }

    #[test]
    fn text_band_drops_the_oldest_moves_with_an_ellipsis() {
        let segments = vec![
            result_image::BandSegment {
                color: PURPLE,
                blunder: None,
            };
            40
        ];
        let points = vec![
            crate::analysis::TrailPoint {
                mover: Mark::X,
                value: Evaluation::Draw,
                blunder: false,
            };
            40
        ];
        let line = text_band(&points, &segments, 30);
        assert_eq!(line.width(), 30);
        assert_eq!(line.spans[0].content, "…");
        assert_eq!(line.spans.len(), 30);
        let short = text_band(&points[..30], &segments[..30], 30);
        assert_eq!(short.width(), 30);
        assert_ne!(short.spans[0].content, "…");
    }

    #[test]
    fn result_images_are_used_when_graphics_are_on() {
        let mut app = record_app("t3-k3-x-wins.fttrec", Lang::En);
        graphics_on(&mut app);
        let text = result_text(&app);
        // 画像のときは文字の帯（■）を出さない．凡例の 3 つだけが残る．
        assert_eq!(text.matches('■').count(), 3, "{text}");
        assert_eq!(app.result_images.borrow().build_count(), 2, "mini board and band");
        render(&app, MIN_WIDTH, MIN_HEIGHT);
        assert_eq!(app.result_images.borrow().build_count(), 2, "images were rebuilt without a change");
    }

    #[test]
    #[ignore]
    fn dump_result_fallback_screens() {
        for lang in [Lang::En, Lang::Ja] {
            for (name, record) in [("win", "t3-k3-x-wins.fttrec"), ("draw", "t1-k4-repetition-draw.fttrec")] {
                let app = record_app(record, lang);
                println!("=== {lang:?}/{name} (graphics off, 80x24) ===");
                println!("{}", render(&app, MIN_WIDTH, MIN_HEIGHT));
            }
        }
    }

    fn baseline_screens(lang: Lang) -> [(&'static str, App); 4] {
        let title = App::with_lang(lang);

        let mut playing = App::with_lang(lang);
        playing.start();
        for cell in [0, 4, 1, 5] {
            let side = playing.game.to_move;
            let mark = playing.game.mark_for(side);
            playing.game.apply(cell).unwrap();
            playing.log.push((side, mark, cell, playing.game.last_vanished()));
        }
        playing.show_evaluation = true;

        let game_over = completed_app(Side::Human, &[0, 3, 1, 4, 2], Msg::HumanWins.text(lang), lang);

        let mut replay = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
        replay.on_key(KeyEvent::from(KeyCode::Right));
        replay.on_key(KeyEvent::from(KeyCode::Right));

        [("title", title), ("playing", playing), ("game_over", game_over), ("replay", replay)]
    }

    #[test]
    fn replay_help_and_result_keys_show_g_and_title_in_both_languages() {
        for lang in [Lang::En, Lang::Ja] {
            let mut midway = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            midway.on_key(KeyEvent::from(KeyCode::Right));
            let screen = render(&midway, MIN_WIDTH, MIN_HEIGHT);
            let help = screen.lines().skip(usize::from(MIN_HEIGHT) - 3).collect::<Vec<_>>().join("\n");
            for expected in [
                "g/G",
                Msg::BeginningEnd.text(lang),
                Msg::Title.text(lang),
                Msg::Quit.text(lang),
                Msg::Evaluation.text(lang),
            ] {
                assert!(help.contains(expected), "{lang:?}: missing {expected:?} in help\n{help}");
            }
            assert!(!help.contains("Home"), "{lang:?}: {help}");
            assert_within_width(&screen, MIN_WIDTH);

            for graphics in [false, true] {
                let mut result = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
                result.on_key(KeyEvent::from(KeyCode::End));
                let mut result = with_solution(result);
                if graphics {
                    graphics_on(&mut result);
                }
                let text = result_text(&result);
                let compact = text.replace(' ', "");
                for expected in [Msg::Back.text(lang), Msg::Title.text(lang), Msg::Quit.text(lang)] {
                    assert!(
                        compact.contains(&expected.replace(' ', "")),
                        "{lang:?} graphics={graphics}: missing {expected:?} in\n{text}"
                    );
                }
                assert!(!text.contains("Home"), "{lang:?}: {text}");
                for line in text.lines().skip(1).take(15) {
                    assert!(line.ends_with('║'), "{lang:?} graphics={graphics}: broken frame line {line:?}");
                }
                let screen = render(&result, MIN_WIDTH, MIN_HEIGHT);
                let help = screen.lines().skip(usize::from(MIN_HEIGHT) - 3).collect::<Vec<_>>().join("\n");
                assert!(help.contains("g/G") && help.contains(Msg::Title.text(lang)), "{lang:?}: {help}");
            }
        }
    }

    #[test]
    fn ui_text_dumps_match_pre_graphics_baseline() {
        let expected = [
            (
                Lang::En,
                [
                    include_str!("../../tests/regression/ui_baseline/en/title.txt"),
                    include_str!("../../tests/regression/ui_baseline/en/playing.txt"),
                    include_str!("../../tests/regression/ui_baseline/en/game_over.txt"),
                    include_str!("../../tests/regression/ui_baseline/en/replay.txt"),
                ],
            ),
            (
                Lang::Ja,
                [
                    include_str!("../../tests/regression/ui_baseline/ja/title.txt"),
                    include_str!("../../tests/regression/ui_baseline/ja/playing.txt"),
                    include_str!("../../tests/regression/ui_baseline/ja/game_over.txt"),
                    include_str!("../../tests/regression/ui_baseline/ja/replay.txt"),
                ],
            ),
        ];

        for (lang, expected) in expected {
            for ((name, app), expected) in baseline_screens(lang).into_iter().zip(expected) {
                let actual = render(&app, MIN_WIDTH, MIN_HEIGHT);
                if name != "title" {
                    assert_eq!(actual, expected, "{lang:?} {name}");
                    continue;
                }

                let actual_lines = actual.lines().collect::<Vec<_>>();
                let expected_lines = expected.lines().collect::<Vec<_>>();
                assert_eq!(actual_lines.len(), expected_lines.len(), "{lang:?} {name}");
                for (line, (actual, expected)) in actual_lines.iter().zip(expected_lines).enumerate() {
                    match line {
                        18 => {
                            let quit_end = expected.find(Msg::Quit.text(lang)).unwrap() + Msg::Quit.text(lang).len();
                            assert_eq!(&actual[..quit_end], &expected[..quit_end], "{lang:?} title action prefix");
                            assert!(actual.contains(Msg::About.text(lang)), "{lang:?} title lacks About: {actual}");
                            let actual_border = Line::raw(&actual[..actual.rfind('│').unwrap()]).width();
                            let expected_border = Line::raw(&expected[..expected.rfind('│').unwrap()]).width();
                            assert_eq!(actual_border, expected_border, "{lang:?} title action border");
                        }
                        23 => assert_eq!(actual.trim(), build_info::short_version(), "{lang:?} title version"),
                        _ => assert_eq!(*actual, expected, "{lang:?} title line {line}"),
                    }
                }
            }
        }
    }

    #[test]
    #[ignore]
    fn dump_screens() {
        for lang in [Lang::En, Lang::Ja] {
            for (name, app) in baseline_screens(lang) {
                println!("=== {lang:?}/{name} ===");
                println!("{}", render(&app, MIN_WIDTH, MIN_HEIGHT));
            }
            let mut replay_result = App::new_replay(replay_record(true), Duration::from_millis(1_500), true, false, lang);
            replay_result.on_key(KeyEvent::from(KeyCode::End));
            let replay_result = with_solution(replay_result);
            println!("=== {lang:?}/replay_result ===");
            println!("{}", render(&replay_result, MIN_WIDTH, MIN_HEIGHT));
            let mut about = App::with_lang(lang);
            about.on_key(KeyEvent::from(KeyCode::Char('a')));
            println!("=== {lang:?}/about ===");
            println!("{}", render(&about, MIN_WIDTH, MIN_HEIGHT));
        }
    }

    #[test]
    #[ignore]
    fn plays_one_game_against_cpu() {
        for lang in [Lang::En, Lang::Ja] {
            let mut app = App::with_lang(lang);
            app.first = Side::Cpu;
            app.start();
            let started = std::time::Instant::now();
            while app.screen == Screen::Playing && started.elapsed() < Duration::from_secs(30) {
                if app.human_can_act()
                    && let Some(cell) = app.game.legal_moves().first().copied()
                {
                    app.cursor = cell;
                    app.on_key(KeyEvent::from(KeyCode::Enter));
                }
                app.on_tick();
                let screen = render(&app, MIN_WIDTH, MIN_HEIGHT);
                assert_within_width(&screen, MIN_WIDTH);
                std::thread::sleep(Duration::from_millis(33));
            }
            assert_eq!(app.screen, Screen::GameOver);
            println!("result = {}, moves = {:?}", app.message, app.log);
        }
    }
}
