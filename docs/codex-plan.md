# Taskboard desktop implementation plan

## Scope and source of truth

- Reproduce the four 1440×1000 references using the exact layout, sizes, radii, typography, spacing, and responsive thresholds in `docs/reference/app.css`.
- Keep live Omarchy theming. `src/theme.rs`, the `theme.generation` watcher, `notify`, and the `ThemeColors` global remain in place.
- Extend `ThemeColors` for every colour role used by the web UI: paper, surface, surface-2, sidebar/sidebar-line, ink, muted/faint, line, green/green-dark/green-pale, orange/pale, red/pale, blue/pale, purple board-column dot, focus, accent foreground, and the panel/dialog/toast shadows.
- Derive colours from `colors.toml`: background→paper, foreground→ink, accent→green, color1→red, color3→orange, color4→blue. Derive surfaces, lines, and pale variants by mixing background, foreground, and accent so both dark and light themes remain legible. With no theme file, use the exact web palette from `app.css` as the `ThemeColors` fallback values. Keep colour literals out of `.slint` files except in those defaults.
- Set Liberation Sans as the window default font to match the browser rendering. Preserve the existing SQLite schema and default database path; use only temp data or a copied database for tests and visual runs.

## File-by-file changes

- `docs/codex-plan.md`: this implementation checklist, updated for live theme preservation and role mapping.
- `ui/main.slint`: replace the board-only screen with the shared theme roles, 244px sidebar, top bar, Overview/Board/History views, task dialog, toast, keyboard handling, and responsive layouts down to 900px. Preserve drag/drop and use conditional `if` children for conditional layout content.
- `src/main.rs`: connect create/edit/move/history/filter/search/backup callbacks, computed view models, dialog state, shortcuts, and toast feedback. Set app ID/class and title to `taskboard` / `Taskboard`, and use the SVG window icon where supported.
- `src/tasks.rs`: finish validated task creation, history kind/filter and local date/time/relative display data, no-op move handling, summary counts, transactional updates, and backup behavior. Keep tests isolated with temporary `TASKBOARD_DATA_DIR` values.
- `src/theme.rs`, `Cargo.toml`, `Cargo.lock`: retain the live theme watcher and `notify`; extend the theme model and parsing without removing the watcher or global.
- `docs/screenshots/`: save final fallback-palette Overview, Board, History, and dialog captures from a run against a temporary database copy, plus one capture using the live Omarchy theme.
- `~/.local/bin/taskboard`, `~/.local/share/icons/hicolor/scalable/apps/taskboard.svg`, and `~/.local/share/applications/taskboard.desktop`: install the release binary, brand-mark SVG, and launcher entry; refresh the desktop database.

## UI areas

- Shell/sidebar/top bar: match the 244px navigation rail, breadcrumb/search/create controls, local storage card, and backup action.
- Overview: date heading and sticker, four summary cards, Focus tabs and task rows, recent activity, and Later chips. Show notes as muted text capped at two lines.
- Board: filters, horizontally scrollable 216px columns, add rows, task cards, status dropdown and Done action, task editing, and drag/drop.
- History: saved-locally badge, event filter, and rows with date, kind icon, title, summary, and local time.
- Task dialog: create/edit title, importance, status, due date, project, notes, inline validation, cancel/save; Escape closes it.
- Toast and shortcuts: transient feedback; N opens creation, / focuses search, Esc closes the dialog; visible focus rings.

## Backend and regression tests

Use a unique temporary directory per test, set `TASKBOARD_DATA_DIR` before opening the repository, and clean up afterward. Cover:

- Create persists each field and logs `Added to {Status}` as a `created` event.
- Create/update reject invalid title, detail/project lengths, priority, status, and due date without partial writes.
- Move updates status and records one event; a same-status move records none; missing tasks return an error.
- History returns kind, filters `all/status/updated/created`, and hides legacy no-op status events.
- Summary counts and timestamped sibling backups remain correct.

## Verification and integration

1. Inspect the final diff; do not touch web source, the real database, or unrelated user changes.
2. Run formatting, `cargo build` with zero warnings, and `cargo test` using temporary data.
3. Build release and install the binary, SVG icon, and `.desktop` entry; run `update-desktop-database`.
4. Copy the database into a fresh temp directory and launch with `TASKBOARD_DATA_DIR` pointed there. Match window class `taskboard`; float and resize to 1440×1000, capture each view and dialog with `grim`, and compare to the references using the no-theme web-token fallback. Capture one additional view with the live Omarchy theme. Close app instances started for verification.
5. Launch from the desktop entry and confirm it opens.
6. Run `systemctl --user disable --now taskboard.service` and verify port 3000 is free with `ss -ltn`. Keep the unit, web code, and all data files.

## Known visual constraint

Slint has no CSS backdrop blur or browser-style shadow spread. Use a translucent overlay and Slint drop shadows as the closest native rendering.
