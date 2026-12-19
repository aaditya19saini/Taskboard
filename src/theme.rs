use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use slint::{Color, ComponentHandle, Weak};
use std::{fs, path::PathBuf};

use crate::{MainWindow, ThemeColors};

#[derive(Clone)]
struct Palette {
    background: String,
    foreground: String,
    accent: String,
    red: String,
    orange: String,
    blue: String,
}

pub fn apply(ui: &MainWindow) {
    let colors = ui.global::<ThemeColors>();
    let Some(palette) = read_palette() else {
        colors.set_paper(color("#f5f3ee"));
        colors.set_surface(color("#fffefa"));
        colors.set_surface2(color("#fbfaf6"));
        colors.set_sidebar(color("#f0eee8"));
        colors.set_sidebar_line(color("#e8e5dc"));
        colors.set_ink(color("#202522"));
        colors.set_muted(color("#737a74"));
        colors.set_faint(color("#8b9189"));
        colors.set_line(color("#e9e7df"));
        colors.set_green(color("#1d6552"));
        colors.set_green_dark(color("#164d40"));
        colors.set_green_pale(color("#e6f1ec"));
        colors.set_orange(color("#c77a39"));
        colors.set_orange_pale(color("#fbefe2"));
        colors.set_red(color("#b75346"));
        colors.set_red_pale(color("#f9e9e6"));
        colors.set_blue(color("#47748a"));
        colors.set_blue_pale(color("#e8f1f5"));
        colors.set_purple(color("#9a7aa6"));
        colors.set_focus(color("#84b9a5"));
        colors.set_accent_foreground(color("#fffefa"));
        return;
    };
    let paper = color(&palette.background);
    let ink = color(&palette.foreground);
    let green = color(&palette.accent);
    let dark = luminance(paper) < 0.5;
    let surface = blend(paper, ink, if dark { 0.055 } else { 0.018 });
    let surface2 = blend(paper, ink, if dark { 0.085 } else { 0.035 });
    let sidebar = blend(paper, ink, if dark { 0.11 } else { 0.045 });
    let line = blend(paper, ink, if dark { 0.18 } else { 0.10 });
    let muted = blend(ink, paper, if dark { 0.42 } else { 0.48 });
    let faint = blend(
        muted,
        if dark { ink } else { paper },
        if dark { 0.35 } else { 0.25 },
    );
    let sidebar_line = blend(sidebar, paper, 0.5);
    let green_pale = blend(paper, green, if dark { 0.25 } else { 0.12 });
    let orange = color(&palette.orange);
    let red = color(&palette.red);
    let blue = color(&palette.blue);
    let purple = blend(blue, red, 0.5);
    colors.set_paper(paper);
    colors.set_surface(surface);
    colors.set_surface2(surface2);
    colors.set_sidebar(sidebar);
    colors.set_sidebar_line(sidebar_line);
    colors.set_ink(ink);
    colors.set_muted(muted);
    colors.set_faint(faint);
    colors.set_line(line);
    colors.set_green(green);
    colors.set_green_dark(blend(green, if dark { ink } else { paper }, 0.20));
    colors.set_green_pale(green_pale);
    colors.set_orange(orange);
    colors.set_orange_pale(blend(paper, orange, if dark { 0.25 } else { 0.12 }));
    colors.set_red(red);
    colors.set_red_pale(blend(paper, red, if dark { 0.25 } else { 0.12 }));
    colors.set_blue(blue);
    colors.set_blue_pale(blend(paper, blue, if dark { 0.25 } else { 0.12 }));
    colors.set_purple(purple);
    colors.set_focus(blend(
        green,
        if dark { ink } else { paper },
        if dark { 0.42 } else { 0.32 },
    ));
    colors.set_shadow(paper.with_alpha(if dark { 0.16 } else { 0.04 }));
    colors.set_dialog_shadow(paper.with_alpha(if dark { 0.44 } else { 0.27 }));
    colors.set_toast_shadow(paper.with_alpha(if dark { 0.32 } else { 0.20 }));
    colors.set_accent_foreground(if luminance(green) > 0.4 { paper } else { ink });
}

pub fn watch(ui: Weak<MainWindow>) -> Option<RecommendedWatcher> {
    let state_dir = dirs_state_dir()?;
    let mut watcher = RecommendedWatcher::new(
        move |event: notify::Result<notify::Event>| {
            let Ok(event) = event else { return };
            let relevant = matches!(
                event.kind,
                EventKind::Create(_) | EventKind::Modify(_) | EventKind::Remove(_)
            ) && event.paths.iter().any(|path| {
                path.file_name()
                    .is_some_and(|name| name == "theme.generation")
            });
            if relevant {
                let ui = ui.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(ui) = ui.upgrade() {
                        apply(&ui);
                    }
                });
            }
        },
        Config::default(),
    )
    .ok()?;
    watcher
        .watch(&state_dir, RecursiveMode::NonRecursive)
        .ok()?;
    Some(watcher)
}

fn dirs_state_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/state/omarchy/current"))
}

fn read_palette() -> Option<Palette> {
    if std::env::var_os("TASKBOARD_NO_THEME").is_some() {
        return None;
    }
    let path = std::env::var_os("HOME")?;
    let path = PathBuf::from(path).join(".local/state/omarchy/current/theme/colors.toml");
    let source = fs::read_to_string(path).ok()?;
    let mut palette = Palette::fallback();
    for line in source.lines() {
        let Some((key, raw)) = line.split_once('=') else {
            continue;
        };
        let raw = raw.trim();
        let value = match raw.chars().next() {
            Some(quote @ ('"' | '\'')) => raw[1..].split_once(quote).map(|(value, _)| value),
            _ => raw.split_whitespace().next(),
        };
        let Some(value) = value.filter(|value| value.len() == 7 && value.starts_with('#')) else {
            continue;
        };
        let slot = match key.trim() {
            "background" => &mut palette.background,
            "foreground" => &mut palette.foreground,
            "accent" => &mut palette.accent,
            "color1" => &mut palette.red,
            "color3" => &mut palette.orange,
            "color4" => &mut palette.blue,
            _ => continue,
        };
        *slot = value.to_owned();
    }
    Some(palette)
}

fn color(hex: &str) -> Color {
    let rgb = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0);
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn blend(from: Color, to: Color, amount: f32) -> Color {
    let channel =
        |a: u8, b: u8| (f32::from(a) * (1.0 - amount) + f32::from(b) * amount).round() as u8;
    Color::from_rgb_u8(
        channel(from.red(), to.red()),
        channel(from.green(), to.green()),
        channel(from.blue(), to.blue()),
    )
}

fn luminance(color: Color) -> f32 {
    (0.2126 * f32::from(color.red())
        + 0.7152 * f32::from(color.green())
        + 0.0722 * f32::from(color.blue()))
        / 255.0
}

impl Palette {
    fn fallback() -> Self {
        Self {
            background: "#f5f3ee".into(),
            foreground: "#202522".into(),
            accent: "#1d6552".into(),
            red: "#b75346".into(),
            orange: "#c77a39".into(),
            blue: "#47748a".into(),
        }
    }
}
