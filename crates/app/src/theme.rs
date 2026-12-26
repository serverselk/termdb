//! "TERMDB" slate UI theme for Rune.
//!
//! Ships with a deep-navy default palette and can hot-swap to an active
//! [Omarchy](https://omarchy.org/) theme's colours (`colors.toml`). All reads
//! are best-effort and read-only: on machines without Omarchy (or non-Linux)
//! the default navy palette is used and nothing is ever modified.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use rune::Color;
use serde::Deserialize;

// Default slate navy palette (also the fallback for missing Omarchy colours).
pub const BG: u32 = 0x0f_14_1c;
pub const CARD: u32 = 0x17_1d_27;
pub const RAISED: u32 = 0x1d_25_30;
pub const HOVER: u32 = 0x24_2e_3d;
pub const GRID: u32 = 0x28_31_41;
pub const BORDER_STRONG: u32 = 0x3b_47_59;
pub const TEXT: u32 = 0xd7_de_e8;
pub const TEXT_DIM: u32 = 0x82_93_a8;
pub const BLUE: u32 = 0x4f_8d_ff;
pub const BLUE_DARK: u32 = 0x36_6b_d0;
pub const BLUE_SOFT: u32 = 0x1b_2a_43;
pub const RED: u32 = 0xe5_53_4b;
pub const RED_DARK: u32 = 0xb4_3d_38;
pub const GREEN: u32 = 0x2f_ce_72;
pub const AMBER: u32 = 0xe0_a9_4b;

/// The full set of colours the UI derives from. Read via [`palette()`] so UI
/// modules always render with the currently active (possibly Omarchy) theme.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    pub bg: Color,
    pub card: Color,
    pub raised: Color,
    pub hover: Color,
    pub grid: Color,
    pub border_strong: Color,
    pub text: Color,
    pub text_dim: Color,
    pub blue: Color,
    pub blue_dark: Color,
    pub blue_soft: Color,
    pub red: Color,
    pub red_dark: Color,
    pub green: Color,
    pub amber: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            bg: Color::srgb(BG),
            card: Color::srgb(CARD),
            raised: Color::srgb(RAISED),
            hover: Color::srgb(HOVER),
            grid: Color::srgb(GRID),
            border_strong: Color::srgb(BORDER_STRONG),
            text: Color::srgb(TEXT),
            text_dim: Color::srgb(TEXT_DIM),
            blue: Color::srgb(BLUE),
            blue_dark: Color::srgb(BLUE_DARK),
            blue_soft: Color::srgb(BLUE_SOFT),
            red: Color::srgb(RED),
            red_dark: Color::srgb(RED_DARK),
            green: Color::srgb(GREEN),
            amber: Color::srgb(AMBER),
        }
    }
}

/// Current active palette, shared with every UI module.
static CURRENT: OnceLock<Mutex<Palette>> = OnceLock::new();

/// The palette UI code should render with right now.
pub fn palette() -> Palette {
    CURRENT
        .get()
        .and_then(|m| m.lock().ok())
        .map(|guard| guard.clone())
        .unwrap_or_default()
}

pub fn set_current(palette: &Palette) {
    let lock = CURRENT.get_or_init(|| Mutex::new(palette.clone()));
    if let Ok(mut guard) = lock.lock() {
        *guard = palette.clone();
    }
}

impl Palette {
    /// Best-effort build from an Omarchy `colors.toml`.
    ///
    /// Every absent/unknown field falls back to the default navy value and an
    /// unreadable file yields `None` (caller keeps whatever it had before), so
    /// a partial or broken theme can never break the UI.
    pub fn from_omarchy(path: &Path) -> Option<Palette> {
        let text = std::fs::read_to_string(path).ok()?;
        let t: OmarchyToml = toml::from_str(&text).ok()?;

        let mut p = Palette::default();
        let accent = pick(&t.accent).or_else(|| pick(&t.blue));
        let selection = pick(&t.selection);
        let muted = pick(&t.muted);
        let bg = pick(&t.background);
        let dark = pick(&t.dark_background);
        let darker = pick(&t.darker_background);
        let lighter = pick(&t.lighter_background);
        let fg = pick(&t.foreground).or_else(|| pick(&t.bright_foreground));
        let dfg = pick(&t.dark_foreground);

        p.bg = darker.or(dark).or(bg).unwrap_or(p.bg);
        p.card = dark.or(bg).unwrap_or(p.card);
        p.raised = bg.or(lighter).unwrap_or(p.raised);
        p.hover = lighter.or(bg).unwrap_or(p.hover);
        p.grid = lighter.or(muted).unwrap_or(p.grid);
        p.border_strong = muted.or(lighter).unwrap_or(p.border_strong);
        p.text = fg.unwrap_or(p.text);
        p.text_dim = dfg.or(muted).unwrap_or(p.text_dim);
        p.blue = accent.unwrap_or(p.blue);
        p.blue_dark = selection.or(accent).unwrap_or(p.blue_dark);
        p.blue_soft = selection.unwrap_or(p.blue_soft);
        p.red = pick(&t.red).unwrap_or(p.red);
        p.red_dark = pick(&t.bright_red).or(pick(&t.red)).unwrap_or(p.red_dark);
        p.green = pick(&t.green).unwrap_or(p.green);
        p.amber = pick(&t.yellow).unwrap_or(p.amber);
        Some(p)
    }
}

#[derive(Default, Deserialize)]
struct OmarchyToml {
    #[allow(dead_code)]
    mode: Option<String>,
    accent: Option<String>,
    selection: Option<String>,
    muted: Option<String>,
    background: Option<String>,
    dark_background: Option<String>,
    darker_background: Option<String>,
    lighter_background: Option<String>,
    foreground: Option<String>,
    dark_foreground: Option<String>,
    bright_foreground: Option<String>,
    red: Option<String>,
    bright_red: Option<String>,
    green: Option<String>,
    yellow: Option<String>,
    blue: Option<String>,
}

fn pick(value: &Option<String>) -> Option<Color> {
    value.as_deref().and_then(parse_hex)
}

fn parse_hex(s: &str) -> Option<Color> {
    let hex = s.trim().strip_prefix('#').unwrap_or(s.trim());
    if hex.len() != 6 {
        return None;
    }
    let raw = u32::from_str_radix(hex, 16).ok()?;
    Some(Color::srgb(raw))
}

/// Live Omarchy theme follower.
///
/// Linux-only by design — Omarchy ships on Linux. It polls nothing but a
/// couple of lightweight stat/reads once per frame, is fully read-only, and
/// degrades to the default navy palette on any error, missing file, broken
/// TOML, or non-Linux platform. On macOS/Windows `new()` returns a disabled
/// watcher and `refresh` is a no-op.
pub struct ThemeWatcher {
    enabled: bool,
    state_path: PathBuf,
    config_dir: PathBuf,
    last: Option<(Option<String>, Option<std::time::SystemTime>)>,
}

impl ThemeWatcher {
    pub fn new() -> Self {
        let enabled = cfg!(target_os = "linux");
        if !enabled {
            return Self {
                enabled: false,
                state_path: PathBuf::new(),
                config_dir: PathBuf::new(),
                last: None,
            };
        }

        let state_dir = std::env::var_os("XDG_STATE_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home_dir().map(|h| h.join(".local/state")))
            .unwrap_or_else(std::env::temp_dir);
        let config_dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| home_dir().map(|h| h.join(".config")))
            .unwrap_or_else(|| PathBuf::from("/etc"));

        Self {
            enabled,
            state_path: state_dir.join("omarchy/current/theme.name"),
            config_dir: config_dir.join("omarchy"),
            last: None,
        }
    }

    /// Re-resolve the active Omarchy theme and update the active palette when
    /// it changed. Returns `true` when the palette actually changed.
    pub fn refresh(&mut self) -> bool {
        if !self.enabled {
            return false;
        }
        let slug = read_slug(&self.state_path);
        let colors_path = slug.as_deref().and_then(|slug| self.colors_path(slug));
        let modified = colors_path
            .as_ref()
            .and_then(|p| std::fs::metadata(p).ok())
            .and_then(|m| m.modified().ok());
        let stamp = (slug, modified);
        if self.last.as_ref() == Some(&stamp) {
            return false;
        }
        self.last = Some(stamp);

        let palette = colors_path
            .as_deref()
            .and_then(Palette::from_omarchy)
            .unwrap_or_default();
        set_current(&palette);
        true
    }

    /// `~/.config/omarchy/themes/<slug>/colors.toml` (user overlay) wins over
    /// the read-only stock theme.
    fn colors_path(&self, slug: &str) -> Option<PathBuf> {
        let user = self
            .config_dir
            .join("themes")
            .join(slug)
            .join("colors.toml");
        if user.is_file() {
            return Some(user);
        }
        let stock = PathBuf::from("/usr/share/omarchy/themes")
            .join(slug)
            .join("colors.toml");
        stock.is_file().then_some(stock)
    }
}

impl Default for ThemeWatcher {
    fn default() -> Self {
        Self::new()
    }
}

fn read_slug(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn omarchy_parser_maps_keys() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(
            file,
            "mode = \"dark\"\n\
             accent = \"#7aa2f7\"\n\
             selection = \"#292e42\"\n\
             muted = \"#414868\"\n\
             background = \"#1a1b26\"\n\
             dark_background = \"#13141c\"\n\
             darker_background = \"#0e0e14\"\n\
             lighter_background = \"#24283b\"\n\
             foreground = \"#a9b1d6\"\n\
             dark_foreground = \"#565f89\"\n\
             red = \"#f7768e\"\n\
             green = \"#9ece6a\"\n\
             yellow = \"#e0af68\"\n"
        )
        .unwrap();
        let p = Palette::from_omarchy(file.path()).expect("parses");
        assert_eq!(p.bg, Color::srgb(0x0e0e14));
        assert_eq!(p.card, Color::srgb(0x13141c));
        assert_eq!(p.raised, Color::srgb(0x1a1b26));
        assert_eq!(p.hover, Color::srgb(0x24283b));
        assert_eq!(p.blue, Color::srgb(0x7aa2f7));
        assert_eq!(p.blue_soft, Color::srgb(0x292e42));
        assert_eq!(p.text, Color::srgb(0xa9b1d6));
        assert_eq!(p.green, Color::srgb(0x9ece6a));
        assert_eq!(p.amber, Color::srgb(0xe0af68));
    }

    #[test]
    fn omarchy_missing_fields_fall_back_to_defaults() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        write!(file, "mode = \"dark\"\nforeground = \"#ffffff\"\n").unwrap();
        let p = Palette::from_omarchy(file.path()).expect("parses");
        let d = Palette::default();
        assert_eq!(p.text, Color::srgb(0xffffff));
        assert_eq!(p.bg, d.bg);
        assert_eq!(p.blue, d.blue);
    }

    #[test]
    fn omarchy_missing_file_yields_none() {
        let p = Palette::from_omarchy(Path::new("/nonexistent/colors.toml"));
        assert!(p.is_none());
    }
}
