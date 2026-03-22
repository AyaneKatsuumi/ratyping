use std::error::Error;
use std::time::Instant;
use std::path::PathBuf;

use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Span, Spans};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Tabs};
use tui_banner::Banner;
use unicode_width::UnicodeWidthStr;

use crate::game::{AlignMode, ColorMode, DisplayMode, GameMode, GameState};
use crate::romaji::{candidate_display, validate_input};
use crate::tui::centered_rect;

use super::{App, CONFIG_ITEMS, CONFIG_BOX_HEIGHT, CONFIG_BOX_WIDTH, MENU_BOX_HEIGHT, CONFIG_BOX_HEIGHT_EXTRA, MENU_BOX_WIDTH, MENU_EMOJIS, MENU_ITEMS, Screen};

type AppFrame<'a> = ratatui::Frame<'a, ratatui::backend::CrosstermBackend<std::io::Stdout>>;

// ── impl App: 描画ルーティング ─────────────────────────────────────────────────

impl App {
    pub fn render(&mut self) -> Result<(), Box<dyn Error>> {
        match self.current_screen {
            Screen::Menu => self.render_menu(),
            Screen::Scores => self.render_scores(),
            Screen::Config => self.render_config(),
            Screen::Playing => self.render_playing(),
            Screen::Result => self.render_result(),
        }
    }

    fn render_menu(&mut self) -> Result<(), Box<dyn Error>> {
        let menu_index = self.menu_index;
        let rat_count = self.rat_count;
        self.terminal.draw(|f| {
            let size = f.size();

            // バナーを中央に描画
            let banner_str = Banner::new("RATYPING")
                .expect("create banner")
                .style(tui_banner::Style::NeonCyber)
                .render();
            let lines: Vec<Spans> = banner_str.lines().map(|l| ansi_line_to_spans(l)).collect();
            let banner_height = lines.len().max(1) as u16;
            let banner_rect = Rect::new(size.x, size.y.saturating_add(2), size.width, banner_height);
            f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), banner_rect);

            // ラットのアスキーアートをバナー直下に表示
            let mouse_frames: Vec<Vec<&str>> = vec![
                vec![
                    "           ..----.._    _",
                    "            .' .--.    \"-.(O)_",
                    "'-.__.-'\"'=:|  ,  _)_ \\__ .   \\'-..",
                    "             ''------'---''---'-\"",
                ],
                vec![
                    "           ..----.._    _",
                    "_       _     .' .--.    \"-.(O)_  ",
                    " `-----' `=:|  ,  _)_ \\__ .   \\'-..",
                    "             ''------'---''---'-\"",
                ],
                vec![
                    "           ..----.._    _",
                    "           .' .--.    \"-.(O)_",
                    "`---------=:|  ,  _)_ \\__ .   \\'-..",
                    "             ''------'---''---'-\"",
                ],
                vec![
                    "           ..----.._    _",
                    "   __         .' .--.    \"-.(O)_  ",
                    ".-'  '-._.=:|  ,  _)_ \\__ .   \\'-..",
                    "             ''------'---''---'-\"",
                ],
                vec![
                    "           ..----.._    _",
                    "           .' .--.    \"-.(O)_",
                    "`---------=:|  ,  _)_ \\__ .   \\'-..",
                    "             ''------'---''---'-\"",
                ],
            ];
            let frame_idx = (rat_count / 2) % mouse_frames.len();
            let mouse_spans: Vec<Spans> = mouse_frames[frame_idx]
                .iter()
                .map(|l| Spans::from(Span::styled(l.to_string(), Style::default().fg(Color::Gray))))
                .collect();
            let mouse_h = mouse_spans.len().max(1) as u16;
            let mouse_y = banner_rect.y.saturating_add(banner_height) + 1;
            let mouse_rect = Rect::new(rat_count as u16, mouse_y, 35, mouse_h);
            f.render_widget(Paragraph::new(mouse_spans).alignment(Alignment::Center), mouse_rect);

            // メニューボックス
            let area = crate::tui::centered_rect_fixed(MENU_BOX_WIDTH, MENU_BOX_HEIGHT, f.size());
            let count = MENU_ITEMS.len();
            let emoji_col_width = MENU_EMOJIS.iter().map(|e| e.width()).max().unwrap_or(0) + 1;
            let inner_x = area.x + 1;
            let inner_y = area.y + 1;
            let inner_width = area.width.saturating_sub(2) as usize;
            let inner_height = area.height.saturating_sub(2) as usize;

            f.render_widget(Clear, area);
            f.render_widget(Block::default().borders(Borders::ALL).title(" Main Menu "), area);

            let content_height = if count > 0 { (count * 2).saturating_sub(1) } else { 0 };
            let effective_inner_height = inner_height.saturating_sub(2);
            let start_offset = if effective_inner_height > content_height {
                (effective_inner_height - content_height) / 2
            } else {
                0
            };
            let base_y = inner_y + 1 + start_offset as u16;

            for (i, &label) in MENU_ITEMS.iter().enumerate() {
                let emoji = MENU_EMOJIS.get(i).copied().unwrap_or("");
                let emoji_width = emoji.width();
                let pad_after = emoji_col_width.saturating_sub(emoji_width).max(1);
                let combined = format!("{}{} [{}]", emoji, " ".repeat(pad_after), label);
                let combined_width = combined.width();
                let pad_left_h = if inner_width > combined_width { (inner_width - combined_width) / 2 } else { 0 };
                let pad_right_h = inner_width.saturating_sub(pad_left_h + combined_width);
                let padded = format!("{}{}{}", " ".repeat(pad_left_h), combined, " ".repeat(pad_right_h));
                let style = if i == menu_index {
                    Style::default().fg(Color::Black).bg(Color::White).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                let row = base_y + (i as u16) * 2;
                let rect = Rect::new(inner_x, row, inner_width.saturating_sub(1) as u16, 1);
                f.render_widget(
                    Paragraph::new(Spans::from(Span::styled(padded, style))).alignment(Alignment::Left),
                    rect,
                );
            }

            let row = base_y + MENU_ITEMS.len() as u16 * 2 + 4;
            f.render_widget(
                Paragraph::new(Spans::from(Span::raw("All Rights reserved © 2026 Ayane Katsuumi")))
                    .alignment(Alignment::Center),
                Rect::new(size.x, row, size.width, 1),
            );
        })?;
        Ok(())
    }

    fn render_scores(&mut self) -> Result<(), Box<dyn Error>> {
        // ratyping_scores.csv を読み込み、スコアで降順ソートして上位を表示する
        let mut records: Vec<(String, String, i64, String, String)> = Vec::new();
        // Use configured scores file path when provided; otherwise fallback to app config dir
        let scores_path = if let Some(ref p) = self.game.state.config.scores_file_path {
            PathBuf::from(p)
        } else {
            super::fs::config_file_path("ratyping_scores.csv").unwrap_or_else(|_| PathBuf::from("ratyping_scores.csv"))
        };
        if let Ok(mut rdr) = csv::ReaderBuilder::new().has_headers(false).from_path(&scores_path) {
            for result in rdr.records() {
                if let Ok(rec) = result {
                    let name = rec.get(0).unwrap_or("").to_string();
                    let mode = rec.get(1).unwrap_or("").to_string();
                    let score = rec.get(2).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0);
                    let speed = rec.get(3).unwrap_or("").to_string();
                    let ts_raw = rec.get(4).unwrap_or("").to_string();
                    let ts = match chrono::DateTime::parse_from_rfc3339(&ts_raw) {
                        Ok(dt) => dt.format("%Y/%m/%d %H:%M:%S").to_string(),
                        Err(_) => {
                            // fallback: try parsing with explicit format used when saving
                            if let Ok(dt2) = chrono::DateTime::parse_from_str(&ts_raw, "%Y-%m-%dT%H:%M:%S%:z") {
                                dt2.format("%Y/%m/%d %H:%M:%S").to_string()
                            } else {
                                ts_raw
                            }
                        }
                    };
                    records.push((name, mode, score, speed, ts));
                }
            }
        }

        // ソートはタブ選択に応じて後で行う（All は speed、それ以外は score）

        // 表示用行を作成（ヘッダ）
        let mut lines: Vec<Spans> = Vec::new();
        lines.push(Spans::from(Span::raw("")));
        let header = format!("{:>3}  {:<20} {:<8} {:>6} {:>8}  {}", "No", "Name", "Mode", "Score", "Speed", "Timestamp");
        lines.push(Spans::from(Span::styled(header, Style::default().add_modifier(Modifier::BOLD))));
        lines.push(Spans::from(Span::raw("")));

        // 描画（タブ + リスト + 下部に OK ボタン）
        self.terminal.draw(|f| {
            let area = centered_rect(80, 60, f.size());
            // タブ領域（上部） + リスト領域（その下）
            let tabs_h: u16 = 3;
            let list_h = area.height.saturating_sub(tabs_h + 2);
            let tabs_rect = Rect::new(area.x, area.y, area.width, tabs_h);
            let list_rect = Rect::new(area.x, area.y + tabs_h, area.width, list_h);

            // タブ表示
            let tab_titles: Vec<Spans> = super::SCORE_TABS.iter().map(|t| Spans::from(Span::raw(*t))).collect();
            let tabs = Tabs::new(tab_titles)
                .block(Block::default().borders(Borders::ALL).title(" Mode "))
                .select(self.scores_tab_index)
                .style(Style::default().fg(Color::White))
                .highlight_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));
            f.render_widget(tabs, tabs_rect);

            // 表示内容はタブ選択でフィルタし、タブに応じてソート
            let selected_tab = self.scores_tab_index;
            let mut filtered: Vec<&(String, String, i64, String, String)> = records
                .iter()
                .filter(|r| if selected_tab == 0 { true } else { r.1 == super::SCORE_TABS[selected_tab] })
                .collect();

            if selected_tab == 0 {
                // All: typing speed（rec.3）で降順ソート
                filtered.sort_by(|a, b| {
                    let a_speed = a.3.parse::<f64>().unwrap_or(0.0);
                    let b_speed = b.3.parse::<f64>().unwrap_or(0.0);
                    b_speed.partial_cmp(&a_speed).unwrap_or(std::cmp::Ordering::Equal)
                });
            } else {
                // モード別: スコア（rec.2）で降順ソート
                filtered.sort_by(|a, b| b.2.cmp(&a.2));
            }

            let mut display_lines = lines.clone();
            // コンテンツ領域の行数（枠内）を計算し、ヘッダ分と OK ボタン行を除いた表示可能件数を求める
            let header_lines = lines.len();
            let content_lines = list_rect.height.saturating_sub(2) as usize; // 枠の内側行数
            let available_entries = if content_lines > header_lines + 1 {
                content_lines - header_lines - 2 // bottom 2 行は OK ボタン用に確保
            } else {
                0
            };

            // clamp scroll
            let max_scroll = if filtered.len() > available_entries { filtered.len() - available_entries } else { 0 };
            if self.scores_scroll > max_scroll { self.scores_scroll = max_scroll; }

            // start..end をスクロール窓として表示（番号は全体順位を示す）
            let start = self.scores_scroll;
            let end = std::cmp::min(filtered.len(), start + available_entries);
            for (i, rec) in filtered.iter().enumerate().skip(start).take(end - start) {
                let line = format!("{:>3}. {:<20} {:<8} {:>6} {:>8}  {}", i + 1, rec.0, rec.1, rec.2, rec.3, rec.4);
                display_lines.push(Spans::from(Span::raw(line)));
            }

            let widget = Paragraph::new(display_lines)
                .block(Block::default().borders(Borders::ALL).title(" Scores "))
                .alignment(Alignment::Left);
            f.render_widget(widget, list_rect);

            // OK ボタンをブロック（list_rect）の下部中央に描画（枠内に収める）
            let btn_y = list_rect.y + list_rect.height.saturating_sub(2);
            let btn_w: u16 = 8;
            let bx = area.x + (area.width.saturating_sub(btn_w) / 2);
            let ok_style = button_style(self.scores_choice == 0);
            f.render_widget(
                Paragraph::new(Spans::from(Span::styled("  OK  ", ok_style))).alignment(Alignment::Center),
                Rect::new(bx, btn_y, btn_w, 1),
            );
        })?;
        Ok(())
    }

    fn render_config(&mut self) -> Result<(), Box<dyn Error>> {
        let config_index = self.config_index;
        let cfg = self.pending_config.clone();
        self.terminal.draw(|f| {
            let mut area = crate::tui::centered_rect_fixed(CONFIG_BOX_WIDTH, CONFIG_BOX_HEIGHT, f.size());
            if let GameMode::Custom(_, _, _) = cfg.game_mode {
                area.height = CONFIG_BOX_HEIGHT_EXTRA; // カスタム項目分の高さを追加
            }
            let inner_x = area.x + 1;
            let inner_y = area.y + 1;
            let inner_width = area.width.saturating_sub(2) as usize;
            let inner_height = area.height.saturating_sub(2) as usize;

            f.render_widget(
                Block::default().borders(Borders::ALL).title(" Config "),
                area,
            );

            // Build dynamic labels/values: include custom fields when in Custom mode
            let mut labels: Vec<String> = CONFIG_ITEMS.iter().map(|s| s.to_string()).collect();
            let mut values_owned: Vec<String> = vec![
                match cfg.game_mode {
                    GameMode::Light => "Light".to_string(),
                    GameMode::Medium => "Medium".to_string(),
                    GameMode::Heavy => "Heavy".to_string(),
                    GameMode::Custom(_, _, _) => "Custom".to_string(),
                },
                match cfg.display_mode {
                    DisplayMode::OneBlock => "OneBlock".to_string(),
                    DisplayMode::TwoBlocks => "TwoBlocks".to_string(),
                },
                match cfg.color_mode {
                    ColorMode::Monochrome => "Monochrome".to_string(),
                    ColorMode::Green => "Green".to_string(),
                    ColorMode::GreenYellow => "GreenYellow".to_string(),
                },
                match cfg.alignment_mode {
                    AlignMode::Left => "Left".to_string(),
                    AlignMode::Center => "Center".to_string(),
                },
                if cfg.do_countdown { "On".to_string() } else { "Off".to_string() },
            ];

            if let GameMode::Custom(t, min, max) = cfg.game_mode {
                labels.push("Custom Time".to_string());
                values_owned.push(format!("{}s", t));
                labels.push("Kana-Length Min".to_string());
                values_owned.push(format!("{}", min));
                labels.push("Kana-Length Max".to_string());
                values_owned.push(format!("{}", max));
            }

            let max_label_width = labels.iter().map(|s| s.width()).max().unwrap_or(0);
            let max_value_width = values_owned.iter().map(|s| s.width()).max().unwrap_or(0);

            let mut raw_lines: Vec<String> = labels
                .iter()
                .zip(values_owned.iter())
                .map(|(label, val)| {
                    let lpad = max_label_width.saturating_sub(label.width());
                    let vpad = max_value_width.saturating_sub(val.width());
                    format!("< {}{}: {}{} >", label, " ".repeat(lpad), val, " ".repeat(vpad))
                })
                .collect();

            let max_line_width = raw_lines.iter().map(|s| s.width()).max().unwrap_or(0);
            let content_width = max_line_width.saturating_sub(2);
            raw_lines.push(format!("<{}>", format!("{:^width$}", " OK ", width = content_width)));
            raw_lines.push(format!("<{}>", format!("{:^width$}", " Cancel ", width = content_width)));

            let max_line_width = raw_lines.iter().map(|s| s.width()).max().unwrap_or(0);
            let base_left = if inner_width > max_line_width { (inner_width - max_line_width) / 2 } else { 0 };

            // 行ごとのY座標を計算（項目間1行、Countdown→OKは3行空け）
            let items_count = raw_lines.len();
            let base_items = labels.len();
            let content_height_usize = (base_items * 2) + 1 + 3 + 1;
            let effective_inner_height = inner_height.saturating_sub(2);
            let start_offset = if effective_inner_height as i32 > content_height_usize as i32 {
                ((effective_inner_height as i32 - content_height_usize as i32) / 2) as usize
            } else {
                0
            };
            let mut cur = inner_y + 1 + start_offset as u16;
            let mut positions: Vec<u16> = Vec::with_capacity(items_count);
            for i in 0..items_count {
                positions.push(cur);
                cur = cur.saturating_add(if i < CONFIG_ITEMS.len() - 1 {
                    2 // config 項目間: 1行空け
                } else if i == labels.len() - 1 {
                    4 // Countdown→OK: 3行空け
                } else {
                    2 // OK→Cancel: 1行空け
                });
            }

            for (i, line) in raw_lines.iter().enumerate() {
                let style = if i == config_index {
                    Style::default().fg(Color::Black).bg(Color::White).add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::White)
                };
                let line_w = line.width();
                let pad_right = inner_width.saturating_sub(base_left + line_w);
                let padded = format!("{}{}{}", " ".repeat(base_left), line, " ".repeat(pad_right));
                let row = positions.get(i).copied().unwrap_or(inner_y);
                let rect = Rect::new(inner_x, row, inner_width.saturating_sub(1) as u16, 1);
                f.render_widget(
                    Paragraph::new(Spans::from(Span::styled(padded, style))).style(style).alignment(Alignment::Left),
                    rect,
                );
            }
        })?;
        Ok(())
    }

    fn render_playing(&mut self) -> Result<(), Box<dyn Error>> {
        let state = &self.game.state;
        let (is_prefix, _, _) = validate_input(&state.pattern_tree, &state.typed);
        let header = build_header(state);
        let target_para = build_target_paragraph(state, is_prefix);
        let constraints = playing_constraints(state.config.display_mode);
        let typed_para = if state.config.display_mode == DisplayMode::TwoBlocks {
            Some(build_typed_paragraph(state, is_prefix))
        } else {
            None
        };
        let countdown_until = self.countdown_until;

        self.terminal.draw(|f| {
            let area = centered_rect(60, 40, f.size());
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints(constraints)
                .split(area);
            f.render_widget(header, chunks[0]);
            f.render_widget(target_para, chunks[1]);
            if let Some(tp) = typed_para {
                f.render_widget(tp, chunks[2]);
            }
            render_countdown(f, countdown_until);
        })?;
        Ok(())
    }

    fn render_result(&mut self) -> Result<(), Box<dyn Error>> {
        let state = &self.game.state;
        let (is_prefix, _, _) = validate_input(&state.pattern_tree, &state.typed);
        let header = build_header(state);
        let target_para = build_target_paragraph(state, is_prefix);
        let constraints = playing_constraints(state.config.display_mode);
        let typed_para = if state.config.display_mode == DisplayMode::TwoBlocks {
            Some(build_typed_paragraph(state, is_prefix))
        } else {
            None
        };
        let countdown_until = self.countdown_until;
        let result_lines = build_result_lines(state, self.game.duration_secs);
        let result_choice = self.result_choice;
        let name_input_active = self.name_input_active;
        let result_name = self.result_name.clone();

        self.terminal.draw(|f| {
            // プレイ画面を下地として描画
            let area = centered_rect(60, 40, f.size());
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints(constraints)
                .split(area);
            f.render_widget(header, chunks[0]);
            f.render_widget(target_para, chunks[1]);
            if let Some(tp) = typed_para {
                f.render_widget(tp, chunks[2]);
            }
            render_countdown(f, countdown_until);

            // リザルトオーバーレイ
            let mut overlay = centered_rect(50, 20, f.size());
            overlay.height = 11; // 高さは11固定
            let lines_count = result_lines.len() as u16;
            f.render_widget(Clear, overlay);
            f.render_widget(
                Paragraph::new(result_lines.clone())
                    .block(Block::default().borders(Borders::ALL).title(" GAME OVER!! ").title_alignment(Alignment::Center))
                    .alignment(Alignment::Center),
                overlay,
            );

            // Yes / No ボタン
            let text_top = overlay.y + (overlay.height.saturating_sub(lines_count) / 2);
            let mut by = text_top.saturating_add(lines_count).saturating_sub(1);
            let max_by = overlay.y + overlay.height.saturating_sub(2);
            if by > max_by { by = max_by; }
            let total_buttons_w: u16 = 9 + 2 + 8;
            let bx = overlay.x + (overlay.width.saturating_sub(total_buttons_w) / 2);

            let yes_style = button_style(result_choice == 0);
            let no_style = button_style(result_choice == 1);
            f.render_widget(
                Paragraph::new(Spans::from(Span::styled("  Yes  ", yes_style))).alignment(Alignment::Left),
                Rect::new(bx, by, 9, 1),
            );
            f.render_widget(
                Paragraph::new(Spans::from(Span::styled("  No  ", no_style))).alignment(Alignment::Left),
                Rect::new(bx + 12, by, 8, 1),
            );

            // 名前入力オーバーレイ
            if name_input_active {
                let mut input_area = centered_rect(40, 7, f.size());
                input_area.height = 3;      // 高さは3固定
                let display = format!(" {}_", result_name);
                f.render_widget(Clear, input_area);
                f.render_widget(
                    Paragraph::new(Spans::from(Span::raw(display)))
                        .block(Block::default().borders(Borders::ALL).title(" Enter Your Name ")),
                    input_area,
                );
            }
        })?;
        Ok(())
    }
}

// ── ウィジェットビルダー ──────────────────────────────────────────────────────

/// 画面上部に表示するヘッダの `Paragraph` を構築する。
fn build_header(state: &GameState) -> Paragraph<'static> {
    let score = state.correct - state.mistakes;
    let mode = state.config.game_mode.to_string();
    Paragraph::new(Spans::from(vec![
        Span::raw("Mode: "),
        Span::styled(mode, Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::raw("  —  Remaining: "),
        Span::styled(format!("{}s", state.remaining), Style::default().fg(Color::Cyan)),
        Span::raw("  —  Score: "),
        Span::styled(format!("{}", score), Style::default().fg(Color::Green)),
    ]))
    .block(Block::default().borders(Borders::ALL).title(" \u{1f400} ratyping "))
}

/// ターゲット表示（表示文字／ひらがな／ローマ字候補）を構築する。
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
    let typed_len = state.typed.width();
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
            base_block.title(Span::styled(" Target ", s)).border_style(s)
        }
        None => base_block.title(" Target "),
    };
    Paragraph::new(lines).block(block).alignment(state.config.alignment_mode.to_alignment())
}

/// ユーザが入力したテキスト領域を構築する。
fn build_typed_paragraph(state: &GameState, is_valid: bool) -> Paragraph<'static> {
    let char_color = if is_valid { Color::Green } else { Color::Red };
    let mut spans: Vec<Span> = state
        .typed
        .chars()
        .map(|c| Span::styled(c.to_string(), Style::default().fg(char_color)))
        .collect();
    spans.push(Span::styled("_", Style::default().fg(Color::Yellow)));
    let base_block = Block::default().borders(Borders::ALL).title(" Typed ");
    let block = match state.typed_status.status_color() {
        Some(c) => base_block.style(Style::default().fg(c)),
        None => base_block,
    };
    Paragraph::new(Spans::from(spans)).block(block).alignment(state.config.alignment_mode.to_alignment())
}

/// リザルト画面に表示するスコアラインを構築する。
fn build_result_lines(state: &GameState, duration_secs: i64) -> Vec<Spans<'static>> {
    let score = state.correct - state.mistakes;
    let cps = if duration_secs > 0 { (state.correct as f64) / (duration_secs as f64) } else { 0.0 };
    let labels = ["スコア", "正しいタイプ回数", "ミスタイプ回数", "タイプスピード"];
    let values = [
        format!("{:4}", score),
        format!("{:4}", state.correct),
        format!("{:4}", state.mistakes),
        format!("{:4.2}", cps),
    ];
    let units = [" ", "keys", "keys", "keys/s"];
    let max_label_width = labels.iter().map(|l| l.width()).max().unwrap_or(0);
    let mut lines: Vec<Spans> = labels.iter().zip(values.iter()).zip(units.iter()).map(|((l, v), u)| {
        Spans::from(Span::raw(format!("{}{} : {} {:6}", l, " ".repeat(max_label_width - l.width()), v, u)))
    }).collect();
    lines.push(Spans::from(Span::raw("")));
    lines.push(Spans::from(Span::raw("スコアを保存しますか？")));
    lines.insert(0, Spans::from(Span::raw("")));
    lines
}

/// ゲームプレイ画面のレイアウト制約を返す。
fn playing_constraints(display_mode: DisplayMode) -> Vec<Constraint> {
    if display_mode == DisplayMode::OneBlock {
        vec![Constraint::Length(3), Constraint::Length(5)]
    } else {
        vec![Constraint::Length(3), Constraint::Length(5), Constraint::Length(3)]
    }
}

/// 選択状態に応じたボタン style を返す。
fn button_style(selected: bool) -> Style {
    if selected {
        Style::default().fg(Color::Black).bg(Color::White).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Color::White)
    }
}

/// カウントダウンオーバーレイを描画する。
fn render_countdown(f: &mut AppFrame<'_>, countdown_until: Option<Instant>) {
    if let Some(until) = countdown_until {
        let now = Instant::now();
        let secs_left = if until > now { until.duration_since(now).as_secs_f64().ceil() as i64 } else { 0 };
        let label = if secs_left > 0 { secs_left.to_string() } else { "GO!".to_string() };
        let para = Paragraph::new(Spans::from(Span::styled(
            label,
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )))
        .alignment(Alignment::Center)
        .block(Block::default().borders(Borders::ALL));
        let mut overlay = centered_rect(10, 10, f.size());
        overlay.height = 3; // 高さは3固定
        f.render_widget(Clear, overlay);
        f.render_widget(para, overlay);
    }
}

// ── ANSI エスケープ → ratatui Spans 変換 ──────────────────────────────────────

/// ANSI カラーコードを含む1行の文字列を ratatui の `Spans` に変換する。
fn ansi_line_to_spans(line: &str) -> Spans<'static> {
    use ratatui::style::Color as RColor;
    let mut spans: Vec<Span> = Vec::new();
    let mut cur_style = Style::default();
    let mut buf = String::new();
    let mut it = line.chars().peekable();

    while let Some(ch) = it.next() {
        if ch != '\x1b' {
            buf.push(ch);
            continue;
        }
        if it.peek() != Some(&'[') {
            continue;
        }
        it.next(); // consume '['

        // ESC シーケンスを 'm' まで収集
        let mut code = String::new();
        for c in it.by_ref() {
            if c == 'm' { break; }
            code.push(c);
        }

        if !buf.is_empty() {
            spans.push(Span::styled(buf.clone(), cur_style));
            buf.clear();
        }

        let parts: Vec<&str> = code.split(';').collect();
        let mut i = 0usize;
        while i < parts.len() {
            if let Ok(n) = parts[i].parse::<u16>() {
                match n {
                    0 => cur_style = Style::default(),
                    1 => cur_style = cur_style.add_modifier(Modifier::BOLD),
                    30 => cur_style = cur_style.fg(RColor::Black),
                    31 => cur_style = cur_style.fg(RColor::Red),
                    32 => cur_style = cur_style.fg(RColor::Green),
                    33 => cur_style = cur_style.fg(RColor::Yellow),
                    34 => cur_style = cur_style.fg(RColor::Blue),
                    35 => cur_style = cur_style.fg(RColor::Magenta),
                    36 => cur_style = cur_style.fg(RColor::Cyan),
                    37 | 97 => cur_style = cur_style.fg(RColor::White),
                    90 => cur_style = cur_style.fg(RColor::Gray),
                    38 => {
                        // 38;2;R;G;B (truecolor)
                        if parts.get(i + 1) == Some(&"2") {
                            if let (Some(r), Some(g), Some(b)) =
                                (parts.get(i + 2), parts.get(i + 3), parts.get(i + 4))
                            {
                                if let (Ok(rv), Ok(gv), Ok(bv)) =
                                    (r.parse::<u8>(), g.parse::<u8>(), b.parse::<u8>())
                                {
                                    cur_style = cur_style.fg(RColor::Rgb(rv, gv, bv));
                                    i += 4;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            i += 1;
        }
    }

    if !buf.is_empty() {
        spans.push(Span::styled(buf, cur_style));
    }
    Spans::from(spans)
}
