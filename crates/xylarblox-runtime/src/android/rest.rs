use std::ffi::c_int;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

const SHORTEST_NS: u64 = 250_000;
const LONGEST_NS: u64 = 1_000_000;
const RESTS_PER_FRAME: u64 = 16;
const FIXED_LENGTH_SETTING: &str = "XYLARBLOX_ANDROID_POLL_COALESCE_US";

#[derive(Default)]
pub struct Rest {
    frames: AtomicU64,
    last_frame_ns: AtomicU64,
    length: AtomicU64,
}

impl Rest {
    pub fn is_on() -> bool {
        fixed_length_ns() != Some(0)
    }

    pub fn wait_for_events(&self, epoll: c_int, frames: u64) {
        let now_ns = super::looper::clock_ns();
        let adapted_ns = self.length_ns(frames, now_ns);
        sleep_until_ready(epoll, fixed_length_ns().unwrap_or(adapted_ns));
    }

    fn length_ns(&self, frames: u64, now_ns: u64) -> u64 {
        let new_frames = frames.saturating_sub(self.frames.load(Ordering::Relaxed));
        if new_frames > 0 {
            let since_last_ns = now_ns.saturating_sub(self.last_frame_ns.load(Ordering::Relaxed));
            self.frames.store(frames, Ordering::Relaxed);
            self.last_frame_ns.store(now_ns, Ordering::Relaxed);
            self.length.store(since_last_ns / new_frames / RESTS_PER_FRAME, Ordering::Relaxed);
        }
        self.length.load(Ordering::Relaxed).clamp(SHORTEST_NS, LONGEST_NS)
    }
}

fn fixed_length_ns() -> Option<u64> {
    static FIXED: OnceLock<Option<u64>> = OnceLock::new();
    *FIXED.get_or_init(|| {
        let microseconds: u64 = std::env::var(FIXED_LENGTH_SETTING).ok()?.trim().parse().ok()?;
        microseconds.checked_mul(1_000)
    })
}

fn sleep_until_ready(epoll: c_int, length_ns: u64) {
    let mut ready = libc::pollfd { fd: epoll, events: libc::POLLIN, revents: 0 };
    let length = libc::timespec {
        tv_sec: (length_ns / 1_000_000_000) as libc::time_t,
        tv_nsec: (length_ns % 1_000_000_000) as libc::c_long,
    };
    // SAFETY: one live descriptor entry and a fully initialised timeout.
    unsafe { libc::ppoll(&mut ready, 1, &length, std::ptr::null()) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    const SECOND_NS: u64 = 1_000_000_000;

    fn length_at(frames_per_second: u64) -> u64 {
        let rest = Rest::default();
        (1..=10).fold(0, |_, frame| rest.length_ns(frame, frame * SECOND_NS / frames_per_second))
    }

    #[test]
    fn a_rest_never_takes_more_than_a_small_part_of_a_frame() {
        assert_eq!(length_at(30), LONGEST_NS);
        assert_eq!(length_at(60), LONGEST_NS);
        assert_eq!(length_at(120), 520_833);
        assert_eq!(length_at(300), SHORTEST_NS);
        assert_eq!(length_at(1000), SHORTEST_NS);
    }

    #[test]
    fn frames_missed_between_two_rests_are_counted() {
        let rest = Rest::default();
        rest.length_ns(10, SECOND_NS);
        assert_eq!(rest.length_ns(12, SECOND_NS + 2 * SECOND_NS / 120), 520_833);
        assert_eq!(rest.length_ns(12, SECOND_NS * 9), 520_833);
    }

    #[test]
    fn an_event_ends_the_rest_early() {
        // SAFETY: plain descriptors, checked and closed here.
        unsafe {
            let (epoll, wake) = (libc::epoll_create1(0), libc::eventfd(1, 0));
            assert!(epoll >= 0 && wake >= 0);
            let mut event = libc::epoll_event { events: libc::EPOLLIN as u32, u64: 0 };
            assert_eq!(libc::epoll_ctl(epoll, libc::EPOLL_CTL_ADD, wake, &mut event), 0);
            let start = Instant::now();
            sleep_until_ready(epoll, 5 * SECOND_NS);
            assert!(start.elapsed() < Duration::from_secs(2));
            libc::close(wake);
            sleep_until_ready(epoll, 2_000_000);
            assert!(start.elapsed() >= Duration::from_millis(2));
            libc::close(epoll);
        }
    }
}
