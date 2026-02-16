use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::app::App;

pub fn draw(frame: &mut Frame, _app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::NONE)
        .title(" Help ")
        .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD));

    let hotkeys = vec![
        ("Navigation", vec![
            ("j / \u{2193}", "Move down"),
            ("k / \u{2191}", "Move up"),
            ("Enter / l", "Open folder"),
            ("Esc / h", "Go back"),
            ("gg", "Go to top"),
            ("G", "Go to bottom"),
        ]),
        ("Search", vec![
            ("/", "Start search"),
            ("n", "Next match"),
            ("N", "Previous match"),
            ("Enter", "Confirm search"),
            ("Esc", "Cancel search"),
        ]),
        ("Actions", vec![
            ("d", "Delete to Trash"),
            ("z", "Zip in place + Trash"),
            ("Z", "Zip + Trash + move to storage"),
            ("S", "Set storage folder"),
            ("o", "Show in Finder"),
            ("r", "Recalculate sizes"),
            ("Space", "Toggle selection"),
        ]),
        ("System", vec![
            ("C", "View archive tasks"),
            ("?", "Toggle help"),
            ("q", "Quit"),
        ]),
    ];

    let mut lines = Vec::new();
    for (section, keys) in hotkeys {
        lines.push(Line::from(Span::styled(
            format!(" {}", section),
            Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
        )));
        for (key, desc) in keys {
            lines.push(Line::from(vec![
                Span::styled(format!("  {:>12}", key), Style::default().fg(Color::Cyan)),
                Span::styled(format!("  {}", desc), Style::default().fg(Color::White)),
            ]));
        }
        lines.push(Line::from(""));
    }

    let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
    frame.render_widget(paragraph, area);
}
