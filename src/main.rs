use std::error::Error;

mod app;
mod game;
mod config_io;
mod romaji;
mod tui;

use app::App;

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::new("resource/problems.csv")?;
    let result = app.run();

    // エラーがあっても必ずターミナルを復元する
    app.cleanup()?;

    result
}
