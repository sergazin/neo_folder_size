use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::{App, Dialog};
use crate::fs::format_size;

fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}

pub fn draw(frame: &mut Frame, app: &App) {
    let dialog = match &app.dialog {
        Some(d) => d,
        None => return,
    };

    let area = centered_rect(60, 40, frame.area());
    frame.render_widget(Clear, area);

    match dialog {
        Dialog::ConfirmDelete { paths, total_size } => {
            let block = Block::default()
                .title(" Delete ")
                .title_style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Red));

            let mut lines = vec![
                Line::from(Span::styled(
                    format!("Delete {} item(s)? ({})", paths.len(), format_size(*total_size)),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
            ];

            for path in paths.iter().take(10) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                let exists = path.exists();
                let suffix = if exists { "" } else { " (missing)" };
                lines.push(Line::from(Span::styled(
                    format!("  \u{2022} {}{}", name, suffix),
                    Style::default().fg(if exists { Color::White } else { Color::DarkGray }),
                )));
            }
            if paths.len() > 10 {
                lines.push(Line::from(Span::styled(
                    format!("  ... and {} more", paths.len() - 10),
                    Style::default().fg(Color::DarkGray),
                )));
            }

            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Items will be moved to Trash",
                Style::default().fg(Color::DarkGray),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::styled(" confirm  ", Style::default().fg(Color::DarkGray)),
                Span::styled("n", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                Span::styled(" cancel", Style::default().fg(Color::DarkGray)),
            ]));

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::ConfirmZip { paths, to_storage } => {
            let title = if *to_storage { " Zip + Store " } else { " Zip " };
            let block = Block::default()
                .title(title)
                .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow));

            let mut lines = vec![
                Line::from(Span::styled(
                    format!("Archive {} item(s)?", paths.len()),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
            ];

            for path in paths.iter().take(10) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                lines.push(Line::from(Span::styled(
                    format!("  \u{2022} {}", name),
                    Style::default().fg(Color::White),
                )));
            }

            if *to_storage {
                if let Some(ref storage) = app.storage.storage_path {
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        format!("Move to: {}", storage.display()),
                        Style::default().fg(Color::Cyan),
                    )));
                }
            }

            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                Span::styled(" confirm  ", Style::default().fg(Color::DarkGray)),
                Span::styled("n", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                Span::styled(" cancel", Style::default().fg(Color::DarkGray)),
            ]));

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::ConfirmSymlinkArchive { path, .. } => {
            let block = Block::default()
                .title(" Archive Symlink ")
                .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow));

            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let lines = vec![
                Line::from(Span::styled(
                    format!("Symlink '{}', 0 bytes.", name),
                    Style::default().fg(Color::White),
                )),
                Line::from(Span::styled(
                    "Archive anyway?",
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(" yes  ", Style::default().fg(Color::DarkGray)),
                    Span::styled("n", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                    Span::styled(" no", Style::default().fg(Color::DarkGray)),
                ]),
            ];

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::ConfirmSingleFileArchive { path, .. } => {
            let block = Block::default()
                .title(" Archive File ")
                .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow));

            let name = path.file_name().unwrap_or_default().to_string_lossy();
            let lines = vec![
                Line::from(Span::styled(
                    format!("Single file '{}'. Archive anyway?", name),
                    Style::default().fg(Color::White),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(" yes  ", Style::default().fg(Color::DarkGray)),
                    Span::styled("n", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                    Span::styled(" no", Style::default().fg(Color::DarkGray)),
                ]),
            ];

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::ConfirmQuit { active_tasks } => {
            let block = Block::default()
                .title(" Quit ")
                .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow));

            let lines = vec![
                Line::from(Span::styled(
                    format!("{} task(s) running. Quit?", active_tasks),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                )),
                Line::from(Span::styled(
                    "Active tasks will be cancelled. Partial zips will be deleted.",
                    Style::default().fg(Color::DarkGray),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(" quit  ", Style::default().fg(Color::DarkGray)),
                    Span::styled("n", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                    Span::styled(" cancel", Style::default().fg(Color::DarkGray)),
                ]),
            ];

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::OverwriteZip { path, .. } => {
            let block = Block::default()
                .title(" Overwrite ")
                .title_style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow));

            let zip_name = format!("{}.zip", path.file_name().unwrap_or_default().to_string_lossy());
            let lines = vec![
                Line::from(Span::styled(
                    format!("'{}' already exists. Overwrite?", zip_name),
                    Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
                )),
                Line::from(""),
                Line::from(vec![
                    Span::styled("y", Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)),
                    Span::styled(" overwrite  ", Style::default().fg(Color::DarkGray)),
                    Span::styled("n", Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
                    Span::styled(" cancel", Style::default().fg(Color::DarkGray)),
                ]),
            ];

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::Error(msg) => {
            let block = Block::default()
                .title(" Error ")
                .title_style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Red));

            let lines = vec![
                Line::from(Span::styled(msg.clone(), Style::default().fg(Color::Red))),
                Line::from(""),
                Line::from(Span::styled(
                    "Press any key to close",
                    Style::default().fg(Color::DarkGray),
                )),
            ];

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }

        Dialog::TaskList => {
            let block = Block::default()
                .title(" Archive Tasks ")
                .title_style(Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD))
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Cyan));

            let tasks = app.archive_manager.all_tasks();
            let mut lines = Vec::new();

            if tasks.is_empty() {
                lines.push(Line::from(Span::styled(
                    "No archive tasks",
                    Style::default().fg(Color::DarkGray),
                )));
            } else {
                for task in &tasks {
                    let name = task.source_path.file_name().unwrap_or_default().to_string_lossy();
                    let status_str = match &task.status {
                        crate::actions::ArchiveStatus::Pending => "Pending".to_string(),
                        crate::actions::ArchiveStatus::Running { progress } => {
                            format!("{:.0}%", progress * 100.0)
                        }
                        crate::actions::ArchiveStatus::Completed { .. } => "Done".to_string(),
                        crate::actions::ArchiveStatus::Cancelled => "Cancelled".to_string(),
                        crate::actions::ArchiveStatus::Failed(e) => format!("Failed: {}", e),
                    };

                    let color = match &task.status {
                        crate::actions::ArchiveStatus::Completed { .. } => Color::Green,
                        crate::actions::ArchiveStatus::Failed(_) => Color::Red,
                        crate::actions::ArchiveStatus::Cancelled => Color::DarkGray,
                        _ => Color::Yellow,
                    };

                    lines.push(Line::from(vec![
                        Span::styled(format!("  #{} ", task.id), Style::default().fg(Color::DarkGray)),
                        Span::styled(name.to_string(), Style::default().fg(Color::White)),
                        Span::styled(format!(" [{}]", status_str), Style::default().fg(color)),
                    ]));
                }
            }

            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Press Esc to close",
                Style::default().fg(Color::DarkGray),
            )));

            let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
            frame.render_widget(paragraph, area);
        }
    }
}
