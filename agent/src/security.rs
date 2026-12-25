//! Small security helpers: login throttling against PIN brute force.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

struct Entry {
    failures: u32,
    last: Instant,
    locked_until: Option<Instant>,
}

/// Allows a few failed PIN attempts per client before a short lockout.
pub struct LoginThrottle {
    max_attempts: u32,
    lock_seconds: f64,
    reset_after: f64,
    state: Mutex<HashMap<String, Entry>>,
}

impl LoginThrottle {
    pub fn new(max_attempts: u32, lock_seconds: f64, reset_after: f64) -> Self {
        Self {
            max_attempts: max_attempts.max(1),
            lock_seconds: lock_seconds.max(0.0),
            reset_after: reset_after.max(0.0),
            state: Mutex::new(HashMap::new()),
        }
    }

    /// Seconds remaining in the lockout, or 0 when the client may try again.
    pub fn retry_after(&self, client: &str) -> f64 {
        let now = Instant::now();
        let state = self.state.lock().unwrap();
        match state.get(client).and_then(|entry| entry.locked_until) {
            Some(until) if until > now => (until - now).as_secs_f64(),
            _ => 0.0,
        }
    }

    pub fn record_failure(&self, client: &str) {
        let now = Instant::now();
        let mut state = self.state.lock().unwrap();
        let reset_after = Duration::from_secs_f64(self.reset_after);
        let entry = state.entry(client.to_string()).or_insert(Entry {
            failures: 0,
            last: now,
            locked_until: None,
        });
        if now.duration_since(entry.last) > reset_after {
            entry.failures = 0;
            entry.locked_until = None;
        }
        entry.failures += 1;
        entry.last = now;
        if entry.failures >= self.max_attempts {
            entry.failures = 0;
            entry.locked_until = Some(now + Duration::from_secs_f64(self.lock_seconds));
        }
    }

    pub fn record_success(&self, client: &str) {
        let mut state = self.state.lock().unwrap();
        state.remove(client);
    }
}

impl Default for LoginThrottle {
    fn default() -> Self {
        Self::new(5, 30.0, 600.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_after_max_attempts_and_recovers() {
        let throttle = LoginThrottle::new(3, 0.08, 10.0);
        assert_eq!(throttle.retry_after("1.2.3.4"), 0.0);
        for _ in 0..3 {
            throttle.record_failure("1.2.3.4");
        }
        let wait = throttle.retry_after("1.2.3.4");
        assert!(wait > 0.0 && wait <= 0.08, "unexpected wait {wait}");
        assert_eq!(throttle.retry_after("5.6.7.8"), 0.0);

        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(throttle.retry_after("1.2.3.4"), 0.0);
    }

    #[test]
    fn success_clears_failures() {
        let throttle = LoginThrottle::new(3, 10.0, 10.0);
        throttle.record_failure("ip");
        throttle.record_failure("ip");
        throttle.record_success("ip");
        throttle.record_failure("ip");
        throttle.record_failure("ip");
        assert_eq!(throttle.retry_after("ip"), 0.0);
        throttle.record_failure("ip");
        assert!(throttle.retry_after("ip") > 0.0);
    }
}
