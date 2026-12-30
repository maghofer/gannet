//! Sizes, counts and times as gannet writes them everywhere.

pub use gannet_core::text::thousands;

use crate::v1::QueuePlace;

/// Decimal units, one decimal: `999 B`, `12.5 MB`.
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut u = 0;
    while v >= 1000.0 && u < UNITS.len() - 1 {
        v /= 1000.0;
        u += 1;
    }
    if u == 0 {
        format!("{n} B")
    } else {
        format!("{v:.1} {}", UNITS[u])
    }
}

/// `12.3 s`, `4 min 05 s`, `1 h 02 min`.
pub fn duration(ms: u64) -> String {
    let s = ms / 1000;
    if s < 60 {
        format!("{:.1} s", ms as f64 / 1000.0)
    } else if s < 3600 {
        format!("{} min {:02} s", s / 60, s % 60)
    } else {
        format!("{} h {:02} min", s / 3600, s / 60 % 60)
    }
}

/// `Next in line for E:\`, `3rd in line for E:\`: what a queued job waits
/// for.
pub fn in_line(place: &QueuePlace) -> String {
    let nth = match place.ahead {
        0 => "Next".to_owned(),
        n => ordinal(n.saturating_add(1)),
    };
    let disk = match place.disk.as_str() {
        "" => "the same disk",
        name => name,
    };
    format!("{nth} in line for {disk}")
}

/// `1st`, `22nd`, `113th`.
pub fn ordinal(n: u32) -> String {
    let end = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_queued_job_has_a_place_in_line() {
        let place = |ahead, disk: &str| {
            let disk = disk.to_owned();
            in_line(&QueuePlace { disk, ahead })
        };
        assert_eq!(place(0, r"E:\"), r"Next in line for E:\");
        assert_eq!(place(1, "/mnt/scans"), "2nd in line for /mnt/scans");
        assert_eq!(place(2, ""), "3rd in line for the same disk");
        let ends = [1, 4, 11, 12, 13, 21, 22, 103, 111].map(ordinal);
        assert_eq!(
            ends,
            [
                "1st", "4th", "11th", "12th", "13th", "21st", "22nd", "103rd", "111th"
            ]
        );
    }
}
