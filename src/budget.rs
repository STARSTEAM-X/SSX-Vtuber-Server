//! Stops the server before it costs more than its owner wants, as Fly.io itself has no such limit.
use std::{
    io,
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const SAVE: Duration = Duration::from_secs(10);
/// So many bytes at most are forgotten if the server dies.
const UNSAVED: u64 = 16 << 20;
/// What TCP, TLS and the WebSocket add to each message, rather too much than too little.
const AROUND: u64 = 120;

/// What was sent this month, out of what may be sent.
pub struct Budget {
    most: u64,
    /// Keeps the number while the server is off. It holds nothing else.
    file: Option<PathBuf>,
    /// Counted from the year 0.
    month: u64,
    sent: u64,
    saved: u64,
    at: Instant,
    /// Without a file that can be written nobody knows what was sent, so nothing more is.
    is_blind: bool,
}

/// The months since the year 0 began, in UTC as the bill is.
fn month(seconds: u64) -> u64 {
    let (mut days, mut year) = (seconds / 86400, 1970);
    let is_leap = |y: u64| y.is_multiple_of(4) && !y.is_multiple_of(100) || y.is_multiple_of(400);
    while days >= 365 + u64::from(is_leap(year)) {
        days -= 365 + u64::from(is_leap(year));
        year += 1;
    }
    let mut month = 0;
    for length in [31, 28 + u64::from(is_leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    year * 12 + month
}

fn now() -> u64 {
    month(SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

impl Budget {
    pub fn endless() -> Self {
        Self { most: u64::MAX, file: None, month: now(), sent: 0, saved: 0, at: Instant::now(), is_blind: false }
    }

    /// Goes on with the number in the file. One that makes no sense is an error, as it may have been a large one.
    pub fn new(most: u64, file: PathBuf) -> io::Result<Self> {
        let (month, sent) = match std::fs::read_to_string(&file) {
            Ok(text) => text.trim().split_once(' ').and_then(|(m, s)| Some((m.parse().ok()?, s.parse().ok()?))).ok_or(io::ErrorKind::InvalidData)?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => (now(), 0),
            Err(e) => return Err(e),
        };
        let mut new = Self { most, file: Some(file), month, sent, saved: sent, at: Instant::now(), is_blind: false };
        new.save()?;
        Ok(new)
    }

    fn save(&mut self) -> io::Result<()> {
        if let Some(file) = &self.file {
            // Never half a number, whatever happens in between.
            let new = file.with_extension("new");
            std::fs::write(&new, format!("{} {}\n", self.month, self.sent))?;
            std::fs::rename(new, file)?;
        }
        (self.saved, self.at) = (self.sent, Instant::now());
        Ok(())
    }

    /// What was sent this month and what may be, unless there is no limit.
    pub fn state(&self) -> Option<(u64, u64)> {
        self.file.as_ref().map(|_| (self.sent, self.most))
    }

    pub fn add(&mut self, bytes: usize) {
        self.sent = self.sent.saturating_add(bytes as u64 + AROUND);
        if self.sent - self.saved > UNSAVED {
            self.is_blind = self.save().is_err();
        }
    }

    /// Whether anything may still be sent. Asked again and again, also while nobody says anything.
    pub fn is_left(&mut self) -> bool {
        self.renew(now());
        if self.sent != self.saved && self.at.elapsed() > SAVE {
            self.is_blind = self.save().is_err();
        }
        !self.is_blind && self.sent < self.most
    }

    fn renew(&mut self, now: u64) {
        // Never back, or a wrong clock would give a second budget.
        if now > self.month {
            (self.month, self.sent, self.saved) = (now, 0, 0);
            self.is_blind = self.save().is_err();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_are_counted() {
        for (seconds, year, of_year) in [(0, 1970, 0), (2_678_399, 1970, 0), (2_678_400, 1970, 1), (1_709_251_199, 2024, 1), (1_709_251_200, 2024, 2), (1_798_761_599, 2026, 11), (1_798_761_600, 2027, 0)] {
            assert_eq!(month(seconds), year * 12 + of_year, "{seconds}");
        }
    }

    #[test]
    fn the_limit_holds_after_a_restart() {
        let file = std::env::temp_dir().join(format!("ssx-budget-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        let mut b = Budget::new(100 << 20, file.clone()).unwrap();
        (0..60).for_each(|_| b.add(1 << 20));
        assert!(b.is_left());
        drop(b);
        let mut b = Budget::new(100 << 20, file.clone()).unwrap();
        assert!(b.sent >= 44 << 20, "{}", b.sent);
        (0..60).for_each(|_| b.add(1 << 20));
        assert!(!b.is_left());
        b.renew(b.month - 1);
        assert!(!b.is_left(), "a clock that goes back changes nothing");
        b.renew(b.month + 1);
        assert_eq!(b.sent, 0);
        std::fs::write(&file, "junk").unwrap();
        assert!(Budget::new(1, file.clone()).is_err());
        std::fs::remove_file(&file).unwrap();
        assert!(Budget::new(1, "no/such/folder/usage".into()).is_err());
    }
}
