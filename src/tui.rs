use ratatui::layout::{Constraint, Direction, Layout, Rect};

/// 画面全体 `r` の中央に `percent_x` × `percent_y` の矩形を返す。
pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let margin_v = (100 - percent_y) / 2;
    let margin_h = (100 - percent_x) / 2;

    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage(margin_v),
            Constraint::Percentage(percent_y),
            Constraint::Percentage(margin_v),
        ])
        .split(r);

    let horizontal = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(margin_h),
            Constraint::Percentage(percent_x),
            Constraint::Percentage(margin_h),
        ])
        .split(vertical[1]);

    horizontal[1]
}

/// 画面全体 `r` の中央に `width` × `height` の矩形を返す。
/// 指定サイズが画面サイズを超える場合は画面サイズに合わせる。
pub fn centered_rect_fixed(width: u16, height: u16, r: Rect) -> Rect {
    let w = if width > r.width { r.width } else { width };
    let h = if height > r.height { r.height } else { height };

    let x = r.x + (r.width.saturating_sub(w) / 2);
    let y = r.y + (r.height.saturating_sub(h) / 2);

    Rect::new(x, y, w, h)
}
