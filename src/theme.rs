use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use slint::{Color, ComponentHandle, Weak};
use std::{fs, path::PathBuf};

use crate::MainWindow;

struct Palette {
    background: Option<String>,
    foreground: Option<String>,
    accent: Option<String>,
    active_border_color: Option<String>,
    color7: Option<String>,
    color1: Option<String>,
    color2: Option<String>,
    color3: Option<String>,
    color4: Option<String>,
}

pub fn apply(ui: &MainWindow) {
    let palette = read_palette().unwrap_or_else(Palette::fallback);
    let colors = ui.global::<ThemeColors>();
    colors.set_background(color(palette.background.as_deref(), "#22221b"));
    colors.set_foreground(color(palette.foreground.as_deref(), "#dcd9d6"));
    colors.set_accent(color(palette.accent.as_deref(), "#36a166"));
    colors.set_outline(color(palette.active_border_color.as_deref(), "#5f9182"));
    colors.set_muted(color(palette.color7.as_deref(), "#929181"));
    colors.set_priority_high(color(palette.color1.as_deref(), "#ba6236"));
    colors.set_priority_medium(color(palette.color3.as_deref(), "#a5980d"));
    colors.set_priority_low(color(palette.color2.as_deref(), "#7d9726"));
    colors.set_done(color(palette.color4.as_deref(), "#36a166"));
    colors.set_accent_foreground(contrast_color(color(palette.accent.as_deref(), "#36a166")));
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
            "active_border_color" => &mut palette.active_border_color,
            "color7" => &mut palette.color7,
            "color1" => &mut palette.color1,
            "color2" => &mut palette.color2,
            "color3" => &mut palette.color3,
            "color4" => &mut palette.color4,
            _ => continue,
        };
        *slot = Some(value.to_owned());
    }
    Some(palette)
}

fn color(value: Option<&str>, fallback: &str) -> Color {
    let value = value
        .filter(|value| value.len() == 7 && value.starts_with('#'))
        .unwrap_or(fallback);
    let Ok(rgb) = u32::from_str_radix(&value[1..], 16) else {
        return parse(fallback);
    };
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn parse(value: &str) -> Color {
    let rgb = u32::from_str_radix(&value[1..], 16).unwrap_or(0x22221b);
    Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn contrast_color(color: Color) -> Color {
    let luminance = |channel: u8| {
        let c = f64::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let l = 0.2126 * luminance(color.red())
        + 0.7152 * luminance(color.green())
        + 0.0722 * luminance(color.blue());
    if (l + 0.05) / 0.05 >= 1.05 / (l + 0.05) {
        Color::from_rgb_u8(0, 0, 0)
    } else {
        Color::from_rgb_u8(255, 255, 255)
    }
}

impl Palette {
    fn fallback() -> Self {
        Self {
            background: Some("#22221b".into()),
            foreground: Some("#dcd9d6".into()),
            accent: Some("#36a166".into()),
            active_border_color: Some("#5f9182".into()),
            color7: Some("#929181".into()),
            color1: Some("#ba6236".into()),
            color2: Some("#7d9726".into()),
            color3: Some("#a5980d".into()),
            color4: Some("#36a166".into()),
        }
    }
}
