use std::error::Error;

use chrono::Local;

mod app;
mod game;
mod romaji;
mod tui;

use app::App;

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::new("resource/problems.csv")?;
    let result = app.run();

    // エラーがあっても必ずターミナルを復元する
    app.cleanup()?;

    println!(
        "Game over — Score: {} (correct: {}, mistakes: {}, {:.2} keys/s) at {}",
        app.game.state.correct - app.game.state.mistakes,
        app.game.state.correct,
        app.game.state.mistakes,
        app.game.state.correct as f64 / app.game.duration_secs as f64,
        Local::now(),
    );

    result
}
