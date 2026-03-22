use std::error::Error;
use std::fs;

use serde::{Deserialize, Serialize};

use crate::game::{AlignMode, ColorMode, Config, DisplayMode, GameMode};

/// 設定ファイル用のシリアライズ可能な表現。
#[derive(Serialize, Deserialize, Debug)]
struct ConfigFile {
    pub mode: String,
    pub custom_time: Option<usize>,
    pub custom_min: Option<usize>,
    pub custom_max: Option<usize>,
    pub display: String,
    pub color: String,
    pub align: String,
    pub countdown: bool,
    pub last_player_name: Option<String>,
}

#[derive(Serialize, Deserialize, Debug)]
struct FileConfig {
    #[serde(alias = "score_file_path")]
    pub scores_file_path: Option<String>,
}

impl From<Config> for ConfigFile {
    fn from(c: Config) -> Self {
        let (mode, custom_time, custom_min, custom_max) = match c.game_mode {
            GameMode::Light => ("Light".to_string(), None, None, None),
            GameMode::Medium => ("Medium".to_string(), None, None, None),
            GameMode::Heavy => ("Heavy".to_string(), None, None, None),
            GameMode::Custom(t, min, max) => ("Custom".to_string(), Some(t), Some(min), Some(max)),
        };
        let display = match c.display_mode {
            DisplayMode::OneBlock => "OneBlock".to_string(),
            DisplayMode::TwoBlocks => "TwoBlocks".to_string(),
        };
        let color = match c.color_mode {
            ColorMode::Monochrome => "Monochrome".to_string(),
            ColorMode::Green => "Green".to_string(),
            ColorMode::GreenYellow => "GreenYellow".to_string(),
        };
        let align = match c.alignment_mode {
            AlignMode::Left => "Left".to_string(),
            AlignMode::Center => "Center".to_string(),
        };
        ConfigFile {
            mode,
            custom_time,
            custom_min,
            custom_max,
            display,
            color,
            align,
            countdown: c.do_countdown,
            last_player_name: (!c.last_player_name.is_empty()).then_some(c.last_player_name),
        }
    }
}

impl TryFrom<ConfigFile> for Config {
    type Error = Box<dyn Error>;
    fn try_from(cf: ConfigFile) -> Result<Self, Self::Error> {
        let game_mode = match cf.mode.as_str() {
            "Light" => GameMode::Light,
            "Medium" => GameMode::Medium,
            "Heavy" => GameMode::Heavy,
            "Custom" => {
                let t = cf.custom_time.unwrap_or(60);
                let min = cf.custom_min.unwrap_or(3);
                let max = cf.custom_max.unwrap_or(12);
                GameMode::Custom(t, min, max)
            }
            other => {
                return Err(format!("unknown mode: {}", other).into());
            }
        };

        let display_mode = match cf.display.as_str() {
            "OneBlock" => DisplayMode::OneBlock,
            "TwoBlocks" => DisplayMode::TwoBlocks,
            other => return Err(format!("unknown display: {}", other).into()),
        };

        let color_mode = match cf.color.as_str() {
            "Monochrome" => ColorMode::Monochrome,
            "Green" => ColorMode::Green,
            "GreenYellow" => ColorMode::GreenYellow,
            other => return Err(format!("unknown color: {}", other).into()),
        };

        let align_mode = match cf.align.as_str() {
            "Left" => AlignMode::Left,
            "Center" => AlignMode::Center,
            other => return Err(format!("unknown align: {}", other).into()),
        };

        Ok(Config {
            do_countdown: cf.countdown,
            game_mode,
            display_mode,
            color_mode,
            alignment_mode: align_mode,
            last_player_name: cf.last_player_name.unwrap_or_default(),
            scores_file_path: None,
        })
    }
}

/// 指定パスから `config.toml` を読み込む。
pub fn load_config_from_file(path: &str) -> Result<Config, Box<dyn Error>> {
    let s = fs::read_to_string(path)?;
    let value: toml::Value = toml::from_str(&s)?;
    // Try to read [Game] section; if missing, start from default config but still try to read [File]
    let mut cfg = if let Some(game_table) = value.get("Game") {
        let cf: ConfigFile = game_table.clone().try_into()?;
        Config::try_from(cf)?
    } else {
        Config::default()
    };

    // If [File] section present, read scores_file_path (accepts both scores_file_path and score_file_path)
    if let Some(file_table) = value.get("File") {
        let fc: FileConfig = file_table.clone().try_into()?;
        cfg.scores_file_path = fc.scores_file_path;
    }
    Ok(cfg)
}

/// 指定パスに `config.toml` を上書き保存する。
pub fn save_config_to_file(path: &str, cfg: &Config) -> Result<(), Box<dyn Error>> {
    let cf: ConfigFile = cfg.clone().into();

    // Prepare Game table
    let mut table = toml::map::Map::new();
    table.insert("Game".to_string(), toml::Value::try_from(cf)?);

    // Preserve existing [File] section if present; otherwise write from cfg if available
    let file_value_opt: Option<toml::Value> = if std::path::Path::new(path).exists() {
        match fs::read_to_string(path) {
            Ok(s) => match toml::from_str::<toml::Value>(&s) {
                Ok(v) => v.get("File").cloned(),
                Err(_) => None,
            },
            Err(_) => None,
        }
    } else {
        None
    };

    if let Some(file_value) = file_value_opt {
        table.insert("File".to_string(), file_value);
    } else {
        let fc = FileConfig { scores_file_path: cfg.scores_file_path.clone() };
        // Only insert File section if we have something to write (avoid creating empty section)
        if fc.scores_file_path.is_some() {
            table.insert("File".to_string(), toml::Value::try_from(fc)?);
        }
    }

    let doc = toml::Value::Table(table);
    let s = toml::to_string_pretty(&doc)?;
    fs::write(path, s)?;
    Ok(())
}
