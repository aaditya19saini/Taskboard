# Taskboard Desktop

Rust and Slint desktop rewrite of the existing local Taskboard. The app uses the existing SQLite file and event-history schema directly; it does not start a web server.

## Current scope

- Native board with Inbox, Do, Next, Waiting, Later, Done, and Dropped columns.
- Drag tasks between columns; each move and its history row are saved in one SQLite transaction.
- Search, add and edit tasks (title, notes, importance, area, due date), activity history, summary counts, and manual SQLite backup.
- Omarchy palette loading and live updates from `~/.local/state/omarchy/current/theme/colors.toml`.

The original local web app at `~/Projects/taskboard` remains untouched. This directory was created from the available local source because GitHub was unreachable during setup; it is not a Git clone and has no upstream history yet.

## Data

By default, Taskboard opens:

`/home/aaditya/Documents/Codex/2026-12-14/and-the-next-one/outputs/local-task-dashboard/data/tasks.sqlite3`

Set `TASKBOARD_DATA_DIR` to use a different data directory. Backups are created alongside the database.

## Build and run

Rust dependencies are fetched from crates.io, so an initial build needs network access:

```sh
cargo run
```
