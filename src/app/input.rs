use std::error::Error;
use std::time::{Duration, Instant};
use std::path::PathBuf;

use crossterm::event::KeyCode;

use crate::config_io::save_config_to_file;

use super::{App, CONFIG_ITEMS, MENU_ITEMS, Screen};

impl App {
    pub(super) fn handle_menu_key(&mut self, code: KeyCode) -> Result<(), Box<dyn Error>> {
        match code {
            KeyCode::Esc => self.should_quit = true,
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                if self.menu_index > 0 {
                    self.menu_index -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                if self.menu_index < MENU_ITEMS.len() - 1 {
                    self.menu_index += 1;
                }
            }
            KeyCode::Enter => match MENU_ITEMS[self.menu_index] {
                "PLAY" => {
                    self.current_screen = Screen::Playing;
                    self.game.start();
                    self.countdown_until = if self.game.state.config.do_countdown {
                        Some(Instant::now() + Duration::from_secs(3))
                    } else {
                        None
                    };
                }
                "SCORE" => self.current_screen = Screen::Scores,
                "CONFIG" => {
                    self.pending_config = self.game.state.config.clone();
                    self.config_index = 0;
                    self.current_screen = Screen::Config;
                }
                "QUIT" => self.should_quit = true,
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    pub(super) fn handle_playing_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => self.current_screen = Screen::Menu,
            KeyCode::Char(c) => {
                if self.countdown_until.is_none() {
                    self.game.handle_char(c);
                }
            }
            _ => {}
        }
    }

    pub(super) fn handle_config_key(&mut self, code: KeyCode) -> Result<(), Box<dyn Error>> {
        match code {
            KeyCode::Esc => {
                self.pending_config = self.game.state.config.clone();
                self.current_screen = Screen::Menu;
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                if self.config_index > 0 {
                    self.config_index -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                let extra = if let crate::game::GameMode::Custom(_, _, _) = self.pending_config.game_mode { 3 } else { 0 };
                let total = CONFIG_ITEMS.len() + extra + 2; // + OK + Cancel
                if self.config_index + 1 < total {
                    self.config_index += 1;
                }
            }
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('H') => {
                let extra = if let crate::game::GameMode::Custom(_, _, _) = self.pending_config.game_mode { 3 } else { 0 };
                if self.config_index < CONFIG_ITEMS.len() + extra {
                    self.change_config(self.config_index, false);
                }
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('L') => {
                let extra = if let crate::game::GameMode::Custom(_, _, _) = self.pending_config.game_mode { 3 } else { 0 };
                if self.config_index < CONFIG_ITEMS.len() + extra {
                    self.change_config(self.config_index, true);
                } else if self.config_index == CONFIG_ITEMS.len() + extra {
                    self.apply_pending_config()?;
                } else if self.config_index == CONFIG_ITEMS.len() + extra + 1 {
                    self.pending_config = self.game.state.config.clone();
                    self.current_screen = Screen::Menu;
                }
            }
            KeyCode::Enter => {
                let extra = if let crate::game::GameMode::Custom(_, _, _) = self.pending_config.game_mode { 3 } else { 0 };
                if self.config_index == CONFIG_ITEMS.len() + extra {
                    self.apply_pending_config()?;
                } else if self.config_index == CONFIG_ITEMS.len() + extra + 1 {
                    self.pending_config = self.game.state.config.clone();
                    self.current_screen = Screen::Menu;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn handle_result_key(&mut self, code: KeyCode) -> Result<(), Box<dyn Error>> {
        if self.name_input_active {
            return self.handle_name_input_key(code);
        }

        match code {
            KeyCode::Esc => {
                self.current_screen = Screen::Menu;
            }
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('H') => {
                if self.result_choice > 0 {
                    self.result_choice -= 1;
                }
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('L') => {
                if self.result_choice < 1 {
                    self.result_choice += 1;
                }
            }
            KeyCode::Enter => {
                if self.result_choice == 0 {
                    self.name_input_active = true;
                    self.result_name = self.game.state.config.last_player_name.clone();
                } else {
                    self.current_screen = Screen::Menu;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn handle_scores_key(&mut self, code: KeyCode) -> Result<(), Box<dyn Error>> {
        match code {
            KeyCode::Esc => {
                self.current_screen = Screen::Menu;
            }
            KeyCode::Left | KeyCode::Char('h') | KeyCode::Char('H') => {
                if self.scores_tab_index > 0 {
                    self.scores_tab_index -= 1;
                    self.scores_scroll = 0;
                }
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Char('L') => {
                if self.scores_tab_index + 1 < super::SCORE_TABS.len() {
                    self.scores_tab_index += 1;
                    self.scores_scroll = 0;
                }
            }
            KeyCode::Up | KeyCode::Char('k') | KeyCode::Char('K') => {
                if self.scores_scroll > 0 {
                    self.scores_scroll -= 1;
                }
            }
            KeyCode::Down | KeyCode::Char('j') | KeyCode::Char('J') => {
                // scrolling bounds are enforced in render where we know available rows
                self.scores_scroll = self.scores_scroll.saturating_add(1);
            }
            KeyCode::PageUp => {
                if self.scores_scroll > 10 { self.scores_scroll -= 10; } else { self.scores_scroll = 0; }
            }
            KeyCode::PageDown => {
                self.scores_scroll = self.scores_scroll.saturating_add(10);
            }
            KeyCode::Enter => {
                // OK -> back to menu
                self.current_screen = Screen::Menu;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_name_input_key(&mut self, code: KeyCode) -> Result<(), Box<dyn Error>> {
        match code {
            KeyCode::Esc => {
                self.name_input_active = false;
            }
            KeyCode::Backspace => {
                self.result_name.pop();
            }
            KeyCode::Enter => {
                let name = if self.result_name.trim().is_empty() {
                    "John Doe".to_string()
                } else {
                    self.result_name.clone()
                };
                self.save_score_with_name(&name)?;
                // persist last player name to config
                self.game.state.config.last_player_name = name.clone();
                let cfg_path = super::fs::config_file_path("config.toml").unwrap_or_else(|_| PathBuf::from("config.toml"));
                save_config_to_file(cfg_path.to_string_lossy().as_ref(), &self.game.state.config)?;
                self.name_input_active = false;
                self.current_screen = Screen::Menu;
            }
            KeyCode::Char(c) => {
                if self.result_name.len() < 20 {
                    self.result_name.push(c);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// `pending_config` を `state.config` に適用し、必要であれば問題を再読み込みする。
    pub(super) fn apply_pending_config(&mut self) -> Result<(), Box<dyn Error>> {
        let old_mode = self.game.state.config.game_mode;
        self.game.state.config = self.pending_config.clone();
        if self.game.state.config.game_mode != old_mode {
            self.game.reload_problems()?;
        }
        let cfg_path = super::fs::config_file_path("config.toml").unwrap_or_else(|_| PathBuf::from("config.toml"));
        save_config_to_file(cfg_path.to_string_lossy().as_ref(), &self.game.state.config)?;
        self.current_screen = Screen::Menu;
        Ok(())
    }

    /// 設定を変更する。`index` は `CONFIG_ITEMS` のインデックス、`increase` は右操作を表す。
    fn change_config(&mut self, index: usize, increase: bool) {
        use crate::game::{AlignMode, ColorMode, DisplayMode, GameMode};
        match index {
            0 => {
                self.pending_config.game_mode = if increase {
                    match self.pending_config.game_mode {
                        GameMode::Light => GameMode::Medium,
                        GameMode::Medium => GameMode::Heavy,
                        GameMode::Heavy => GameMode::Custom(60, 3, 12),
                        GameMode::Custom(_, _, _) => GameMode::Light,
                    }
                } else {
                    match self.pending_config.game_mode {
                        GameMode::Light => GameMode::Custom(60, 3, 12),
                        GameMode::Medium => GameMode::Light,
                        GameMode::Heavy => GameMode::Medium,
                        GameMode::Custom(_, _, _) => GameMode::Heavy,
                    }
                };
            }
            1 => {
                self.pending_config.display_mode = match self.pending_config.display_mode {
                    DisplayMode::OneBlock => DisplayMode::TwoBlocks,
                    DisplayMode::TwoBlocks => DisplayMode::OneBlock,
                };
            }
            2 => {
                self.pending_config.color_mode = if increase {
                    match self.pending_config.color_mode {
                        ColorMode::Monochrome => ColorMode::Green,
                        ColorMode::Green => ColorMode::GreenYellow,
                        ColorMode::GreenYellow => ColorMode::Monochrome,
                    }
                } else {
                    match self.pending_config.color_mode {
                        ColorMode::Monochrome => ColorMode::GreenYellow,
                        ColorMode::Green => ColorMode::Monochrome,
                        ColorMode::GreenYellow => ColorMode::Green,
                    }
                };
            }
            3 => {
                self.pending_config.alignment_mode = match self.pending_config.alignment_mode {
                    AlignMode::Left => AlignMode::Center,
                    AlignMode::Center => AlignMode::Left,
                };
            }
            4 => {
                self.pending_config.do_countdown = !self.pending_config.do_countdown;
            }
            // Custom fields: indices 5.. are dynamic; index 5 = time, 6 = min, 7 = max
            5 => {
                if let crate::game::GameMode::Custom(ref mut t, _, _) = self.pending_config.game_mode {
                    if increase {
                        *t = (*t).saturating_add(5).min(180);
                    } else {
                        *t = (*t).saturating_sub(5).max(30);
                    }
                }
            }
            6 => {
                if let crate::game::GameMode::Custom(_, ref mut min, ref mut max) = self.pending_config.game_mode {
                    if increase {
                        *min = (*min + 1).min(12);
                        if *min > *max { *max = *min; }
                    } else {
                        *min = (*min).saturating_sub(1).max(3);
                    }
                }
            }
            7 => {
                if let crate::game::GameMode::Custom(_, ref mut min, ref mut max) = self.pending_config.game_mode {
                    if increase {
                        *max = (*max + 1).min(12);
                    } else {
                        *max = (*max).saturating_sub(1).max(3);
                        if *max < *min { *min = *max; }
                    }
                }
            }
            _ => {}
        }
    }
}
