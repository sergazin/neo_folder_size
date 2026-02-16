use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState};

use crate::app::App;
use crate::fs::{EntryKind, format_percentage, format_size};

fn size_color(size: u64, total: u64) -> Color {
    if total == 0 {
        return Color::DarkGray;
    }
    let ratio = size as f64 / total as f64;
    if ratio > 0.5 {
        Color::Red
    } else if ratio > 0.2 {
        Color::Yellow
    } else if ratio > 0.05 {
        Color::Green
    } else {
        Color::DarkGray
    }
}

fn make_bar(ratio: f64, width: usize) -> String {
    let filled = ((ratio * width as f64).round() as usize).min(width);
    let empty = width.saturating_sub(filled);
    format!("{}{}", "\u{2588}".repeat(filled), "\u{2591}".repeat(empty))
}

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::RIGHT)
        .border_style(Style::default().fg(Color::DarkGray))
        .title(" Files ")
        .title_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD));

    if app.entries.is_empty() {
        let empty = List::new(vec![ListItem::new(Line::from(Span::styled(
            "  Empty directory",
            Style::default().fg(Color::DarkGray),
        )))])
        .block(block);
        frame.render_widget(empty, area);
        return;
    }

    let inner_width = area.width.saturating_sub(2) as usize;
    let bar_width = 12.min(inner_width / 4);

    let items: Vec<ListItem> = app
        .entries
        .iter()
        .enumerate()
        .map(|(i, entry)| {
            let is_selected = app.selected.contains(&entry.path);
            let is_locked = app.archive_manager.is_locked(&entry.path);
            let is_storage = app.storage.is_storage(&entry.path);
            let is_search_match = app.search_matches.contains(&i);

            // Icon
            let icon = if is_locked {
                "\u{1F504}" // archiving
            } else if is_storage {
                "\u{1F4E6}" // storage
            } else {
                entry.icon()
            };

            // Selection marker
            let sel_marker = if is_selected { "\u{2713} " } else { "  " };

            // Size and bar
            let (size_str, bar_str, pct_str) = if let Some(size) = entry.size {
                let pct = format_percentage(size, app.total_size);
                let ratio = if app.total_size > 0 {
                    size as f64 / app.total_size as f64
                } else {
                    0.0
                };
                (
                    format_size(size),
                    make_bar(ratio, bar_width),
                    pct,
                )
            } else if matches!(entry.kind, EntryKind::PermissionDenied) {
                ("N/A".to_string(), " ".repeat(bar_width), "".to_string())
            } else {
                ("...".to_string(), " ".repeat(bar_width), "".to_string())
            };

            // Symlink target
            let name_display = match &entry.kind {
                EntryKind::Symlink { target } => {
                    format!("{} \u{2192} {}", entry.name, target.display())
                }
                _ => {
                    if is_storage {
                        format!("{} [storage]", entry.name)
                    } else {
                        entry.name.clone()
                    }
                }
            };

            // Color based on size
            let color = if matches!(entry.kind, EntryKind::PermissionDenied) {
                Color::DarkGray
            } else if let Some(size) = entry.size {
                size_color(size, app.total_size)
            } else {
                Color::White
            };

            let mut style = Style::default().fg(color);
            if is_search_match && !app.search_query.is_empty() {
                style = style.bg(Color::DarkGray);
            }

            let bar_color = if let Some(size) = entry.size {
                size_color(size, app.total_size)
            } else {
                Color::DarkGray
            };

            // Truncate name to fit
            let available = inner_width.saturating_sub(bar_width + 15 + 4); // bar + size + pct + padding
            let truncated_name = if name_display.chars().count() > available {
                let s: String = name_display.chars().take(available.saturating_sub(3)).collect();
                format!("{}...", s)
            } else {
                name_display
            };

            let spans = vec![
                Span::styled(sel_marker, Style::default().fg(Color::Cyan)),
                Span::styled(format!("{} ", icon), style),
                Span::styled(bar_str, Style::default().fg(bar_color)),
                Span::styled(format!(" {:>4} ", pct_str), Style::default().fg(color)),
                Span::styled(format!("{:>8} ", size_str), Style::default().fg(color)),
                Span::styled(truncated_name, style),
            ];

            ListItem::new(Line::from(spans))
        })
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_style(
            Style::default()
                .bg(Color::Rgb(40, 40, 60))
                .add_modifier(Modifier::BOLD),
        );

    let mut state = ListState::default();
    state.select(Some(app.cursor));
    frame.render_stateful_widget(list, area, &mut state);
}
