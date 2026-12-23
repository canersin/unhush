//! Internete cikan ag kartinin hizi; grafik bununla cizilir. Yalniz Linux'ta okunur.
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub const EVERY: Duration = Duration::from_millis(500);
/// En genis ekranin iki kati nokta
const KEEP: usize = 1000;

#[derive(Default)]
pub struct Traffic {
    pub card: String,
    /// Saniyede bayt, eskiden yeniye
    pub down: VecDeque<u64>,
    pub up: VecDeque<u64>,
    last: Option<(Instant, u64, u64)>,
}

impl Traffic {
    pub fn tick(&mut self) {
        if self.last.is_some_and(|(at, ..)| at.elapsed() < EVERY) {
            return;
        }
        let Some((card, down, up)) = read() else { return };
        let now = Instant::now();
        if card != self.card {
            *self = Self { card, ..Self::default() };
        } else if let Some((at, d, u)) = self.last {
            let speed = |new: u64, old: u64| (new.saturating_sub(old) as f64 / (now - at).as_secs_f64()) as u64;
            self.push(speed(down, d), speed(up, u));
        }
        self.last = Some((now, down, up));
    }

    pub fn push(&mut self, down: u64, up: u64) {
        for (list, value) in [(&mut self.down, down), (&mut self.up, up)] {
            list.push_back(value);
            if list.len() > KEEP {
                list.pop_front();
            }
        }
    }
}

/// Varsayilan yolun karti ve o kartin toplam bayt sayaclari
fn read() -> Option<(String, u64, u64)> {
    let routes = std::fs::read_to_string("/proc/net/route").ok()?;
    let card = routes.lines().skip(1).find_map(|l| {
        let mut f = l.split_whitespace();
        let card = f.next()?;
        (f.next()? == "00000000").then(|| card.to_owned())
    })?;
    let (down, up) = counters(&std::fs::read_to_string("/proc/net/dev").ok()?, &card)?;
    Some((card, down, up))
}

fn counters(text: &str, card: &str) -> Option<(u64, u64)> {
    let line = text.lines().find_map(|l| l.trim_start().strip_prefix(card)?.strip_prefix(':'))?;
    let mut f = line.split_whitespace();
    Some((f.next()?.parse().ok()?, f.nth(7)?.parse().ok()?))
}

pub fn human(bytes: u64) -> String {
    match bytes {
        0..1_000 => format!("{bytes} B/s"),
        1_000..1_000_000 => format!("{:.0} KB/s", bytes as f64 / 1e3),
        _ => format!("{:.1} MB/s", bytes as f64 / 1e6),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_card_and_formats_the_speed() {
        let text = "Inter-|\n face |bytes\n    lo: 5 0 0 0 0 0 0 0 5 0\n  eth0: 1200 3 0 0 0 0 0 0 340 2 0 0 0 0 0 0\n eth01:9 0 0 0 0 0 0 0 9 0\n";
        assert_eq!(counters(text, "eth0"), Some((1200, 340)));
        assert_eq!(counters(text, "eth01"), Some((9, 9)));
        assert_eq!(counters(text, "wlan0"), None);
        assert_eq!([999, 45_300, 2_340_000].map(human), ["999 B/s", "45 KB/s", "2.3 MB/s"]);
    }
}
