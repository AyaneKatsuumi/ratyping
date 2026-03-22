use std::error::Error;
use std::path::PathBuf;

/// アプリケーション設定ディレクトリの `ratyping` フォルダを返す。
/// 存在しない場合は作成する。
pub fn app_config_dir() -> Result<PathBuf, Box<dyn Error>> {
    if let Some(base) = directories::BaseDirs::new() {
        let dir = base.config_dir().join("ratyping");
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    } else {
        Err("could not determine base config dir".into())
    }
}

/// 指定ファイル名について、アプリ設定ディレクトリ内のフルパスを返す。
pub fn config_file_path(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    Ok(app_config_dir()?.join(name))
}

/// 埋め込みデフォルト問題ファイル（ビルド時に resource/problems.csv を埋め込む）
const DEFAULT_PROBLEMS: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/resource/problems.csv"));

/// アプリ設定ディレクトリ内に `problems.csv` がなければ、埋め込みデフォルトを書き込む。
pub fn ensure_default_problems() -> Result<(), Box<dyn Error>> {
    let path = app_config_dir()?.join("problems.csv");
    if path.exists() {
        return Ok(());
    }
    let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(&path)?;
    use std::io::Write;
    f.write_all(DEFAULT_PROBLEMS)?;
    Ok(())
}
