//! Bound queued work without using an isolated GPU completion as the only
//! signal for whether pipelining is safe. In Firefox, a lone submission can
//! wait for a device poll even when rendering itself takes only a few ms.
#[derive(Default)]
pub(super) struct Pacing {
    inexpensive: u8,
    late: bool,
}

impl Pacing {
    pub(super) fn limit(&self) -> usize {
        if self.inexpensive >= 3 { 2 } else { 1 }
    }

    pub(super) fn presented(&mut self, interval: f64, render: f64) {
        // Include surface acquisition in render time. Fall back immediately
        // for an expensive draw or a long stall, but let an isolated missed
        // refresh pass without repeatedly draining a healthy queue.
        if render >= 0.050 || interval >= 0.250 {
            *self = Self::default();
        } else if self.limit() == 1 {
            self.inexpensive += 1;
        } else if self.late && interval >= 0.050 {
            *self = Self::default();
        } else {
            self.late = interval >= 0.050;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolated_completions_cannot_lock_the_renderer_at_the_poll_rate() {
        let mut pacing = Pacing::default();
        for _ in 0..3 {
            assert_eq!(pacing.limit(), 1);
            pacing.presented(0.100, 0.006);
        }
        assert_eq!(pacing.limit(), 2);
        for _ in 0..10 {
            pacing.presented(0.080, 0.008);
            pacing.presented(0.017, 0.008);
            assert_eq!(pacing.limit(), 2);
        }
        pacing.presented(0.080, 0.008);
        pacing.presented(0.080, 0.008);
        assert_eq!(pacing.limit(), 1);
    }

    #[test]
    fn sustained_slow_draws_and_long_stalls_keep_only_one_frame_in_flight() {
        let mut pacing = Pacing::default();
        for (interval, render) in [(0.065, 0.060), (0.300, 0.005)] {
            for _ in 0..3 {
                pacing.presented(0.016, 0.007);
            }
            assert_eq!(pacing.limit(), 2);
            for _ in 0..20 {
                pacing.presented(interval, render);
                assert_eq!(pacing.limit(), 1);
            }
        }
    }
}
