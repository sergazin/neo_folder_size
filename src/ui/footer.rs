use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::actions::ArchiveStatus;
use crate::app::{App, InputMode};

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::TOP)
        .border_style(Style::default().fg(Color::DarkGray));

    let mut lines = Vec::new();

    // First line: context-dependent hotkeys
    let hotkey_line = match &app.input_mode {
        InputMode::Search => {
            let query_display = if app.search_query.is_empty() {
                String::new()
            } else {
                app.search_query.clone()
            };
            let match_info = if app.search_matches.is_empty() && !app.search_query.is_empty() {
                " No matches".to_string()
            } else if !app.search_matches.is_empty() {
                format!(
                    " {}/{}",
                    app.search_match_idx + 1,
                    app.search_matches.len()
                )
            } else {
                String::new()
            };

            Line::from(vec![
                Span::styled(" /", Style::default().fg(Color::Yellow)),
                Span::styled(query_display, Style::default().fg(Color::White)),
                Span::styled("\u{2588}", Style::default().fg(Color::White).add_modifier(Modifier::SLOW_BLINK)),
                Span::styled(match_info, Style::default().fg(Color::DarkGray)),
                Span::raw("  "),
                Span::styled("Enter", Style::default().fg(Color::Cyan)),
                Span::styled(":confirm ", Style::default().fg(Color::DarkGray)),
                Span::styled("Esc", Style::default().fg(Color::Cyan)),
                Span::styled(":cancel", Style::default().fg(Color::DarkGray)),
            ])
        }
        InputMode::Dialog => {
            Line::from(vec![
                Span::styled(" y", Style::default().fg(Color::Green)),
                Span::styled(":confirm ", Style::default().fg(Color::DarkGray)),
                Span::styled("n", Style::default().fg(Color::Red)),
                Span::styled(":cancel", Style::default().fg(Color::DarkGray)),
            ])
        }
        _ => {
            let selected_count = app.selected.len();
            let mut spans = vec![
                Span::styled(" j/k", Style::default().fg(Color::Cyan)),
                Span::styled(":nav ", Style::default().fg(Color::DarkGray)),
                Span::styled("Enter", Style::default().fg(Color::Cyan)),
                Span::styled(":open ", Style::default().fg(Color::DarkGray)),
                Span::styled("d", Style::default().fg(Color::Cyan)),
                Span::styled(":delete ", Style::default().fg(Color::DarkGray)),
                Span::styled("z", Style::default().fg(Color::Cyan)),
                Span::styled(":zip ", Style::default().fg(Color::DarkGray)),
                Span::styled("Z", Style::default().fg(Color::Cyan)),
                Span::styled(":zip+store ", Style::default().fg(Color::DarkGray)),
                Span::styled("?", Style::default().fg(Color::Cyan)),
                Span::styled(":help ", Style::default().fg(Color::DarkGray)),
                Span::styled("q", Style::default().fg(Color::Cyan)),
                Span::styled(":quit", Style::default().fg(Color::DarkGray)),
            ];

            if selected_count > 0 {
                spans.push(Span::raw("  "));
                spans.push(Span::styled(
                    format!("{} selected", selected_count),
                    Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD),
                ));
            }

            Line::from(spans)
        }
    };

    lines.push(hotkey_line);

    // Second line: archive tasks progress
    let active_tasks = app.archive_manager.active_tasks();
    if !active_tasks.is_empty() {
        let mut spans = Vec::new();
        for task in active_tasks.iter().take(3) {
            let name = task
                .source_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();

            let (progress_bar, pct) = match &task.status {
                ArchiveStatus::Running { progress } => {
                    let filled = (*progress * 8.0).round() as usize;
                    let bar = format!(
                        "{}{}",
                        "\u{2588}".repeat(filled.min(8)),
                        "\u{2591}".repeat(8_usize.saturating_sub(filled))
                    );
                    (bar, format!("{:.0}%", progress * 100.0))
                }
                _ => ("\u{2591}".repeat(8), "0%".to_string()),
            };

            spans.push(Span::styled(" [zip] ", Style::default().fg(Color::Yellow)));
            spans.push(Span::styled(name, Style::default().fg(Color::White)));
            spans.push(Span::raw(" "));
            spans.push(Span::styled(progress_bar, Style::default().fg(Color::Cyan)));
            spans.push(Span::styled(format!(" {}", pct), Style::default().fg(Color::DarkGray)));
        }

        if active_tasks.len() > 3 {
            spans.push(Span::styled(
                format!(" +{} more", active_tasks.len() - 3),
                Style::default().fg(Color::DarkGray),
            ));
        }

        lines.push(Line::from(spans));
    } else {
        // Error message line
        if let Some((ref error, instant)) = app.last_error {
            if instant.elapsed().as_secs() < 5 {
                lines.push(Line::from(Span::styled(
                    format!(" \u{26A0} {}", error),
                    Style::default().fg(Color::Red),
                )));
            }
        }
    }

    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}
