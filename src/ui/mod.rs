pub mod details;
pub mod dialog;
pub mod file_list;
pub mod footer;
pub mod header;
pub mod help;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout};

use crate::app::{App, InputMode};

pub fn draw(frame: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),  // Header
            Constraint::Min(5),    // Main content
            Constraint::Length(2), // Footer
        ])
        .split(frame.area());

    header::draw(frame, app, chunks[0]);

    // Split main area into left (list) and right (details) panels
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(50),
            Constraint::Percentage(50),
        ])
        .split(chunks[1]);

    file_list::draw(frame, app, main_chunks[0]);

    match app.input_mode {
        InputMode::Help => help::draw(frame, app, main_chunks[1]),
        _ => details::draw(frame, app, main_chunks[1]),
    }

    footer::draw(frame, app, chunks[2]);

    // Draw dialog on top if present
    if app.dialog.is_some() {
        dialog::draw(frame, app);
    }
}
