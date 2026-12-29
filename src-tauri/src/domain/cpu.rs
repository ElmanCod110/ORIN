use std::time::{Duration, Instant};

const MAX_CPU_SAMPLE_INTERVAL: Duration = Duration::from_secs(5);

/// Cumulative Windows processor times, in 100-nanosecond units.
/// Kernel time includes idle time; user time does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuTimes {
    pub idle: u64,
    pub kernel: u64,
    pub user: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuReading {
    pub utilization_percent: f64,
    pub interval_ms: u64,
}

#[derive(Debug, Clone, Copy)]
struct TimedSample {
    times: CpuTimes,
    observed_at: Instant,
}

#[derive(Debug, Default)]
pub struct CpuUsageTracker {
    previous: Option<TimedSample>,
    latest: Option<(CpuReading, Instant)>,
}

impl CpuUsageTracker {
    /// Returns a utilization average over the exact interval between two monotonic samples.
    /// The first sample only establishes a baseline. Invalid counter deltas clear the latest
    /// reading so callers cannot accidentally present an old value as current.
    pub fn observe(&mut self, current: CpuTimes, now: Instant) -> Option<CpuReading> {
        let previous = self.previous.replace(TimedSample {
            times: current,
            observed_at: now,
        });
        let Some(previous) = previous else {
            self.latest = None;
            return None;
        };

        let Some(elapsed) = now.checked_duration_since(previous.observed_at) else {
            self.latest = None;
            return None;
        };
        if elapsed.is_zero() || elapsed > MAX_CPU_SAMPLE_INTERVAL {
            self.latest = None;
            return None;
        }

        let Some(idle_delta) = current.idle.checked_sub(previous.times.idle) else {
            self.latest = None;
            return None;
        };
        let Some(kernel_delta) = current.kernel.checked_sub(previous.times.kernel) else {
            self.latest = None;
            return None;
        };
        let Some(user_delta) = current.user.checked_sub(previous.times.user) else {
            self.latest = None;
            return None;
        };
        let Some(total_delta) = kernel_delta.checked_add(user_delta) else {
            self.latest = None;
            return None;
        };

        // GetSystemTimes reports kernel time inclusive of idle time.
        // An impossible idle delta indicates a reset or inconsistent sample.
        if total_delta == 0 || idle_delta > total_delta {
            self.latest = None;
            return None;
        }

        let busy_delta = total_delta - idle_delta;
        let utilization_percent = (busy_delta as f64 / total_delta as f64) * 100.0;
        if !utilization_percent.is_finite() || !(0.0..=100.0).contains(&utilization_percent) {
            self.latest = None;
            return None;
        }

        let reading = CpuReading {
            utilization_percent,
            interval_ms: elapsed.as_millis().min(u128::from(u64::MAX)) as u64,
        };
        self.latest = Some((reading, now));
        Some(reading)
    }

    /// Reads the last valid dashboard sample without advancing the CPU counter baseline.
    pub fn latest_reading(&self, now: Instant, max_age: std::time::Duration) -> Option<CpuReading> {
        let (reading, observed_at) = self.latest?;
        let age = now.checked_duration_since(observed_at)?;
        (age <= max_age).then_some(reading)
    }

    pub fn reset(&mut self) {
        self.previous = None;
        self.latest = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn sample(idle: u64, kernel: u64, user: u64) -> CpuTimes {
        CpuTimes { idle, kernel, user }
    }

    #[test]
    fn first_sample_only_establishes_a_baseline() {
        let mut tracker = CpuUsageTracker::default();
        assert!(tracker
            .observe(sample(100, 200, 100), Instant::now())
            .is_none());
    }

    #[test]
    fn computes_busy_time_without_dividing_by_logical_processor_count() {
        let mut tracker = CpuUsageTracker::default();
        let start = Instant::now();
        assert!(tracker
            .observe(sample(1_000, 2_000, 1_000), start)
            .is_none());
        let reading = tracker
            .observe(sample(1_750, 3_000, 1_500), start + Duration::from_secs(1))
            .expect("second sample");
        assert!((reading.utilization_percent - 50.0).abs() < 0.001);
        assert_eq!(reading.interval_ms, 1_000);
    }

    #[test]
    fn idle_and_fully_busy_intervals_are_bounded() {
        let start = Instant::now();
        let mut idle = CpuUsageTracker::default();
        idle.observe(sample(10, 20, 10), start);
        assert_eq!(
            idle.observe(sample(40, 40, 20), start + Duration::from_secs(1))
                .unwrap()
                .utilization_percent,
            0.0
        );

        let mut busy = CpuUsageTracker::default();
        busy.observe(sample(10, 20, 10), start);
        assert_eq!(
            busy.observe(sample(10, 30, 20), start + Duration::from_secs(1))
                .unwrap()
                .utilization_percent,
            100.0
        );
    }

    #[test]
    fn zero_elapsed_time_is_unavailable_and_resets_the_baseline() {
        let mut tracker = CpuUsageTracker::default();
        let now = Instant::now();
        tracker.observe(sample(10, 20, 10), now);
        assert!(tracker.observe(sample(11, 22, 11), now).is_none());
        let reading = tracker
            .observe(sample(13, 24, 11), now + Duration::from_secs(1))
            .expect("new baseline produces a valid interval");
        assert_eq!(reading.utilization_percent, 0.0);
    }

    #[test]
    fn latest_reading_is_a_non_consuming_freshness_checked_peek() {
        let start = Instant::now();
        let mut tracker = CpuUsageTracker::default();
        tracker.observe(sample(100, 200, 100), start);
        let reading = tracker
            .observe(sample(150, 300, 150), start + Duration::from_secs(1))
            .expect("valid reading");

        assert_eq!(
            tracker.latest_reading(start + Duration::from_secs(2), Duration::from_secs(2)),
            Some(reading)
        );
        assert_eq!(
            tracker.latest_reading(start + Duration::from_secs(4), Duration::from_secs(2)),
            None
        );
    }

    #[test]
    fn long_gap_is_not_misreported_as_a_current_cpu_sample() {
        let start = Instant::now();
        let mut tracker = CpuUsageTracker::default();
        tracker.observe(sample(100, 200, 100), start);
        assert!(tracker
            .observe(sample(1_000, 2_000, 1_000), start + Duration::from_secs(30))
            .is_none());
        let next = tracker
            .observe(sample(1_100, 2_100, 1_100), start + Duration::from_secs(31))
            .expect("fresh baseline should recover on the next interval");
        assert!((next.utilization_percent - 50.0).abs() < 0.001);
    }

    #[test]
    fn explicit_reset_clears_both_counter_baseline_and_latest_value() {
        let start = Instant::now();
        let mut tracker = CpuUsageTracker::default();
        tracker.observe(sample(100, 200, 100), start);
        tracker.observe(sample(150, 300, 150), start + Duration::from_secs(1));
        assert!(tracker
            .latest_reading(start + Duration::from_secs(1), Duration::from_secs(2))
            .is_some());

        tracker.reset();
        assert!(tracker
            .latest_reading(start + Duration::from_secs(1), Duration::from_secs(2))
            .is_none());
        assert!(tracker
            .observe(sample(200, 400, 200), start + Duration::from_secs(2))
            .is_none());
    }

    #[test]
    fn invalid_sample_clears_the_cached_reading() {
        let start = Instant::now();
        let mut tracker = CpuUsageTracker::default();
        tracker.observe(sample(100, 200, 100), start);
        tracker.observe(sample(150, 300, 150), start + Duration::from_secs(1));
        assert!(tracker
            .latest_reading(start + Duration::from_secs(1), Duration::from_secs(2))
            .is_some());

        assert!(tracker
            .observe(sample(10, 20, 10), start + Duration::from_secs(2))
            .is_none());
        assert!(tracker
            .latest_reading(start + Duration::from_secs(2), Duration::from_secs(2))
            .is_none());
    }

    #[test]
    fn counter_rollback_does_not_produce_a_negative_reading() {
        let mut tracker = CpuUsageTracker::default();
        let start = Instant::now();
        tracker.observe(sample(100, 200, 100), start);
        assert!(tracker
            .observe(sample(10, 20, 10), start + Duration::from_secs(1))
            .is_none());
        assert!(tracker
            .observe(sample(20, 40, 20), start + Duration::from_secs(2))
            .is_some());
    }

    #[test]
    fn rejects_impossible_idle_and_zero_total_deltas() {
        let start = Instant::now();
        let mut impossible = CpuUsageTracker::default();
        impossible.observe(sample(10, 20, 10), start);
        assert!(impossible
            .observe(sample(30, 21, 10), start + Duration::from_secs(1))
            .is_none());

        let mut zero = CpuUsageTracker::default();
        zero.observe(sample(10, 20, 10), start);
        assert!(zero
            .observe(sample(10, 20, 10), start + Duration::from_secs(1))
            .is_none());
    }

    #[test]
    fn rapid_load_changes_are_measured_per_actual_interval() {
        let start = Instant::now();
        let mut tracker = CpuUsageTracker::default();
        tracker.observe(sample(1_000, 2_000, 1_000), start);
        let high = tracker
            .observe(
                sample(1_100, 2_300, 1_300),
                start + Duration::from_millis(250),
            )
            .unwrap();
        assert!((high.utilization_percent - 83.333333).abs() < 0.01);
        let idle = tracker
            .observe(sample(3_100, 3_300, 2_300), start + Duration::from_secs(1))
            .unwrap();
        assert!((idle.utilization_percent - 0.0).abs() < 0.001);
    }
}
