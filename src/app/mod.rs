use std::error::Error;
use std::fs::OpenOptions;
use std::io::Stdout;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event as CEvent, KeyEventKind};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::config_io::load_config_from_file;
use crate::game::{
    Config, GameState, Problem, TypedStatus,
    load_problems, pick_problem,
};
use rand::seq::SliceRandom;
use rand::thread_rng;
use crate::romaji::{build_hiragana_units, build_pattern_tree, candidate_display, validate_input};

mod input;
mod render;
mod fs;

pub(crate) type Term = Terminal<CrosstermBackend<Stdout>>;

pub(crate) const MENU_ITEMS: [&str; 4] = ["PLAY", "SCORE", "CONFIG", "QUIT"];
pub(crate) const MENU_EMOJIS: [&str; 4] = ["🎮", "📊", "⚙️", "🚪"];
pub(crate) const CONFIG_ITEMS: [&str; 5] = ["Mode", "Display", "Color", "Align", "Countdown"];

// 固定サイズ表示用のデフォルト
pub(crate) const MENU_BOX_WIDTH: u16 = 40;
pub(crate) const MENU_BOX_HEIGHT: u16 = 11;
pub(crate) const CONFIG_BOX_WIDTH: u16 = 60;
pub(crate) const CONFIG_BOX_HEIGHT: u16 = 19;
pub(crate) const CONFIG_BOX_HEIGHT_EXTRA: u16 = CONFIG_BOX_HEIGHT + 6;
pub(crate) const SCORE_TABS: [&str; 4] = ["All", "Light", "Medium", "Heavy"];

// ── Game: ゲームロジック ──────────────────────────────────────────────────────

/// ゲームロジックを保持する構造体。
/// 問題データ・ゲーム状態の管理と入力処理を担う。
pub struct Game {
    pub problems: Vec<Problem>,
    pub state: GameState,
    pub duration_secs: i64,
    pub problems_path: String,
    pub used_problem_indices: Vec<usize>,
}

// ── App: アプリ全体の設定保持と描画 ──────────────────────────────────────────

/// アプリ全体の画面管理・設定・描画を担う構造体。
/// ゲームロジックは `game` フィールドに委譲する。
pub struct App {
    pub game: Game,
    pub terminal: Term,
    pub(super) tick_rate: Duration,
    pub(super) last_tick: Instant,
    pub(super) countdown_until: Option<Instant>,
    pub current_screen: Screen,
    pub(super) menu_index: usize,
    pub config_index: usize,
    pub pending_config: Config,
    pub(super) should_quit: bool,
    pub(super) rat_count: usize,
    pub(super) result_choice: usize,
    pub(super) scores_choice: usize,
    pub(super) scores_tab_index: usize,
    pub(super) scores_scroll: usize,
    pub(super) name_input_active: bool,
    pub(super) result_name: String,
}

#[derive(PartialEq, Copy, Clone)]
pub enum Screen {
    Menu,
    Playing,
    Scores,
    Result,
    Config,
}

// ── impl App ─────────────────────────────────────────────────────────────────

impl App {
    pub fn new(problems_path: &str) -> Result<Self, Box<dyn Error>> {
        let terminal = Self::init_terminal()?;
        // Ensure default problems.csv exists in app config dir on first run
        let _ = fs::ensure_default_problems();
        let config_path = fs::config_file_path("config.toml").unwrap_or_else(|_| PathBuf::from("config.toml"));
        let config = match load_config_from_file(config_path.to_string_lossy().as_ref()) {
            Ok(c) => c,
            Err(_) => Config::default(),
        };
        let game = Game::new(problems_path, config.clone())?;
        let countdown_until = if config.do_countdown {
            Some(Instant::now() + Duration::from_secs(3))
        } else {
            None
        };
        Ok(App {
            game,
            terminal,
            tick_rate: Duration::from_millis(100),
            last_tick: Instant::now(),
            countdown_until,
            current_screen: Screen::Menu,
            menu_index: 0,
            config_index: 0,
            pending_config: config,
            should_quit: false,
            rat_count: 0,
            result_choice: 0,
            scores_choice: 0,
            scores_tab_index: 0,
            scores_scroll: 0,
            name_input_active: false,
            result_name: String::new(),
        })
    }

    pub fn run(&mut self) -> Result<(), Box<dyn Error>> {
        loop {
            self.game.update_flash_status();
            self.render()?;

            let timeout = self
                .tick_rate
                .checked_sub(self.last_tick.elapsed())
                .unwrap_or_default();

            if event::poll(timeout)?
                && let CEvent::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
            {
                match self.current_screen {
                    Screen::Menu => self.handle_menu_key(key.code)?,
                    Screen::Playing => self.handle_playing_key(key.code),
                    Screen::Result => self.handle_result_key(key.code)?,
                    Screen::Scores => self.handle_scores_key(key.code)?,
                    Screen::Config => self.handle_config_key(key.code)?,
                }
            }

            if self.should_quit {
                break;
            }

            if self.last_tick.elapsed() >= self.tick_rate {
                let now = Instant::now();
                if let Some(until) = self.countdown_until {
                    if now >= until {
                        self.countdown_until = None;
                        self.game.state.started_at = Instant::now();
                    }
                } else if self.current_screen == Screen::Playing {
                    let elapsed = self.game.state.started_at.elapsed().as_secs() as i64;
                    self.game.state.remaining = self.game.duration_secs.saturating_sub(elapsed);
                    if self.game.state.remaining <= 0 {
                        self.current_screen = Screen::Result;
                        self.result_choice = 0;
                    }
                }
                self.rat_count += 1;
                if self.rat_count >= self.terminal.size()?.width.saturating_sub(35) as usize {
                    self.rat_count = 0;
                }
                self.last_tick = now;
            }
        }

        Ok(())
    }

    /// 端末を初期化して `Terminal` を返す。alternate screen を有効化する。
    pub fn init_terminal() -> Result<Term, Box<dyn Error>> {
        let mut stdout = std::io::stdout();
        crossterm::terminal::enable_raw_mode()?;
        crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;
        crossterm::execute!(stdout, crossterm::event::EnableMouseCapture)?;
        crossterm::execute!(stdout, crossterm::cursor::Hide)?;
        let backend = CrosstermBackend::new(stdout);
        Ok(Terminal::new(backend)?)
    }

    /// ターミナルを復元する。ゲーム終了前に必ず呼び出す。
    pub fn cleanup(&mut self) -> Result<(), Box<dyn Error>> {
        let mut stdout = std::io::stdout();
        crossterm::execute!(stdout, crossterm::event::DisableMouseCapture)?;
        crossterm::execute!(stdout, crossterm::terminal::LeaveAlternateScreen)?;
        crossterm::execute!(stdout, crossterm::cursor::Show)?;
        crossterm::terminal::disable_raw_mode()?;
        Ok(())
    }

    pub(super) fn save_score_with_name(&self, name: &str) -> Result<(), Box<dyn Error>> {
        let path = if let Some(ref p) = self.game.state.config.scores_file_path {
            PathBuf::from(p)
        } else {
            fs::config_file_path("ratyping_scores.csv").unwrap_or_else(|_| PathBuf::from("ratyping_scores.csv"))
        };
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let mut wtr = csv::Writer::from_writer(file);
        let mode = self.game.state.config.game_mode.to_string();
        let score = (self.game.state.correct - self.game.state.mistakes).to_string();
        let typing_speed = (self.game.state.correct as f64) / self.game.duration_secs as f64;
        let typing_speed = format!("{:.2}", typing_speed);
        let jst = chrono::FixedOffset::east_opt(9 * 3600).expect("valid offset");
        let ts = chrono::Utc::now()
            .with_timezone(&jst)
            .format("%Y-%m-%dT%H:%M:%S%:z")
            .to_string();
        wtr.write_record(&[name, &mode, &score, &typing_speed, &ts])?;
        wtr.flush()?;
        Ok(())
    }
}

// ── impl Game ─────────────────────────────────────────────────────────────────

impl Game {
    pub fn new(problems_path: &str, config: Config) -> Result<Self, Box<dyn Error>> {
        // If a user-provided problems.csv exists in the app config dir, prefer it.
        let app_problems_path = fs::config_file_path("problems.csv").unwrap_or_else(|_| PathBuf::from(problems_path));
        let chosen_path = if app_problems_path.exists() {
            app_problems_path
        } else {
            PathBuf::from(problems_path)
        };
        let chosen_path_str = chosen_path.to_string_lossy().into_owned();
        let problems = load_problems(&chosen_path_str, config.game_mode)?;
        let duration_secs = config.game_mode.time_in_seconds() as i64;
        let state = build_initial_state(&problems, duration_secs, config);
        let mut game = Game {
            problems,
            state,
            duration_secs,
            problems_path: chosen_path_str,
            used_problem_indices: Vec::new(),
        };
        // mark initial problem as used if it matches one from the loaded problems
        if let Some(idx) = game.problems.iter().position(|p| {
            p.display == game.state.target && p.hiragana == game.state.target_hiragana
        }) {
            game.used_problem_indices.push(idx);
        }
        Ok(game)
    }

    /// 新しいプレイを開始する。状態をリセットして最初の問題を設定する。
    pub fn start(&mut self) {
        self.state = build_initial_state(&self.problems, self.duration_secs, self.state.config.clone());
        self.state.started_at = Instant::now();
        self.used_problem_indices.clear();
        if let Some(idx) = self.problems.iter().position(|p| {
            p.display == self.state.target && p.hiragana == self.state.target_hiragana
        }) {
            self.used_problem_indices.push(idx);
        }
    }

    /// 難易度変更などで問題を再読み込みし、`duration_secs` も更新する。
    pub fn reload_problems(&mut self) -> Result<(), Box<dyn Error>> {
        // When reloading, allow overriding by app config dir `problems.csv` if present;
        // otherwise use the stored `problems_path`.
        let app_problems = fs::config_file_path("problems.csv").unwrap_or_else(|_| PathBuf::from(&self.problems_path));
        let path_to_use = if app_problems.exists() { app_problems } else { PathBuf::from(&self.problems_path) };
        self.problems = load_problems(path_to_use.to_string_lossy().as_ref(), self.state.config.game_mode)?;
        self.duration_secs = self.state.config.game_mode.time_in_seconds() as i64;
        self.state.remaining = self.duration_secs;
        // reload clears used set because problems changed
        self.used_problem_indices.clear();
        Ok(())
    }

    /// フラッシュ状態（正誤判定の色）を一定時間後にリセットする。
    pub fn update_flash_status(&mut self) {
        const FLASH: Duration = Duration::from_millis(100);
        match self.state.typed_status {
            TypedStatus::Clear(t) | TypedStatus::Mistake(t) => {
                if Instant::now().duration_since(t) > FLASH {
                    self.state.typed_status = TypedStatus::Normal;
                }
            }
            TypedStatus::Normal => {}
        }
    }

    /// ユーザ入力の文字を処理する。正誤判定して状態を更新する。
    pub fn handle_char(&mut self, c: char) {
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
        // choose a random problem not used in this playthrough; if none left, reset used list
        let total = self.problems.len();
        if total == 0 {
            return;
        }
        let mut candidates: Vec<usize> = (0..total)
            .filter(|i| !self.used_problem_indices.contains(i))
            .collect();
        if candidates.is_empty() {
            // reset used list and allow all problems again
            self.used_problem_indices.clear();
            candidates = (0..total).collect();
        }
        let mut rng = thread_rng();
        if let Some(&chosen_idx) = candidates.choose(&mut rng) {
            let p = &self.problems[chosen_idx];
            self.state.target = p.display.clone();
            let units = build_hiragana_units(&p.hiragana);
            self.state.pattern_tree = build_pattern_tree(&units);
            self.state.target_units = units;
            self.state.target_hiragana = p.hiragana.clone();
            self.state.current_unit_index = 0;
            self.state.target_romaji = candidate_display(&self.state.pattern_tree, "");
            self.used_problem_indices.push(chosen_idx);
        }
    }
}

// ── 初期化ヘルパー ─────────────────────────────────────────────────────────────

/// 指定した問題集合と制限時間、及び `Config` から初期の `GameState` を構築する。
pub(super) fn build_initial_state(problems: &[Problem], duration_secs: i64, config: Config) -> GameState {
    let (display, hiragana) = pick_problem(problems)
        .unwrap_or_else(|| ("テスト".to_string(), "てすと".to_string()));

    let units = build_hiragana_units(&hiragana);
    let pattern_tree = build_pattern_tree(&units);
    let romaji = candidate_display(&pattern_tree, "");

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
        config,
    }
}
