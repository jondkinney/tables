//! Tables on Omarchy: its theme, its font and its corners.
//!
//! Omarchy writes the theme in use to `colors.toml` and then reloads Hyprland, which says so on
//! its event socket. Listening there covers themes and window corners alike, with nothing to poll.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;

use rune::{AppHandle, Color};
use toml_edit::DocumentMut;

use crate::app::App;
use crate::engine::Tint;
use crate::theme::{Theme, theme};

const COLORS: &str = ".local/state/omarchy/current/theme/colors.toml";
/// The least contrast text may have with what is behind it.
const READABLE: f32 = 4.5;

/// The window's colours and corners as the desktop has them now, or `None` off Omarchy.
pub fn look() -> Option<Theme> {
    let colors = std::fs::read_to_string(std::env::home_dir()?.join(COLORS)).ok()?;
    let mut look = from_colors(&colors)?;
    if let Some(corner) = hyprland().and_then(|dir| rounding(&dir).ok()) {
        look.corner = corner;
    }
    Some(look)
}

/// The font picked with `omarchy font set`, which fontconfig knows as monospace.
pub fn font() -> Option<String> {
    let out = Command::new("fc-match")
        .args(["-f", "%{family[0]}", "monospace"])
        .output()
        .ok()?;
    let name = String::from_utf8(out.stdout).ok()?;
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// Recolours the window whenever the desktop changes.
pub fn follow(app: AppHandle<App>) {
    let Some(dir) = hyprland() else { return };
    std::thread::spawn(move || {
        // It ends when Hyprland does, and the window with it.
        reloads(&dir, || {
            let Some(look) = look() else { return };
            app.update_if(move |app, _| app.desktop.replace(look) != Some(look));
        })
        .ok();
    });
}

/// Where the running Hyprland keeps its sockets.
fn hyprland() -> Option<PathBuf> {
    let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
    let instance = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    Some(runtime.join("hypr").join(instance))
}

fn rounding(dir: &Path) -> io::Result<f32> {
    let mut stream = UnixStream::connect(dir.join(".socket.sock"))?;
    stream.write_all(b"j/getoption decoration:rounding")?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    let reply: serde_json::Value = serde_json::from_str(&reply)?;
    let corner = reply["int"].as_f64().ok_or(io::ErrorKind::InvalidData)?;
    Ok(corner as f32)
}

/// Calls `changed` each time Hyprland has read its settings again, until it goes away.
fn reloads(dir: &Path, mut changed: impl FnMut()) -> io::Result<()> {
    let events = UnixStream::connect(dir.join(".socket2.sock"))?;
    for event in BufReader::new(events).split(b'\n') {
        if event?.starts_with(b"configreloaded>>") {
            changed();
        }
    }
    Ok(())
}

/// Lays the theme's colours over the ones Tables comes with.
fn from_colors(text: &str) -> Option<Theme> {
    let doc: DocumentMut = text.parse().ok()?;
    let get = |name: &str| rune::hex(doc.get(name)?.as_str()?);
    let (bg, fg) = (get("background")?, get("foreground")?);
    let dark = bg.luminance() < fg.luminance();
    let own = theme(dark);
    let accent = readable(get("accent")?, &[bg], fg, 3.0);
    let side = get("dark_background").unwrap_or_else(|| blend(bg, fg, 0.04));

    let tints = Tint::ALL.map(|tint| {
        let named = match tint {
            Tint::Gray => Some(blend(bg, fg, 0.55)),
            Tint::Red => get("red"),
            Tint::Orange => get("orange"),
            Tint::Yellow => get("yellow"),
            Tint::Green => get("green"),
            Tint::Teal => get("cyan"),
            Tint::Blue => get("blue"),
            Tint::Purple => get("magenta"),
            Tint::Pink => get("bright_magenta"),
            // Fixed colours, which no theme changes.
            Tint::Black | Tint::White | Tint::Shade { .. } => None,
        };
        // Some themes paint every name one hue. A cell marked red has to be red, so where the
        // theme's colour is another one Tables keeps its own.
        let color = named
            .filter(|c| tint == Tint::Gray || same_hue(*c, own.ink(tint)))
            .unwrap_or_else(|| own.ink(tint));
        let fill = blend(bg, color, if tint == Tint::Gray { 0.14 } else { 0.24 });
        (fill, readable(color, &[bg, fill], fg, READABLE))
    });

    Some(Theme {
        bg,
        sidebar: side,
        header: blend(bg, side, 0.5),
        text: fg,
        muted: readable(blend(bg, fg, 0.65), &[bg, side], fg, READABLE),
        secondary: fg.alpha(0.75),
        faint: blend(bg, fg, 0.45),
        line: blend(bg, fg, 0.11),
        edge: blend(bg, fg, 0.18),
        accent,
        on_accent: if contrast(accent, bg) > contrast(accent, fg) {
            bg
        } else {
            fg
        },
        hover: fg.alpha(0.07),
        press: fg.alpha(0.13),
        field: fg.alpha(0.07),
        panel: if dark {
            get("lighter_background").unwrap_or_else(|| blend(bg, fg, 0.07))
        } else {
            bg
        },
        danger: tints[1].1,
        corner: 0.0,
        tints: Some(tints),
        ..own
    })
}

/// `t` of the way from `a` to `b` in steps that look even.
fn blend(a: Color, b: Color, t: f32) -> Color {
    let (a, b) = (a.to_oklab(), b.to_oklab());
    Color::from_oklab(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t))
}

fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (a.luminance(), b.luminance());
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `color`, brought towards the text's lightness until it has `least` contrast on all of `on`.
fn readable(color: Color, on: &[Color], text: Color, least: f32) -> Color {
    let [from, a, b, _] = color.to_oklab();
    let to = if text.luminance() > on[0].luminance() {
        1.0
    } else {
        0.0
    };
    (0..=16)
        .map(|step| Color::from_oklab_mapped([from + (to - from) * step as f32 / 16.0, a, b, 1.0]))
        .find(|c| on.iter().all(|on| contrast(*c, *on) >= least))
        .unwrap_or(text)
}

/// Whether both have a colour to speak of, and nearly the same one.
fn same_hue(a: Color, b: Color) -> bool {
    let ([_, a1, b1, _], [_, a2, b2, _]) = (a.to_oklab(), b.to_oklab());
    let (c1, c2) = (a1.hypot(b1), a2.hypot(b2));
    // The cosine of the angle between them: within about 35 degrees.
    c1 > 0.04 && c2 > 0.04 && (a1 * a2 + b1 * b2) / (c1 * c2) > 0.82
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixListener;

    use super::*;

    const NIGHT: &str = r##"
mode = "dark"
accent = "#7aa2f7"
background = "#1a1b26"
dark_background = "#13141c"
lighter_background = "#24283b"
foreground = "#a9b1d6"
red = "#f7768e"
orange = "#eb927b"
yellow = "#e0af68"
green = "#9ece6a"
cyan = "#449dab"
blue = "#7aa2f7"
magenta = "#ad8ee6"
bright_magenta = "#bb9af7"
"##;
    /// Black on white with nothing but greys.
    const PAPER: &str = r##"
accent = "#6e6e6e"
background = "#ffffff"
foreground = "#000000"
red = "#2a2a2a"
green = "#3a3a3a"
"##;
    /// Dark, with a green for every name.
    const MATRIX: &str = r##"
accent = "#82fb9c"
background = "#0b0c16"
foreground = "#ddf7ff"
red = "#50f872"
yellow = "#50f7d4"
green = "#4fe88f"
"##;

    #[test]
    fn a_theme_gives_the_window_its_colours() {
        let t = from_colors(NIGHT).unwrap();
        assert!(t.dark);
        assert_eq!(t.bg.hex(), "#1a1b26ff");
        assert_eq!(t.text.hex(), "#a9b1d6ff");
        assert_eq!(t.accent.hex(), "#7aa2f7ff");
        assert_eq!(t.ink(Tint::Green).hex(), "#9ece6aff");
        assert!(!from_colors(PAPER).unwrap().dark);
    }

    #[test]
    fn text_can_be_read_whatever_the_theme() {
        for (name, colors) in [("night", NIGHT), ("paper", PAPER), ("matrix", MATRIX)] {
            let t = from_colors(colors).unwrap();
            for tint in Tint::ALL {
                for on in [t.bg, t.fill(tint)] {
                    let got = contrast(t.ink(tint), on);
                    assert!(got > READABLE - 0.1, "{name}: {} is {got}", tint.name());
                }
            }
            assert!(contrast(t.muted, t.bg) > READABLE - 0.1, "{name}: muted");
            assert!(contrast(t.on_accent, t.accent) >= 2.9, "{name}: buttons");
        }
    }

    #[test]
    fn red_stays_red_in_a_theme_without_it() {
        for colors in [PAPER, MATRIX] {
            let t = from_colors(colors).unwrap();
            assert!(same_hue(t.ink(Tint::Red), theme(t.dark).ink(Tint::Red)));
            assert!(!same_hue(t.ink(Tint::Red), t.ink(Tint::Green)));
        }
    }

    #[test]
    fn a_fixed_colour_is_the_same_in_every_theme() {
        let sky = Tint::try_from("Sky 400".to_string()).unwrap();
        for colors in [NIGHT, PAPER, MATRIX] {
            let t = from_colors(colors).unwrap();
            assert_eq!(t.fill(sky).hex(), "#00bcffff");
            assert_eq!(t.ink(Tint::White).hex(), "#ffffffff");
        }
    }

    #[test]
    fn a_broken_theme_is_left_alone() {
        assert!(from_colors("not a theme").is_none());
        assert!(from_colors("background = \"#000000\"").is_none());
        assert!(from_colors("background = \"{{ bg }}\"\nforeground = 3").is_none());
    }

    #[test]
    fn hyprland_tells_its_corners_and_when_it_reloads() {
        let dir = std::env::temp_dir().join(format!("tables-hypr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ask = UnixListener::bind(dir.join(".socket.sock")).unwrap();
        let events = UnixListener::bind(dir.join(".socket2.sock")).unwrap();
        let desktop = std::thread::spawn(move || {
            let (mut s, _) = ask.accept().unwrap();
            let mut asked = [0; 31];
            s.read_exact(&mut asked).unwrap();
            assert_eq!(&asked, b"j/getoption decoration:rounding");
            s.write_all(br#"{"option": "decoration:rounding", "int": 8}"#)
                .unwrap();
            drop(s);
            let (mut s, _) = events.accept().unwrap();
            s.write_all(b"workspace>>2\nconfigreloaded>>\nactivewindow>>a,b\nconfigreloaded>>\n")
                .unwrap();
        });
        assert_eq!(rounding(&dir).unwrap(), 8.0);
        let mut times = 0;
        reloads(&dir, || times += 1).unwrap();
        assert_eq!(times, 2);
        desktop.join().unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
