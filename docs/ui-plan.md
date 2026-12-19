# Taskboard desktop: UI plan

Goal: the Slint desktop app becomes a pixel-for-pixel copy of the web dashboard. It gets launched from the desktop launcher like any other app, and it replaces the web server on :3000.

## Source of truth

- `docs/reference/web-{overview,board,history,dialog}.png`: the web app captured at a 1440×1000 viewport with a device scale factor of 1.
- `docs/reference/{index.html,app.css,app.js}`: the exact markup, CSS and behaviour. **Every size, colour, radius, padding and font weight comes from `app.css`. Don't eyeball it.**
- Font: the CSS asks for `Inter, ui-sans-serif, system-ui`, but Inter isn't installed. The browser actually renders in **Liberation Sans**, so set `default-font-family: "Liberation Sans"` on the window to match the pixels. Monospace (the footer `code`) is JetBrainsMono Nerd Font.

## Design tokens (from `:root` in app.css)

| token | value | token | value |
|---|---|---|---|
| paper | #f5f3ee | green | #1d6552 |
| surface | #fffefa | green-dark | #164d40 |
| surface-2 | #fbfaf6 | green-pale | #e6f1ec |
| ink | #202522 | orange / pale | #c77a39 / #fbefe2 |
| muted | #737a74 | red / pale | #b75346 / #f9e9e6 |
| line | #e9e7df | blue / pale | #47748a / #e8f1f5 |
| radius | 18px | shadow | 0 12px 36px rgba(39,46,39,.045) |

Sidebar: bg #f0eee8, right border #e8e5dc, width 244px. Eyebrow and nav labels: 10px, weight 700, letter-spacing .13em, #8b9189. The rest (column dot colours, chip colours, the rotated "one step at a time" sticker and so on) comes from app.css as well.

**Keep the Omarchy live-theming** (`src/theme.rs`, the `theme.generation` watcher, the `ThemeColors` global). It's the user's call. Copy the layout, sizes, radii, type and spacing pixel-for-pixel; colours come from the current Omarchy theme:
- Extend `ThemeColors` so it holds every role the web UI uses (paper, surface, surface-2, sidebar, ink, muted, line, green/green-dark/green-pale, orange/red/blue with their pale variants).
- Derive the roles from `colors.toml`. Map background→paper, foreground→ink, accent→green, and color1/3/4→red/orange/blue. Mix surfaces, lines and pale variants from background, foreground and accent (for example surface = background lightened or darkened 3% toward foreground, pale = accent at ~12% over paper). That way it works for both dark and light themes.
- **When no Omarchy theme file exists, the fallback values are the exact web tokens below**, so the app with no theme is a true pixel copy of the web version.
- No colour literals in .slint files outside `ThemeColors` defaults.

## Layout (1440×1000 reference)

1. **Shell.** A 244px sidebar plus the main column. The main column has 46px side padding (content runs x=290…1394), a top bar ~74px tall with a 1px line under it, and a footer line.
2. **Sidebar.** Brand mark (37px green rounded square rotated -5°, three bars) with "Taskboard / your own little system". A full-width "Add a task" primary button with an `N` kbd hint. The WORKSPACE label. Nav items Overview (open count pill), Board and History, with an active state. A spacer. The "Stored on this device" card. "LOCAL TASKBOARD" plus a Download backup text button.
3. **Top bar.** Breadcrumb "Personal / {View}". A search box (280px, ⌕ icon, `/` kbd). A "New task" primary button.
4. **Overview.** Eyebrow with today's date in caps, the "Keep things moving." h1 and subtitle, and the rotated sticker on the right. Four stat cards (In motion, Coming up, Past due, Done this month), each with a tinted icon chip. Under those, a two-column grid: the Focus panel (tabs Do now / Inbox / Next with counts, a task list with checkbox, title, priority chip, project and notes, plus "Add something to the list") and the Activity panel (last 5 events, icon chip, title, summary, relative time like "16h ago", "See full history →"). Then the "Parked for later" panel with Later-task chips.
5. **Board.** Heading "The board" plus an Active tasks / Everything / Done / Dropped filter. The columns are 216px wide with a coloured dot, name, count and a dashed "+ Add to {column}" row. Each card shows the title, priority chip and project, plus a status dropdown and a "✓ Done" button. The board scrolls horizontally. Keep drag-and-drop between columns too: the desktop already supports it.
6. **History.** Heading plus a "Saved locally" badge. A panel with "Recent activity", "N events · kept in your local database" and a filter (All / Status changes / Task edits / New tasks). Each row shows the date, an icon chip, title, summary and time on the right.
7. **Task dialog.** A modal (520px) over a dimmed, blurred backdrop. Fields: What needs doing?, Importance (H/M/L with descriptions), Put it in (status), Due date, Area or project, Notes, an inline error, and Cancel / Save task. It's used both to create and to edit (clicking a task opens edit).
8. **Toast.** A bottom status toast, for example for backups.
9. **Keyboard.** `N` opens the new-task dialog, `/` focuses search, `Esc` closes the dialog. Keep visible focus rings (3px #84b9a5).

Slint has no CSS blur or box-shadow spread like the browser's, so use `drop-shadow-*` for shadows. Fake the backdrop blur with a translucent paper overlay. Native `<select>` elements become the house `ComboBox` styled to match, or a small custom dropdown.

## Backend changes (`src/tasks.rs`)

- `create(title, details, priority, status, project, due)`. Today `add()` only takes a title. Use the same validation as `update()`. The event summary is "Added to {Status}".
- `history(kind_filter)`, returning `kind` so rows can show the right icon.
- A relative-time formatter for Activity ("16h ago") and date/time splitting for History rows (local time).
- Make `move_to` the status-dropdown path. "✓ Done" is `move_to(id, "done")`.
- Backup stays as it is: it writes a timestamped file next to the DB. Show a toast with the path.

## Anomalies to fix

1. **Web overview: notes render unstyled.** In the Focus list, task notes show as 16px black body text. They should be muted 12–13px with at most 2 lines. Do the styled version in the desktop app.
2. **"Moved from Do to Do" junk events.** The web server logs a no-op move. The desktop `move_to` already skips these. Hide existing no-op events in history (`from_status = to_status AND kind = 'status'`).
3. **The desktop header clips.** Hyprland tiles the window narrower than `min-width`. The layout has to hold down to ~900px logical width: the board scrolls horizontally, and the overview grid stacks to one column below ~1100px.
4. **The drag handle overlaps card titles.** It goes away with the web card design.
5. **`visible:` inside layouts still takes space in Slint.** Always use `if` for conditional layout children.

## Desktop integration

- `cargo build --release`, then install to `~/.local/bin/taskboard`.
- Window: set the app ID / Wayland class to `taskboard`, and the title to "Taskboard".
- Icon: an SVG of the brand mark (green rounded square, three pale bars) at `~/.local/share/icons/hicolor/scalable/apps/taskboard.svg`. Use it as the window icon too.
- `~/.local/share/applications/taskboard.desktop` (Name=Taskboard, Exec=…/taskboard, Icon=taskboard, Categories=Office;ProjectManagement;, StartupWMClass=taskboard). Then run `update-desktop-database ~/.local/share/applications`.
- Data: keep sharing the existing DB (`DEFAULT_DATA_DIR`). Don't move or copy the user's data.

## Retire the web server (port 3000)

The server is the systemd user unit `taskboard.service` (`~/Projects/taskboard/app.py`, `Restart=on-failure`). Run `systemctl --user disable --now taskboard.service`, then confirm `ss -ltn` no longer shows 127.0.0.1:3000. Don't delete the unit file, the web code or the data.

## Verification

1. `cargo build` with zero warnings. Add `cargo test` covering create, move (including the no-op), update validation and history filtering, against a temporary `TASKBOARD_DATA_DIR`.
2. Run against a **copy** of the DB in a temp dir. Float the window and resize it to 1440×1000 logical pixels with `hyprctl` (match by class `taskboard`), then screenshot each view and the dialog with `grim`. Compare against `docs/reference/*.png` (`magick compare -metric AE` or side-by-side) and iterate until layout, spacing, colours and type line up.
3. Launch from the `.desktop` entry and confirm it opens.
