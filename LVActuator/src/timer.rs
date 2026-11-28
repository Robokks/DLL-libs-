//! Millisecond timer based on the time value passed in by LabVIEW.
//!
//! LabVIEW's millisecond tick is a U32 that rolls over about every 49.7 days.
//! All arithmetic uses wrapping subtraction, so a timer keeps working across
//! the roll-over (SPEC.md section 11).

/// A running timer: start time plus duration, both in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer {
    started_at_ms: u32,
    duration_ms: u32,
}

impl Timer {
    /// Starts a timer of `duration_ms` at time `now_ms`.
    pub fn start(now_ms: u32, duration_ms: u32) -> Timer {
        Timer {
            started_at_ms: now_ms,
            duration_ms,
        }
    }

    /// Configured duration.
    pub fn duration_ms(&self) -> u32 {
        self.duration_ms
    }

    /// Time since the timer started (roll-over safe).
    pub fn elapsed_ms(&self, now_ms: u32) -> u32 {
        now_ms.wrapping_sub(self.started_at_ms)
    }

    /// Time left until the timer expires, counting down to 0.
    pub fn remaining_ms(&self, now_ms: u32) -> u32 {
        self.duration_ms.saturating_sub(self.elapsed_ms(now_ms))
    }

    /// Has the full duration elapsed?
    pub fn is_expired(&self, now_ms: u32) -> bool {
        self.elapsed_ms(now_ms) >= self.duration_ms
    }
}

#[cfg(test)]
mod tests {
    use super::Timer;

    #[test]
    fn counts_down_and_expires() {
        let timer = Timer::start(1_000, 500);
        assert_eq!(timer.remaining_ms(1_000), 500);
        assert_eq!(timer.remaining_ms(1_300), 200);
        assert!(!timer.is_expired(1_499));
        assert!(timer.is_expired(1_500));
        assert_eq!(timer.remaining_ms(9_999), 0);
    }

    #[test]
    fn survives_tick_roll_over() {
        let timer = Timer::start(u32::MAX - 100, 300);
        assert_eq!(timer.elapsed_ms(99), 200);
        assert_eq!(timer.remaining_ms(99), 100);
        assert!(timer.is_expired(199));
    }
}
