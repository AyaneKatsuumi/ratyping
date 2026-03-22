use std::error::Error;
use std::fmt;
use std::fs::File;
use std::io::BufReader;
use std::time::Instant;

use csv::ReaderBuilder;
use rand::seq::SliceRandom;

use ratatui::layout::Alignment;
use ratatui::style::Color;

use crate::romaji::PatternNode;

/// CSV から読み込んだ一問分のデータ。
pub struct Problem {
    pub display: String,
    pub hiragana: String,
}

#[derive(PartialEq, Copy, Clone)]
pub enum GameMode {
    Light,
    Medium,
    Heavy,
    Custom(usize, usize, usize),
}

impl GameMode {
    /// `GameMode` に対応するひらがな長の範囲を返す。
    pub fn hiragana_len_range(&self) -> (usize, usize) {
        match self {
            GameMode::Light => (3, 8),
            GameMode::Medium => (4, 10),
            GameMode::Heavy => (6, 12),
            GameMode::Custom(_, min, max) => (*min, *max),
        }
    }

    /// `GameMode` に対応する制限時間（秒）を返す。
    pub fn time_in_seconds(&self) -> usize {
        match self {
            GameMode::Light => 60,
            GameMode::Medium => 90,
            GameMode::Heavy => 120,
            GameMode::Custom(time, _, _) => *time,
        }
    }
}

impl fmt::Display for GameMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            GameMode::Light => "Light",
            GameMode::Medium => "Medium",
            GameMode::Heavy => "Heavy",
            GameMode::Custom(_, _, _) => "Custom",
        })
    }
}

#[derive(PartialEq, Copy, Clone)]
pub enum DisplayMode {
    OneBlock,
    TwoBlocks,
}

#[derive(PartialEq, Copy, Clone)]
pub enum ColorMode {
    Monochrome,
    Green,
    GreenYellow,
}

#[derive(PartialEq, Copy, Clone)]
pub enum AlignMode {
    Left,
    Center,
}

impl AlignMode {
    /// `AlignMode` を `ratatui::layout::Alignment` に変換する。
    pub fn to_alignment(&self) -> Alignment {
        match self {
            AlignMode::Left => Alignment::Left,
            AlignMode::Center => Alignment::Center,
        }
    }
}

pub enum TypedStatus {
    Normal,
    Mistake(Instant),
    Clear(Instant),
}

impl TypedStatus {
    /// `TypedStatus` に対応するフラッシュカラーを返す。
    pub fn status_color(&self) -> Option<Color> {
        match self {
            TypedStatus::Mistake(_) => Some(Color::Red),
            TypedStatus::Clear(_) => Some(Color::Green),
            TypedStatus::Normal => None,
        }
    }
}

/// ゲーム進行中の状態スナップショット。
pub struct GameState {
    pub target: String,
    pub target_romaji: String,
    pub target_hiragana: String,
    pub target_units: Vec<String>,
    pub pattern_tree: PatternNode,
    pub typed: String,
    pub current_unit_index: usize,
    pub correct: i32,
    pub mistakes: i32,
    pub remaining: i64,
    pub started_at: Instant,
    pub typed_status: TypedStatus,
    pub config: Config,
}

#[derive(Clone)]
pub struct Config {
    pub do_countdown: bool,
    pub game_mode: GameMode,
    pub display_mode: DisplayMode,
    pub color_mode: ColorMode,
    pub alignment_mode: AlignMode,
    pub last_player_name: String,
    pub scores_file_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            do_countdown: true,
            game_mode: GameMode::Medium,
            display_mode: DisplayMode::TwoBlocks,
            color_mode: ColorMode::GreenYellow,
            alignment_mode: AlignMode::Center,
            last_player_name: String::new(),
            scores_file_path: None,
        }
    }
}


/// CSV ファイルからすべての問題を読み込む。
pub fn load_problems(path: &str, mode: GameMode) -> Result<Vec<Problem>, Box<dyn Error>> {
    let file = File::open(path)?;
    let reader = BufReader::new(file);
    let mut csv_reader = ReaderBuilder::new().has_headers(false).from_reader(reader);
    let (min_len, max_len) = mode.hiragana_len_range();

    let mut problems = Vec::new();
    for result in csv_reader.records() {
        let record = result?;
        if record.len() < 2 {
            continue;
        }
        let display = record[0].to_string();
        let hiragana = record[1].to_string();
        let char_count = hiragana.chars().count();
        if char_count >= min_len && char_count <= max_len {
            problems.push(Problem { display, hiragana });
        }
    }
    Ok(problems)
}

/// 問題をランダムに 1 問選ぶ。
pub fn pick_problem(problems: &[Problem]) -> Option<(String, String)> {
    let mut rng = rand::thread_rng();
    problems
        .choose(&mut rng)
        .map(|p| (p.display.clone(), p.hiragana.clone()))
}
