use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::app::App;
use crate::fs::format_size;

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let path_str = app.current_path.display().to_string();
    let total = format_size(app.total_size);

    let status = if app.scanning {
        Span::styled(" Scanning... ", Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
    } else {
        Span::styled(" Ready ", Style::default().fg(Color::Green))
    };

    let line = Line::from(vec![
        Span::styled(" \u{1F4CD} ", Style::default()),
        Span::styled(&path_str, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw("    "),
        Span::styled(format!("Total: {}", total), Style::default().fg(Color::White)),
        Span::raw("  "),
        status,
    ]);

    let header = Paragraph::new(line)
        .block(Block::default().borders(Borders::BOTTOM).border_style(Style::default().fg(Color::DarkGray)));

    frame.render_widget(header, area);
}
