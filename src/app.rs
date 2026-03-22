use std::error::Error;
use std::io::Stdout;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event as CEvent, KeyCode, KeyEventKind};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Alignment, Constraint, Direction, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Span, Spans};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::game::{
    ColorMode, DisplayMode, Config, GameState, Problem, TypedStatus, load_problems, pick_problem,
};
use crate::romaji::{build_hiragana_units, build_pattern_tree, candidate_display, validate_input};
use crate::tui::centered_rect;

type Term = Terminal<CrosstermBackend<Stdout>>;

pub struct App {
    pub game: Game,
}

pub struct Game {
    pub terminal: Term,
    pub problems: Vec<Problem>,
    pub state: GameState,
    pub duration_secs: i64,
    tick_rate: Duration,
    last_tick: Instant,
    countdown_until: Option<Instant>,
}

impl App {
    pub fn new(problems_path: &str) -> Result<Self, Box<dyn Error>> {
        let terminal = init_terminal()?;
        let game = Game::new(terminal, problems_path, Config::default())?;
        Ok(App {game})
    }

    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        self.game.run()
    }

    pub fn cleanup(&mut self) -> Result<(), Box<dyn Error>> {
        self.game.cleanup()?;
        Ok(())
    }
}

impl Game {
    pub fn new(terminal: Term, problems_path: &str, config: Config) -> Result<Self, Box<dyn Error>> {
        let problems = load_problems(problems_path, config.game_mode)?;
        let duration_secs = config.game_mode.time_in_seconds() as i64;
        let state = initial_state(&problems, duration_secs);

        // ゲーム開始前に 3 秒のカウントダウンを行う
        let countdown_until = if state.config.do_countdown {
            Some(Instant::now() + Duration::from_secs(3))
        } else {
            None
        };

        Ok(Game {
            terminal,
            problems,
            state,
            duration_secs,
            tick_rate: Duration::from_millis(100),
            last_tick: Instant::now(),
            countdown_until,
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        loop {
            self.update_state()?;
            self.render()?;

            let timeout = self
                .tick_rate
                .checked_sub(self.last_tick.elapsed())
                .unwrap_or_default();

            if event::poll(timeout)?
                && let CEvent::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                // カウントダウン中は入力を受け付けない（Esc は終了）
                match key.code {
                    KeyCode::Esc => break,
                    KeyCode::Char(c) => {
                        if self.countdown_until.is_none() {
                            self.handle_char(c)
                        }
                    }
                    _ => {}
                }
            }

            if self.last_tick.elapsed() >= self.tick_rate {
                let now = Instant::now();
                if let Some(until) = self.countdown_until {
                    if now >= until {
                        // カウントダウン終了、ゲーム開始時刻をリセット
                        self.countdown_until = None;
                        self.state.started_at = Instant::now();
                    }
                } else {
                    let elapsed = self.state.started_at.elapsed().as_secs() as i64;
                    self.state.remaining = self.duration_secs.saturating_sub(elapsed);
                    if self.state.remaining <= 0 {
                        break;
                    }
                }
                self.last_tick = now;
            }
        }

        Ok(())
    }

    pub fn cleanup(&mut self) -> Result<(), Box<dyn Error>> {
        let mut stdout = std::io::stdout();
        crossterm::execute!(stdout, crossterm::event::DisableMouseCapture)?;
        crossterm::execute!(stdout, crossterm::terminal::LeaveAlternateScreen)?;
        crossterm::terminal::disable_raw_mode()?;
        Ok(())
    }

    /// ユーザ入力の文字を処理する。正誤判定して状態を更新する。
    fn handle_char(&mut self, c: char) {
        let c = c.to_ascii_lowercase();

        let mut candidate = self.state.typed.clone();
        candidate.push(c);

        let (is_prefix, is_complete, unit_idx) = validate_input(&self.state.pattern_tree, &candidate);
        if is_prefix {
            self.state.typed.push(c);
            self.state.correct += 1;
            self.state.current_unit_index = unit_idx;
            if is_complete {
                self.advance_problem();
            }
        } else {
            self.state.mistakes += 1;
            self.state.typed_status = TypedStatus::Mistake(Instant::now());
        }
    }

    /// 現在の問題をリセットして次の問題を選び、関連状態を初期化する。
    fn advance_problem(&mut self) {
        self.state.typed.clear();
        self.state.typed_status = TypedStatus::Clear(Instant::now());
        if let Some((display, hiragana)) = pick_problem(&self.problems) {
            self.state.target = display;
            let units = build_hiragana_units(&hiragana);
            self.state.pattern_tree = build_pattern_tree(&units);
            self.state.target_units = units;
            self.state.target_hiragana = hiragana;
            self.state.current_unit_index = 0;
            let romaji = candidate_display(&self.state.pattern_tree, "");
            self.state.target_romaji = romaji;
        }
    }

    /// 一定時間経過で `typed_status` のフラッシュ状態を解除する。
    fn update_state(&mut self) -> Result<(), Box<dyn Error>> {
        const FLASH: Duration = Duration::from_millis(100);
        match self.state.typed_status {
            TypedStatus::Clear(t) | TypedStatus::Mistake(t) => {
                if Instant::now().duration_since(t) > FLASH {
                    self.state.typed_status = TypedStatus::Normal;
                }
            }
            TypedStatus::Normal => {}
        }
        Ok(())
    }

    /// 現在の `GameState` を TUI に描画する。
    fn render(&mut self) -> Result<(), Box<dyn Error>> {
        let state = &self.state;
        let (is_prefix, _, _) = validate_input(&state.pattern_tree, &state.typed);

        let header = build_header(state);
        let target_para = build_target_paragraph(state, is_prefix);

        let constraints = if state.config.display_mode == DisplayMode::OneBlock {
            vec![Constraint::Length(3), Constraint::Length(5)]
        } else {
            vec![Constraint::Length(3), Constraint::Length(5), Constraint::Length(3)]
        };
        self.terminal.draw(|f| {
            let area = centered_rect(60, 40, f.size());
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints(constraints)
                .split(area);

            f.render_widget(header, chunks[0]);
            f.render_widget(target_para, chunks[1]);
            if state.config.display_mode == DisplayMode::TwoBlocks {
                let typed_para = build_typed_paragraph(state, is_prefix);
                f.render_widget(typed_para, chunks[2]);
            }
            // カウントダウン表示（オーバーレイ）
            if let Some(until) = self.countdown_until {
                let now = Instant::now();
                let secs_left = if until > now {
                    (until.duration_since(now).as_secs_f64()).ceil() as i64
                } else {
                    0
                };
                let label = if secs_left > 0 {
                    secs_left.to_string()
                } else {
                    "GO!".to_string()
                };
                let countdown_para = Paragraph::new(Spans::from(Span::styled(
                    label,
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )))
                .block(Block::default())
                .alignment(Alignment::Center)
                .block(Block::default().borders(Borders::ALL));
                let overlay = centered_rect(20, 10, f.size());
                f.render_widget(countdown_para, overlay);
            }
        })?;

        Ok(())
    }
}

// ── 初期化ヘルパー ─────────────────────────────────────────────────────────────

/// 端末を初期化して `Terminal` を返す。alternate screen を有効化する。
fn init_terminal() -> Result<Term, Box<dyn Error>> {
    let mut stdout = std::io::stdout();
    crossterm::terminal::enable_raw_mode()?;
    crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;
    crossterm::execute!(stdout, crossterm::event::EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    Ok(Terminal::new(backend)?)
}

/// 指定した問題集合と制限時間から初期の `GameState` を構築する。
fn initial_state(problems: &[Problem], duration_secs: i64) -> GameState {
    let (display, hiragana) = pick_problem(problems)
        .unwrap_or_else(|| ("テスト".to_string(), "てすと".to_string()));

    let units = build_hiragana_units(&hiragana);
    let pattern_tree = build_pattern_tree(&units);
    let romaji = candidate_display(&pattern_tree.clone(), "");

    GameState {
        target_units: units,
        pattern_tree,
        target: display,
        target_romaji: romaji,
        target_hiragana: hiragana,
        typed: String::new(),
        current_unit_index: 0,
        correct: 0,
        mistakes: 0,
        remaining: duration_secs,
        started_at: Instant::now(),
        typed_status: TypedStatus::Normal,
        config: Config::default(),
    }
}

// ── TUI ウィジェットビルダー ──────────────────────────────────────────────────

/// 画面上部に表示するヘッダの `Paragraph` を構築する。
fn build_header(state: &GameState) -> Paragraph<'static> {
    let score = state.correct - state.mistakes;
    Paragraph::new(Spans::from(vec![
        Span::raw("Mode: "),
        Span::styled("medium", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::raw("  —  Remaining: "),
        Span::styled(format!("{}s", state.remaining), Style::default().fg(Color::Cyan)),
        Span::raw("  —  Score: "),
        Span::styled(format!("{}", score), Style::default().fg(Color::Green)),
    ]))
    .block(Block::default().borders(Borders::ALL).title("\u{1f400} ratyping"))
}

/// ターゲット表示（表示文字／ひらがな／ローマ字候補）を構築する。
/// `is_prefix` は現在の入力が候補の接頭辞かを示す。
fn build_target_paragraph(state: &GameState, is_prefix: bool) -> Paragraph<'static> {
    let mut hiragana_spans: Vec<Span> = Vec::new();
    for (i, unit) in state.target_units.iter().enumerate() {
        let style = if i < state.current_unit_index && state.config.color_mode != ColorMode::Monochrome {
            Style::default().fg(Color::Green)
        } else if i == state.current_unit_index && state.config.color_mode == ColorMode::GreenYellow {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };
        hiragana_spans.push(Span::styled(unit.to_string(), style));
    }

    let romaji_display = candidate_display(&state.pattern_tree, &state.typed);
    let typed_len = state.typed.chars().count();
    let mut romaji_spans: Vec<Span> = Vec::new();
    for (i, ch) in romaji_display.chars().enumerate() {
        let style = if i < typed_len && state.config.color_mode != ColorMode::Monochrome {
            if is_prefix {
                Style::default().fg(Color::Green)
            } else {
                Style::default().fg(Color::Red)
            }
        } else if i == typed_len && state.config.color_mode == ColorMode::GreenYellow {
            Style::default().fg(Color::Yellow)
        } else {
            Style::default()
        };
        romaji_spans.push(Span::styled(ch.to_string(), style));
    }

    let lines = vec![
        Spans::from(Span::raw(state.target.clone())),
        Spans::from(hiragana_spans),
        Spans::from(romaji_spans),
    ];

    let base_block = Block::default().borders(Borders::ALL);
    let block = match state.typed_status.status_color() {
        Some(c) => {
            let s = Style::default().fg(c);
            base_block.title(Span::styled("Target", s)).border_style(s)
        }
        None => base_block.title("Target"),
    };
    Paragraph::new(lines).block(block).alignment(state.config.alignment_mode.to_alignment())
}

/// ユーザが入力したテキスト領域を構築する。`is_valid` は現在の入力が有効か。
fn build_typed_paragraph(state: &GameState, is_valid: bool) -> Paragraph<'static> {
    let char_color = if is_valid { Color::Green } else { Color::Red };
    let mut spans: Vec<Span> = state
        .typed
        .chars()
        .map(|c| Span::styled(c.to_string(), Style::default().fg(char_color)))
        .collect();
    spans.push(Span::styled("_", Style::default().fg(Color::Yellow)));
    let base_block = Block::default().borders(Borders::ALL).title("Typed");
    let block = match state.typed_status.status_color() {
        Some(c) => base_block.style(Style::default().fg(c)),
        None => base_block,
    };
    Paragraph::new(Spans::from(spans)).block(block).alignment(state.config.alignment_mode.to_alignment())
}
