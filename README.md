# ClassroomManager

[![CI](https://github.com/Tarsier-AP/student_tracking_monitor/actions/workflows/ci.yml/badge.svg?branch=master)](https://github.com/Tarsier-AP/student_tracking_monitor/actions/workflows/ci.yml)

English | [Русский](README.ru.md)

![ClassroomManager main screen](docs/screenshots/main.webp)

## Description

ClassroomManager is a desktop application for managing a computer classroom: students, users, computers, seating queue, notes and room layout.

- **Tabs**: Main, Students, Queue, Computers.
- **Main**: classroom summary, computer states, occupied/free seats, and an interactive class map with drag-and-drop computer placement.
- **Students**: profiles with group and contacts; presence and task statuses; assignments with title, status, deadline and link; repositories; archive/restore and deletion; search by name or group and filters by status and in-class presence.
- **Users**: roles — administrator, supervisor, mentor, student; contacts; archive.
- **Computers**: name, room, capacity, availability (online, offline, maintenance), description, inventory code, MAC and IP addresses; archive; placement on the class map.
- **Queue**: enqueue and remove students, seat them at computers, and release them back to the queue.
- **Notes**: authored notes, editable only by their author; mentors and administrators can be note authors.
- **Settings**: interface language (Russian, English, auto), theme (system, light, dark), and UI scale.

## Supported platforms

Desktop (native GUI via eframe/egui): Linux (x86_64, arm64), macOS (x86_64, arm64), Windows (x86_64, arm64). CI builds and tests on all of these targets.

## Requirements

Rust 1.95 or newer. No additional system dependencies are required.

## Installation and first run

Clone the repository, then build and run:

```bash
git clone https://github.com/Tarsier-AP/student_tracking_monitor.git
cd student_tracking_monitor
cargo run --release
```

On first launch the app creates a `classroom_data/` folder in the current working directory and stores classroom data and settings there.

To use a custom data directory, pass its path as the first argument:

```bash
cargo run --release -- /path/to/your/classroom_data
```

## Data storage and format

Classroom data is stored as JSON inside the data directory using a generational store:
- Each successful save writes a new complete generation; previous generations are kept as backups (up to five).
- A legacy single-file format is migrated automatically on first load.
- If storage is temporarily read-only or corrupt, the app opens in read-only mode and offers a retry.

Application settings (language, theme, UI scale) are stored in `settings.json` inside the data directory. If the settings file is corrupt, defaults are loaded and the original is preserved as `settings.json.bak`; overwriting requires explicit confirmation in Settings.

## Backup and recovery

- Classroom data: old generations are retained automatically, so you can restore an earlier generation if needed.
- Settings: a corrupt `settings.json` is kept as `settings.json.bak` (or `.bak.N`) and can be overwritten only after you confirm in the Settings dialog.

## Language and theme settings

Open **Settings** (gear icon in the header) to change:

- **Language**: Russian, English, or Auto (follows the operating system). Requires no restart.
- **Theme**: System, Light, or Dark.
- **UI scale**: 75%–200%.

The data folder path is shown in Settings and can be copied to the clipboard.

## Known limitations

- Window geometry is not persisted between launches.
- No user authentication or multi-user access control beyond the note-author role policy.
- The version is not yet 1.0; see Cargo.toml for the current version.

## License

Copyright (c) 2026 Tarsier-AP

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for the full license text.
