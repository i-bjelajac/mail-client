//! Inbox Zero coming up as Nimbra opens: its words fade in, those under the line a moment
//! after the rest.

/// The most one frame moves it on, so that a slow first frame does not swallow the start.
const LONGEST_STEP: f32 = 0.05;
/// When the last part is in place, in seconds.
const END: f32 = 0.5;

/// How far along it is. Each part is a share from 0 to 1, and all are 1 once it has settled.
#[derive(Clone, Copy)]
pub struct Arrival {
    seconds: f32,
}

impl Arrival {
    pub const START: Self = Self { seconds: 0. };
    pub const SETTLED: Self = Self { seconds: END };

    /// A frame later, or `None` once it has settled.
    pub fn after(self, frame: f32) -> Option<Self> {
        let seconds = self.seconds + frame.min(LONGEST_STEP);
        (seconds < END).then_some(Self { seconds })
    }

    fn part(self, start: f32, length: f32) -> f32 {
        // Not worked out at the end, so that float rounding cannot leave it short of 1.
        if self.seconds >= END {
            return 1.;
        }
        let left = 1. - ((self.seconds - start) / length).clamp(0., 1.);
        1. - left * left * left
    }

    /// What is over the line, and Compose.
    pub fn words(self) -> f32 {
        self.part(0., 0.4)
    }

    /// What is under the line.
    pub fn below(self) -> f32 {
        self.part(0.1, 0.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_empty_only_moves_forward_and_ends_exactly_in_place() {
        let parts = |at: Arrival| [at.words(), at.below()];
        let mut at = Arrival::START;
        let mut last = parts(at);
        assert_eq!(last, [0., 0.]);
        while let Some(next) = at.after(1. / 120.) {
            let now = parts(next);
            assert!(now.iter().zip(&last).all(|(now, last)| now >= last));
            (at, last) = (next, now);
        }
        // No jump from the last animated frame to the still screen.
        assert!(last.iter().all(|part| *part > 0.999));
        assert_eq!(parts(Arrival::SETTLED), [1., 1.]);
    }

    #[test]
    fn a_slow_frame_does_not_swallow_it() {
        let next = Arrival::START.after(3.).expect("still arriving");
        assert!(next.below() == 0.);
    }
}
