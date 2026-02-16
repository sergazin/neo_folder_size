# neo_folder_size

Fast terminal UI for disk space analysis and cleanup. Scan directories, visualize what's eating your disk, delete or compress the heavyweights — all without leaving the terminal.

![screenshot](./assets/screenshot.png)

## Features

- **Background scanning** — sizes calculate in a separate thread, UI stays responsive
- **Size-sorted view** — largest items float to the top, color-coded red/yellow/green by relative weight
- **Visual bars** — proportional bar charts next to every entry
- **Details panel** — file metadata, directory top-N breakdown, text file preview, compressibility estimate
- **Safe delete** — moves to OS Trash (macOS), never `rm -rf`
- **Zip & compress** — archive folders in background with live progress bar, auto-trash original after completion
- **Storage folder** — designate a folder as archive storage, `Z` zips and moves there in one step
- **Multi-select** — `Space` to toggle, then batch delete/zip
- **Vim navigation** — `j`/`k`, `gg`/`G`, `h`/`l`, `/` search with `n`/`N`
- **Size cache** — revisiting a directory is instant

## Install

From GitHub:

```bash
cargo install --git https://github.com/sergazin/neo_folder_size
```

Or from a local clone:

```bash
cargo install --path .
```

Or build and run directly:

```bash
cargo run --release
```

## Usage

```bash
# Analyze current directory
neo_folder_size

# Analyze a specific path
neo_folder_size /path/to/directory
```

## Keybindings

### Navigation

| Key | Action |
|---|---|
| `j` / `↓` | Move down |
| `k` / `↑` | Move up |
| `Enter` / `l` / `→` | Open directory |
| `Esc` / `h` / `←` | Go back (quit at root) |
| `gg` | Jump to top |
| `G` | Jump to bottom |

### Search

| Key | Action |
|---|---|
| `/` | Start search |
| `n` | Next match |
| `N` | Previous match |
| `Enter` | Confirm |
| `Esc` | Cancel |

### Actions

| Key | Action |
|---|---|
| `d` | Delete to Trash |
| `z` | Zip in-place (archive + trash original) |
| `Z` | Zip + move to storage folder |
| `S` | Set/unset storage folder |
| `Space` | Toggle selection |
| `o` | Reveal in Finder |
| `r` | Rescan current directory |

### System

| Key | Action |
|---|---|
| `C` | View archive task list |
| `?` | Toggle help panel |
| `q` | Quit |
| `Ctrl+C` | Force quit |

## How it works

1. On entering a directory, a background thread walks all children using `walkdir` and sends size updates over a channel
2. The UI polls for updates at 50ms intervals via `crossterm` events, keeping the interface responsive
3. Once scanning completes, entries sort by size (largest first) and the results are cached
4. Archive operations spawn their own threads — you can zip multiple folders simultaneously while continuing to browse
5. Zip archives use deflate compression. After successful archiving, the original is moved to Trash

## Project structure

```
src/
├── main.rs          # Terminal setup, event loop
├── app.rs           # Application state, navigation, actions
├── input.rs         # Keyboard event handling, vim chords
├── fs/
│   ├── entry.rs     # FsEntry type, size formatting
│   ├── scanner.rs   # Background directory scanner
│   └── mod.rs       # Directory reading
├── ui/
│   ├── file_list.rs # Left panel — file list with bars
│   ├── details.rs   # Right panel — metadata + preview
│   ├── header.rs    # Path + total size + scan status
│   ├── footer.rs    # Hotkeys + archive progress
│   ├── dialog.rs    # Confirmation dialogs
│   ├── help.rs      # Help panel
│   └── mod.rs       # Layout composition
└── actions/
    ├── archive.rs   # Background zip with progress
    ├── delete.rs     # Trash integration
    ├── storage.rs   # Storage folder manager
    └── mod.rs
```

## Tech stack

| Crate | Purpose |
|---|---|
| [ratatui](https://ratatui.rs) | Terminal UI framework |
| [crossterm](https://github.com/crossterm-rs/crossterm) | Cross-platform terminal I/O |
| [walkdir](https://github.com/BurntSushi/walkdir) | Recursive directory traversal |
| [zip](https://github.com/zip-rs/zip2) | ZIP archive creation (deflate) |
| [trash](https://github.com/Byron/trash-rs) | OS-native trash/recycle bin |
| [crossbeam-channel](https://github.com/crossbeam-rs/crossbeam) | Multi-producer channels for background threads |

## Author

**Arman Sergazin** — [sergazin.com](https://sergazin.com) — [arman@sergazin.com](mailto:arman@sergazin.com) — [github.com/sergazin](https://github.com/sergazin)

## License

MIT
