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

## Build and run

Requires Rust 1.95 or newer:

```bash
cargo run --release
cargo run --release -- path/to/data
```

## License

Copyright (c) 2026 Tarsier-AP

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for the full license text.