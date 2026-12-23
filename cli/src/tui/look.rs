//! Renkler (pencereli uygulamanin temalari), logo, grafik ve cubuk.
use ratatui::{
    style::{Color, Style},
    text::{Line, Span},
};
use unhush_palette::{Color32, MonetTheme};

/// 104 numarali logonun kucuk hali: acikken gozler acik ve bant kopuk, kapaliyken gozler kisik.
pub const FACE_ON: [&str; 7] = ["▗▟█████████▙▖", "█████▀▀▀▀▀▀▘ ", "          ▗▄ ", " ▜██▄▖  ██▛▘ ", "   ▝    ▗▄▄▟█", "  ▗▄▄▟  ▜████", "▝▜███▙ ▜███▛▘"];
pub const FACE_OFF: [&str; 7] = ["▗▟█████████▙▖", "█████▀▀▀▀▀▀▘ ", "           ▗ ", " ▜▄▄▄▖ ▗▟▀▀▘ ", "       ▗▄▄▟██", " ▄▄▟████████▛", "▝▜█████████▛▘"];

#[derive(Clone, Copy)]
pub struct Look {
    pub back: Color,
    pub text: Color,
    pub muted: Color,
    pub line: Color,
    pub accent: Color,
    pub pick: Style,
    pub ok: Color,
    pub warn: Color,
    pub bad: Color,
}

/// Terminal 24 bit renk gosterebiliyor mu; gosteremiyorsa kendi 16 rengi kullanilir.
pub fn rgb() -> bool {
    cfg!(windows) || std::env::var("COLORTERM").is_ok_and(|v| v == "truecolor" || v == "24bit")
}

impl Look {
    pub fn new(t: &MonetTheme, rgb: bool) -> Self {
        if !rgb {
            return Self {
                back: Color::Reset,
                text: Color::Reset,
                muted: Color::DarkGray,
                line: Color::DarkGray,
                accent: Color::Cyan,
                pick: Style::new().fg(Color::Black).bg(Color::Cyan),
                ok: Color::Green,
                warn: Color::Yellow,
                bad: Color::Red,
            };
        }
        let c = |c: Color32| Color::Rgb(c.r(), c.g(), c.b());
        Self {
            back: c(t.background),
            text: c(t.on_surface),
            muted: mix(c(t.on_surface_variant), c(t.background), 0.3),
            line: mix(c(t.outline_variant), c(t.on_surface_variant), 0.25),
            accent: c(t.primary),
            pick: Style::new().fg(c(t.on_primary_container)).bg(c(t.primary_container)),
            ok: c(t.success),
            warn: c(t.warning),
            bad: c(t.error),
        }
    }
}

/// `t` = 0: a, 1: b. 16 renkli terminalde karisim olmaz.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    match (a, b) {
        (Color::Rgb(r, g, b), Color::Rgb(x, y, z)) => {
            let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t) as u8;
            Color::Rgb(m(r, x), m(g, y), m(b, z))
        }
        _ if t < 0.5 => a,
        _ => b,
    }
}

/// Doluluk cubugu
pub fn meter(width: u16, part: f32, from: Color, to: Color, empty: Color) -> Line<'static> {
    let full = (part.clamp(0.0, 1.0) * width as f32).round() as u16;
    Line::from_iter((0..width).map(|i| Span::styled("■", if i < full { mix(from, to, i as f32 / width as f32) } else { empty })))
}

/// Nokta grafigi: her harf iki olcum genisliginde, dort nokta yuksekligindedir. En yeni olcum sagdadir.
/// `hang`: tavandan asagi sarkar.
pub fn graph(values: impl DoubleEndedIterator<Item = u64>, top: u64, (width, height): (u16, u16), hang: bool, low: Color, high: Color) -> Vec<Line<'static>> {
    let dots = height as u64 * 4;
    let mut bars: Vec<u64> = values.rev().take(width as usize * 2).map(|v| if v == 0 { 0 } else { (v * dots).div_ceil(top.max(1)).min(dots) }).collect();
    bars.resize(width as usize * 2, 0);
    bars.reverse();
    // Alttan uste dolan harfin nokta bitleri: sol ve sag sutun
    let (left, right) = if hang { ([0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]) } else { ([0x40, 0x04, 0x02, 0x01], [0x80, 0x20, 0x10, 0x08]) };
    (0..height)
        .map(|y| {
            let level = if hang { y } else { height - 1 - y } as u64;
            let bits = |bar: u64, column: [u32; 4]| column.iter().take(bar.saturating_sub(level * 4).min(4) as usize).sum::<u32>();
            let text: String = bars.chunks(2).map(|b| char::from_u32(0x2800 + bits(b[0], left) + bits(b[1], right)).unwrap_or(' ')).collect();
            Line::styled(text, mix(low, high, level as f32 / height.max(2) as f32))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_grows_from_its_base() {
        let draw = |hang| graph([0, 4, 8].into_iter(), 8, (2, 2), hang, Color::Red, Color::Red).iter().map(|l| l.to_string()).collect::<Vec<_>>();
        assert_eq!(draw(false), ["⠀⢸", "⠀⣿"]);
        assert_eq!(draw(true), ["⠀⣿", "⠀⢸"]);
    }
}
