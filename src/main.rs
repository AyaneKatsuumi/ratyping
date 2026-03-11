use std::error::Error;
use std::fs::File;
use std::io::BufReader;
use std::time::{Duration, Instant};

use chrono::Local;
use crossterm::event::{self, Event as CEvent, KeyCode, KeyEventKind};
use csv::ReaderBuilder;
use rand::seq::SliceRandom;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Span, Spans};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Terminal;

struct Problem {
    display: String,
    romaji: String,
    hiragana: String,
    hiragana_len: usize,
}

struct GameState {
    target: String,
    target_romaji: String,
    target_hiragana: String,
    typed: String,
    correct: i32,
    mistakes: i32,
    remaining: i64,
    started_at: Instant,
}

fn load_problems(path: &str) -> Result<Vec<Problem>, Box<dyn Error>> {
    let file = File::open(path)?;
    let mut rdr = ReaderBuilder::new().has_headers(false).from_reader(BufReader::new(file));
    let mut out = Vec::new();
    for result in rdr.records() {
        let rec = result?;
        if rec.len() < 4 {
            continue;
        }
        let display = rec[0].to_string();
        let hiragana = rec[1].to_string();
        let romaji = rec[2].to_string();
        let hiragana_len = rec[3].trim().parse::<usize>().unwrap_or(0);
        out.push(Problem { display, romaji, hiragana, hiragana_len });
    }
    Ok(out)
}

fn pick_medium(problems: &[Problem]) -> Option<(String, String, String)> {
    // medium: 4-10 per spec
    let filtered: Vec<&Problem> = problems.iter().filter(|p| (4..=10).contains(&p.hiragana_len)).collect();
    let mut rng = rand::thread_rng();
    filtered.choose(&mut rng).map(|p| (p.display.clone(), p.romaji.clone(), p.hiragana.clone()))
}

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ]
        .as_ref())
        .split(r);
    let middle = vertical[1];
    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ]
        .as_ref())
        .split(middle);
    horizontal[1]
}

fn main() -> Result<(), Box<dyn Error>> {
    // load problems
    let problems = load_problems("resource/problems.csv")?;

    // terminal init
    let mut stdout = std::io::stdout();
    crossterm::terminal::enable_raw_mode()?;
    crossterm::execute!(stdout, crossterm::terminal::EnterAlternateScreen)?;
    crossterm::execute!(stdout, crossterm::event::EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    // fixed medium mode
    let duration_secs = 90i64;

    let (initial_display, initial_romaji, initial_hiragana) = pick_medium(&problems).unwrap_or_else(|| ("テスト".to_string(), "te".to_string(), "てすと".to_string()));
    let mut state = GameState {
        target: initial_display,
        target_romaji: initial_romaji,
        target_hiragana: initial_hiragana,
        typed: String::new(),
        correct: 0,
        mistakes: 0,
        remaining: duration_secs,
        started_at: Instant::now(),
    };

    let tick_rate = Duration::from_millis(200);
    let mut last_tick = Instant::now();

    loop {
        // render
        terminal.draw(|f| {
            let size = f.size();
            // center the UI both vertically and horizontally
            let area = centered_rect(60, 40, size);

            let header = Paragraph::new(Spans::from(vec![
                Span::raw("Mode: "),
                Span::styled("medium", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
                Span::raw("  —  Remaining: "),
                Span::styled(format!("{}s", state.remaining), Style::default().fg(Color::Cyan)),
                Span::raw("  —  Score: "),
                Span::styled(format!("{}", state.correct - state.mistakes), Style::default().fg(Color::Green)),
            ]))
            .block(Block::default().borders(Borders::ALL).title("\u{1f400} ratyping - Prototype"));

            // split centered area into header / target / typed
            let v = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(3), Constraint::Length(5), Constraint::Length(3)].as_ref())
                .split(area);

            f.render_widget(header, v[0]);

            // main area: target and typed (3 lines)
            let target_text = format!("{}\n{}\n{}", state.target, state.target_hiragana, state.target_romaji);
            let typed_spans = {
                let mut spans = Vec::new();
                for (i, ch) in state.typed.chars().enumerate() {
                    let expected = state.target_romaji.chars().nth(i).unwrap_or('\u{0000}');
                    if ch.to_ascii_lowercase() == expected.to_ascii_lowercase() {
                        spans.push(Span::styled(ch.to_string(), Style::default().fg(Color::Green)));
                    } else {
                        spans.push(Span::styled(ch.to_string(), Style::default().fg(Color::Red)));
                    }
                }
                // cursor
                spans.push(Span::styled("_", Style::default().fg(Color::Yellow)));
                Spans::from(spans)
            };

            let target_para = Paragraph::new(target_text).block(Block::default().borders(Borders::ALL).title("Target"));
            let typed_para = Paragraph::new(typed_spans).block(Block::default().borders(Borders::ALL).title("Typed"));

            f.render_widget(target_para, v[1]);
            f.render_widget(typed_para, v[2]);
        })?;

        // input handling
        let timeout = tick_rate.checked_sub(last_tick.elapsed()).unwrap_or_else(|| Duration::from_secs(0));
        if event::poll(timeout)? {
            if let CEvent::Key(key) = event::read()? {
                // Only handle actual key-press events to avoid duplicates from Repeat/Release kinds
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char(c) => {
                            // Determine next expected char based on current typed length
                            let idx = state.typed.chars().count();
                            if let Some(expected) = state.target_romaji.chars().nth(idx) {
                                if c.to_ascii_lowercase() == expected.to_ascii_lowercase() {
                                    // correct: append and count
                                    state.typed.push(c);
                                    state.correct += 1;

                                    // completion: full match of typed vs romaji target
                                    if state.typed.eq_ignore_ascii_case(&state.target_romaji) {
                                        // completed — pick a new target
                                        state.typed.clear();
                                        if let Some((next_display, next_romaji, next_hiragana)) = pick_medium(&problems) {
                                            state.target = next_display;
                                            state.target_romaji = next_romaji;
                                            state.target_hiragana = next_hiragana;
                                        }
                                    }
                                } else {
                                    // wrong: count mistake but do not append to `typed`
                                    state.mistakes += 1;
                                }
                            } else {
                                // typed longer than target: count as mistake, do not append
                                state.mistakes += 1;
                            }
                        }
                        KeyCode::Backspace => {
                            // Backspace is ignored by design (do nothing)
                        }
                        KeyCode::Esc => break,
                        KeyCode::Enter => {
                            // no-op for now
                        }
                        _ => {}
                    }
                }
            }
        }

        if last_tick.elapsed() >= tick_rate {
            // update timer
            let elapsed = state.started_at.elapsed().as_secs() as i64;
            state.remaining = duration_secs.saturating_sub(elapsed);
            if state.remaining <= 0 {
                break;
            }
            last_tick = Instant::now();
        }
    }

    // cleanup terminal
    let mut stdout = std::io::stdout();
    crossterm::execute!(stdout, crossterm::event::DisableMouseCapture)?;
    crossterm::execute!(stdout, crossterm::terminal::LeaveAlternateScreen)?;
    crossterm::terminal::disable_raw_mode()?;

    // final simple score output
    println!("Game over — Score: {} (correct: {}, mistakes: {}) at {}", state.correct - state.mistakes, state.correct, state.mistakes, Local::now());

    Ok(())
}
