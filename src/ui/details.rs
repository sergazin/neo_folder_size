use std::fs;
use std::time::UNIX_EPOCH;

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

use crate::app::App;
use crate::fs::{EntryKind, format_size};

fn format_time(time: std::time::SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = duration.as_secs();
    // Simple date formatting without external crate
    let days = secs / 86400;
    let years = 1970 + days / 365;
    let remaining_days = days % 365;
    let months = remaining_days / 30 + 1;
    let day = remaining_days % 30 + 1;
    format!("{:04}-{:02}-{:02}", years, months, day)
}

fn is_text_file(name: &str) -> bool {
    let text_exts = [
        "txt", "md", "rs", "js", "ts", "py", "rb", "go", "c", "h", "cpp", "hpp",
        "java", "kt", "swift", "sh", "bash", "zsh", "fish", "toml", "yaml", "yml",
        "json", "xml", "html", "css", "scss", "less", "sql", "lua", "vim", "el",
        "hs", "ml", "ex", "exs", "erl", "clj", "lisp", "r", "jl", "dart", "php",
        "pl", "pm", "conf", "cfg", "ini", "env", "gitignore", "dockerignore",
        "makefile", "cmake", "gradle", "lock", "log", "csv", "tsv",
    ];

    let lower = name.to_lowercase();
    // Check extension
    if let Some(ext) = lower.rsplit('.').next() {
        if text_exts.contains(&ext) {
            return true;
        }
    }
    // Check full filename
    let basenames = ["makefile", "dockerfile", "gemfile", "rakefile", "license", "readme"];
    basenames.iter().any(|b| lower == *b)
}

fn try_read_preview(path: &std::path::Path, max_lines: usize) -> Option<Vec<String>> {
    let metadata = fs::metadata(path).ok()?;
    if metadata.len() > 1_000_000 {
        return None; // Skip files > 1MB
    }

    let content = fs::read(path).ok()?;
    // Heuristic: check first 512 bytes for binary
    let check_len = content.len().min(512);
    let printable = content[..check_len]
        .iter()
        .filter(|&&b| b >= 0x20 || b == b'\n' || b == b'\r' || b == b'\t')
        .count();
    if (printable as f64 / check_len as f64) < 0.9 {
        return None; // Binary file
    }

    let text = String::from_utf8_lossy(&content);
    let lines: Vec<String> = text.lines().take(max_lines).map(|l| l.to_string()).collect();
    Some(lines)
}

pub fn draw(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::NONE)
        .title(" Details ")
        .title_style(Style::default().fg(Color::White).add_modifier(Modifier::BOLD));

    let entry = match app.current_entry() {
        Some(e) => e,
        None => {
            let text = Paragraph::new(Line::from(Span::styled(
                "Select an item to see details",
                Style::default().fg(Color::DarkGray),
            )))
            .block(block);
            frame.render_widget(text, area);
            return;
        }
    };

    let mut lines = Vec::new();

    // Icon and name
    lines.push(Line::from(vec![
        Span::styled(
            format!("{} ", entry.icon()),
            Style::default().fg(Color::Yellow),
        ),
        Span::styled(
            &entry.name,
            Style::default().fg(Color::White).add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(""));

    // Type
    let type_str = match &entry.kind {
        EntryKind::Directory => "Directory",
        EntryKind::File => "File",
        EntryKind::Symlink { .. } => "Symlink",
        EntryKind::PermissionDenied => "Permission Denied",
    };
    lines.push(Line::from(vec![
        Span::styled("Type: ", Style::default().fg(Color::DarkGray)),
        Span::styled(type_str, Style::default().fg(Color::White)),
    ]));

    // Size
    if let Some(size) = entry.size {
        lines.push(Line::from(vec![
            Span::styled("Size: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format_size(size), Style::default().fg(Color::White)),
        ]));
    }

    // Modified
    if let Some(modified) = entry.modified {
        lines.push(Line::from(vec![
            Span::styled("Modified: ", Style::default().fg(Color::DarkGray)),
            Span::styled(format_time(modified), Style::default().fg(Color::White)),
        ]));
    }

    // Path
    lines.push(Line::from(vec![
        Span::styled("Path: ", Style::default().fg(Color::DarkGray)),
        Span::styled(
            entry.path.display().to_string(),
            Style::default().fg(Color::DarkGray),
        ),
    ]));

    // Symlink target
    if let EntryKind::Symlink { target } = &entry.kind {
        lines.push(Line::from(vec![
            Span::styled("Target: ", Style::default().fg(Color::DarkGray)),
            Span::styled(
                target.display().to_string(),
                Style::default().fg(Color::Cyan),
            ),
        ]));
    }

    // Directory: show top items by size
    if matches!(entry.kind, EntryKind::Directory) {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            "Top by size:",
            Style::default().fg(Color::Yellow),
        )));

        // Read sub-entries and sort by cached size
        let sub_entries = crate::fs::read_entries(&entry.path);
        let mut sized: Vec<_> = sub_entries
            .iter()
            .filter_map(|e| {
                app.sizes.get(&e.path).or(e.size.as_ref()).map(|&s| (e.name.clone(), s))
            })
            .collect();
        sized.sort_by(|a, b| b.1.cmp(&a.1));

        let max_items = (area.height as usize).saturating_sub(lines.len() + 4).min(8);
        let bar_width = 8;

        if let Some(max_size) = sized.first().map(|s| s.1) {
            for (name, size) in sized.iter().take(max_items) {
                let ratio = if max_size > 0 {
                    *size as f64 / max_size as f64
                } else {
                    0.0
                };
                let filled = ((ratio * bar_width as f64).round() as usize).min(bar_width);
                let bar = format!(
                    "{}{}",
                    "\u{2588}".repeat(filled),
                    "\u{2591}".repeat(bar_width - filled)
                );
                lines.push(Line::from(vec![
                    Span::styled(format!("  {} ", bar), Style::default().fg(Color::Cyan)),
                    Span::styled(name.clone(), Style::default().fg(Color::White)),
                    Span::styled(format!(" {}", format_size(*size)), Style::default().fg(Color::DarkGray)),
                ]));
            }
        }

        // Items count
        if let Ok(rd) = std::fs::read_dir(&entry.path) {
            let count = rd.count();
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("Items: ", Style::default().fg(Color::DarkGray)),
                Span::styled(count.to_string(), Style::default().fg(Color::White)),
            ]));
        }
    }

    // File: extension, MIME guess, compressibility
    if matches!(entry.kind, EntryKind::File) {
        if let Some(ext) = entry.path.extension() {
            lines.push(Line::from(vec![
                Span::styled("Extension: ", Style::default().fg(Color::DarkGray)),
                Span::styled(
                    format!(".{}", ext.to_string_lossy()),
                    Style::default().fg(Color::White),
                ),
            ]));
        }

        // Compressibility estimate
        let ext_str = entry.path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let compressibility = match ext_str.as_str() {
            "zip" | "gz" | "bz2" | "xz" | "7z" | "rar" | "zst" | "br" => "Low (already compressed)",
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "mp4" | "mp3" | "flac" | "ogg" | "avi" | "mkv" => "Low (media)",
            "txt" | "md" | "log" | "csv" | "json" | "xml" | "html" | "css" | "js" | "ts" | "rs" | "py" => "High (text)",
            "pdf" | "doc" | "docx" | "xls" | "xlsx" => "Medium",
            _ => "Unknown",
        };
        lines.push(Line::from(vec![
            Span::styled("Compressibility: ", Style::default().fg(Color::DarkGray)),
            Span::styled(compressibility, Style::default().fg(Color::White)),
        ]));

        // Text preview
        if is_text_file(&entry.name) || entry.path.extension().is_none() {
            let available_lines = (area.height as usize).saturating_sub(lines.len() + 3);
            if available_lines > 2 {
                if let Some(preview_lines) = try_read_preview(&entry.path, available_lines) {
                    lines.push(Line::from(""));
                    lines.push(Line::from(Span::styled(
                        "\u{2500} Preview \u{2500}",
                        Style::default().fg(Color::DarkGray),
                    )));
                    for pl in preview_lines {
                        let max_width = area.width as usize - 2;
                        let truncated = if pl.chars().count() > max_width {
                            let s: String = pl.chars().take(max_width.saturating_sub(3)).collect();
                            format!("{}...", s)
                        } else {
                            pl
                        };
                        lines.push(Line::from(Span::styled(
                            truncated,
                            Style::default().fg(Color::Gray),
                        )));
                    }
                }
            }
        }
    }

    // Keyboard hints at bottom
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("j/k", Style::default().fg(Color::Cyan)),
        Span::styled(":nav ", Style::default().fg(Color::DarkGray)),
        Span::styled("Enter", Style::default().fg(Color::Cyan)),
        Span::styled(":open ", Style::default().fg(Color::DarkGray)),
        Span::styled("d", Style::default().fg(Color::Cyan)),
        Span::styled(":del ", Style::default().fg(Color::DarkGray)),
        Span::styled("z", Style::default().fg(Color::Cyan)),
        Span::styled(":zip ", Style::default().fg(Color::DarkGray)),
        Span::styled("?", Style::default().fg(Color::Cyan)),
        Span::styled(":help", Style::default().fg(Color::DarkGray)),
    ]));

    let paragraph = Paragraph::new(lines).block(block).wrap(Wrap { trim: false });
    frame.render_widget(paragraph, area);
}
