//! Whether Inbox Zero shows the sun or the moon: the sun from six in the morning to six in
//! the evening, the moon through the night. Fixed hours, so no place is needed to work it
//! out. Under the pointer, it brings up the time.

use std::time::{Duration, Instant};

use chrono::{NaiveTime, Timelike};

/// When the sun comes up and goes down, in hours of the local day.
const SUNRISE: f32 = 6.;
const SUNSET: f32 = 18.;
/// How long the clock takes to fade in or out under the pointer, in seconds.
const CLOCK_FADE: f32 = 0.2;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Body {
    Sun,
    Moon,
}

/// Which one is up at `time`.
pub fn up(time: NaiveTime) -> Body {
    if (SUNRISE..SUNSET).contains(&(time.num_seconds_from_midnight() as f32 / 3600.)) {
        Body::Sun
    } else {
        Body::Moon
    }
}

/// How long until the sun or the moon next takes over from the other, at `time`.
pub fn to_next_turn(time: NaiveTime) -> Duration {
    let seconds = time.num_seconds_from_midnight() as f32 + time.nanosecond() as f32 / 1e9;
    let day = 24. * 3600.;
    let left = [SUNRISE, SUNSET, SUNRISE + 24.]
        .into_iter()
        .map(|hour| hour * 3600. - seconds)
        .find(|left| *left > 0.)
        .unwrap_or(day);
    // A hair past the hour, so the clock has turned when it wakes.
    Duration::from_secs_f32(left + 0.05)
}

/// The clock in the date's place, fading in while the pointer is on the sun or the moon and
/// out when it leaves.
#[derive(Clone, Copy, Debug)]
pub struct ClockHover {
    pub over: bool,
    since: Instant,
}

impl ClockHover {
    pub fn now(over: bool) -> Self {
        Self {
            over,
            since: Instant::now(),
        }
    }

    fn progress(self) -> f32 {
        (self.since.elapsed().as_secs_f32() / CLOCK_FADE).clamp(0., 1.)
    }

    /// How much of the clock shows.
    pub fn shown(self) -> f32 {
        let p = self.progress();
        let eased = p * p * (3. - 2. * p);
        if self.over { eased } else { 1. - eased }
    }

    pub fn fading(self) -> bool {
        self.progress() < 1.
    }

    /// Whether there is nothing left of it to draw.
    pub fn gone(self) -> bool {
        !self.over && !self.fading()
    }
}

/// How long until the next whole second, when the clock ticks.
pub fn to_next_second() -> Duration {
    let nanos = chrono::Local::now().timestamp_subsec_nanos() as u64;
    Duration::from_nanos(1_000_000_000u64.saturating_sub(nanos).max(1_000_000))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_by_day_and_the_moon_by_night() {
        let at = |h, m| up(NaiveTime::from_hms_opt(h, m, 0).unwrap());
        assert_eq!(at(6, 0), Body::Sun);
        assert_eq!(at(17, 59), Body::Sun);
        assert_eq!(at(18, 0), Body::Moon);
        assert_eq!(at(0, 0), Body::Moon);
        assert_eq!(at(5, 59), Body::Moon);
    }

    #[test]
    fn the_next_turn_is_at_six() {
        let wait = |h, m| to_next_turn(NaiveTime::from_hms_opt(h, m, 0).unwrap()).as_secs();
        assert_eq!(wait(17, 0), 3600);
        assert_eq!(wait(5, 59), 60);
        assert_eq!(wait(18, 0), 12 * 3600);
        assert_eq!(wait(23, 0), 7 * 3600);
    }
}
