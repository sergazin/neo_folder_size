use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::app::{App, Dialog, InputMode, VimChord};

pub fn handle_key(app: &mut App, key: KeyEvent) {
    match app.input_mode {
        InputMode::Search => handle_search_key(app, key),
        InputMode::Dialog => handle_dialog_key(app, key),
        InputMode::Help => handle_help_key(app, key),
        InputMode::Normal => handle_normal_key(app, key),
    }
}

fn handle_normal_key(app: &mut App, key: KeyEvent) {
    // Handle vim chord state
    if app.vim_chord == VimChord::WaitingG {
        app.vim_chord = VimChord::None;
        if key.code == KeyCode::Char('g') {
            app.move_to_top();
            return;
        }
        // Any other key cancels the chord
    }

    match key.code {
        // Quit
        KeyCode::Char('q') => app.request_quit(),
        KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
            app.should_quit = true;
        }

        // Navigation
        KeyCode::Char('j') | KeyCode::Down => app.move_cursor_down(),
        KeyCode::Char('k') | KeyCode::Up => app.move_cursor_up(),
        KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right => app.enter_directory(),
        KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left => app.go_back(),
        KeyCode::Char('g') => {
            app.vim_chord = VimChord::WaitingG;
        }
        KeyCode::Char('G') => app.move_to_bottom(),

        // Selection
        KeyCode::Char(' ') => {
            app.toggle_selection();
            app.move_cursor_down();
        }

        // Actions
        KeyCode::Char('d') => app.request_delete(),
        KeyCode::Char('z') => app.request_zip(false),
        KeyCode::Char('Z') => app.request_zip(true),
        KeyCode::Char('S') => app.set_storage(),
        KeyCode::Char('o') => app.open_in_finder(),
        KeyCode::Char('r') => app.rescan(),

        // Search
        KeyCode::Char('/') => app.start_search(),
        KeyCode::Char('n') => app.search_next(),
        KeyCode::Char('N') => app.search_prev(),

        // Help
        KeyCode::Char('?') => app.show_help(),

        // Task list
        KeyCode::Char('C') => app.show_task_list(),

        _ => {}
    }
}

fn handle_search_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Esc => {
            app.input_mode = InputMode::Normal;
            app.search_query.clear();
            app.search_matches.clear();
        }
        KeyCode::Enter => {
            app.input_mode = InputMode::Normal;
            // Keep cursor on current match
        }
        KeyCode::Backspace => {
            app.search_query.pop();
            app.update_search();
        }
        KeyCode::Char(c) => {
            app.search_query.push(c);
            app.update_search();
        }
        _ => {}
    }
}

fn handle_dialog_key(app: &mut App, key: KeyEvent) {
    let dialog = match app.dialog.take() {
        Some(d) => d,
        None => {
            app.input_mode = InputMode::Normal;
            return;
        }
    };

    match key.code {
        KeyCode::Char('y') | KeyCode::Enter => {
            match dialog {
                Dialog::ConfirmDelete { paths, .. } => {
                    app.input_mode = InputMode::Normal;
                    app.execute_delete(paths);
                }
                Dialog::ConfirmZip { paths, to_storage } => {
                    app.input_mode = InputMode::Normal;
                    app.execute_zip(paths, to_storage);
                }
                Dialog::ConfirmSymlinkArchive { path, to_storage } => {
                    app.input_mode = InputMode::Normal;
                    app.execute_zip(vec![path], to_storage);
                }
                Dialog::ConfirmSingleFileArchive { path, to_storage } => {
                    app.input_mode = InputMode::Normal;
                    app.execute_zip(vec![path], to_storage);
                }
                Dialog::ConfirmQuit { .. } => {
                    // Cancel all tasks and quit
                    let task_ids: Vec<usize> = app.archive_manager.active_tasks().iter().map(|t| t.id).collect();
                    for id in task_ids {
                        app.archive_manager.cancel_task(id);
                    }
                    app.should_quit = true;
                }
                Dialog::OverwriteZip { path, to_storage } => {
                    // Delete existing zip first
                    let zip_name = format!("{}.zip", path.file_name().unwrap_or_default().to_string_lossy());
                    let zip_path = path.parent().unwrap_or(&path).join(&zip_name);
                    let _ = std::fs::remove_file(&zip_path);
                    app.input_mode = InputMode::Normal;
                    app.execute_zip(vec![path], to_storage);
                }
                Dialog::Error(_) => {
                    app.input_mode = InputMode::Normal;
                }
                Dialog::TaskList => {
                    app.input_mode = InputMode::Normal;
                }
            }
        }
        KeyCode::Char('n') | KeyCode::Esc => {
            app.input_mode = InputMode::Normal;
            // Dialog already taken and dropped
        }
        _ => {
            // Put dialog back
            app.dialog = Some(dialog);
        }
    }
}

fn handle_help_key(app: &mut App, key: KeyEvent) {
    match key.code {
        KeyCode::Char('?') | KeyCode::Esc => {
            app.input_mode = InputMode::Normal;
        }
        KeyCode::Char('q') => {
            app.input_mode = InputMode::Normal;
            app.request_quit();
        }
        _ => {}
    }
}
