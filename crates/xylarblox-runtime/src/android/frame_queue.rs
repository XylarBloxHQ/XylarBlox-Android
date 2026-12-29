//! `XYLARBLOX_ANDROID_FRAMES_AHEAD=<n>`: how many presented frames may still be
//! waiting for the graphics card when the engine starts the next one.
//!
//! When the card is the slower half, the engine runs ahead of it and every frame
//! waits behind the ones before, so what the player sees answers input from
//! several frames ago. The wait here is on the presenting thread, which owns the
//! queue for the length of the present, so the marker needs no lock of its own.

use std::collections::VecDeque;
use std::ffi::{c_void, CStr};
use std::sync::{Mutex, OnceLock};

const ENV: &str = "XYLARBLOX_ANDROID_FRAMES_AHEAD";
const MOST_FRAMES: usize = 3;
/// Loading a place can keep the card busy for longer than this. The game then
/// goes on without waiting, and the frame is waited for after the next one.
const LONGEST_WAIT_NS: u64 = 100_000_000;

const SUCCESS: i32 = 0;
const TIMEOUT: i32 = 2;
const FENCE_CREATE_INFO: i32 = 8;

type GetProc = extern "C" fn(u64, *const std::ffi::c_char) -> *mut c_void;

#[repr(C)]
struct FenceCreateInfo {
    s_type: i32,
    next: *const c_void,
    flags: u32,
}

#[derive(Clone, Copy)]
struct Commands {
    create_fence: extern "C" fn(u64, *const FenceCreateInfo, *const c_void, *mut u64) -> i32,
    destroy_fence: extern "C" fn(u64, u64, *const c_void),
    wait_for_fences: extern "C" fn(u64, u32, *const u64, u32, u64) -> i32,
    reset_fences: extern "C" fn(u64, u32, *const u64) -> i32,
    submit: extern "C" fn(u64, u32, *const c_void, u64) -> i32,
}

impl Commands {
    fn load(device: u64, get: GetProc) -> Option<Self> {
        let find = |name: &CStr| Some(get(device, name.as_ptr())).filter(|f| !f.is_null());
        // SAFETY: each is the driver's answer for the name, and the field has the
        // specification's signature for it.
        unsafe {
            Some(Commands {
                create_fence: std::mem::transmute::<*mut c_void, _>(find(c"vkCreateFence")?),
                destroy_fence: std::mem::transmute::<*mut c_void, _>(find(c"vkDestroyFence")?),
                wait_for_fences: std::mem::transmute::<*mut c_void, _>(find(c"vkWaitForFences")?),
                reset_fences: std::mem::transmute::<*mut c_void, _>(find(c"vkResetFences")?),
                submit: std::mem::transmute::<*mut c_void, _>(find(c"vkQueueSubmit")?),
            })
        }
    }
}

struct Queue {
    device: u64,
    commands: Commands,
    /// One for each frame sent and not known to be finished, oldest first.
    sent: VecDeque<u64>,
    spare: Vec<u64>,
}

impl Queue {
    fn new(device: u64, commands: Commands) -> Self {
        Queue { device, commands, sent: VecDeque::new(), spare: Vec::new() }
    }

    /// Mark the end of the frame just presented on `queue`, then wait until at
    /// most `ahead` frames are unfinished. `false` when the driver refused, and
    /// the limit has to be given up.
    fn frame_presented(&mut self, queue: u64, ahead: usize) -> bool {
        let Some(fence) = self.spare.pop().or_else(|| self.create_fence()) else { return false };
        if (self.commands.submit)(queue, 0, std::ptr::null(), fence) != SUCCESS {
            self.spare.push(fence);
            return false;
        }
        self.sent.push_back(fence);
        while self.sent.len() > ahead {
            let oldest = self.sent[0];
            match (self.commands.wait_for_fences)(self.device, 1, &oldest, 1, LONGEST_WAIT_NS) {
                SUCCESS => {}
                TIMEOUT => return true,
                _ => return false,
            }
            if (self.commands.reset_fences)(self.device, 1, &oldest) != SUCCESS {
                return false;
            }
            self.sent.pop_front();
            self.spare.push(oldest);
        }
        true
    }

    fn create_fence(&self) -> Option<u64> {
        let info = FenceCreateInfo { s_type: FENCE_CREATE_INFO, next: std::ptr::null(), flags: 0 };
        let mut fence = 0;
        ((self.commands.create_fence)(self.device, &info, std::ptr::null(), &mut fence) == SUCCESS).then_some(fence)
    }

    /// Before the device goes, when nothing sent can still be running.
    fn destroy(self) {
        for fence in self.sent.into_iter().chain(self.spare) {
            (self.commands.destroy_fence)(self.device, fence, std::ptr::null());
        }
    }
}

enum Limit {
    WaitingForDevice,
    Running(Queue),
    GivenUp(Queue),
}

static LIMIT: Mutex<Limit> = Mutex::new(Limit::WaitingForDevice);

fn configured(value: Option<&str>) -> (Option<usize>, Option<String>) {
    let Some(text) = value.map(str::trim).filter(|t| !t.is_empty()) else { return (None, None) };
    match text.parse::<usize>() {
        Ok(frames) if frames <= MOST_FRAMES => (Some(frames), None),
        _ => (None, Some(format!("{ENV}={text:?} is not a number of frames from 0 to {MOST_FRAMES}; left off"))),
    }
}

fn frames_ahead() -> Option<usize> {
    static AHEAD: OnceLock<Option<usize>> = OnceLock::new();
    *AHEAD.get_or_init(|| {
        let (frames, complaint) = configured(std::env::var(ENV).ok().as_deref());
        if let Some(complaint) = complaint {
            tracing::warn!(target: "vulkan", "{complaint}");
        }
        if let Some(frames) = frames {
            tracing::info!(target: "vulkan", "{ENV}={frames}: the engine waits for the graphics card");
        }
        frames
    })
}

/// The engine made a device. `get` is the driver's own `vkGetDeviceProcAddr`.
pub fn device_created(device: u64, get: GetProc) {
    if frames_ahead().is_none() {
        return;
    }
    if let Some(commands) = Commands::load(device, get) {
        *lock() = Limit::Running(Queue::new(device, commands));
    }
}

/// Called on the presenting thread, right after a present that succeeded.
pub fn frame_presented(queue: u64) {
    let Some(ahead) = frames_ahead() else { return };
    let mut limit = lock();
    let Limit::Running(running) = &mut *limit else { return };
    if running.frame_presented(queue, ahead) {
        return;
    }
    tracing::warn!(target: "vulkan", "the graphics card refused a marker; {ENV} is off from here");
    if let Limit::Running(stopped) = std::mem::replace(&mut *limit, Limit::WaitingForDevice) {
        *limit = Limit::GivenUp(stopped);
    }
}

/// The engine is about to destroy `device`.
pub fn device_going(device: u64) {
    let mut limit = lock();
    let ours = matches!(&*limit, Limit::Running(q) | Limit::GivenUp(q) if q.device == device);
    if !ours {
        return;
    }
    if let Limit::Running(queue) | Limit::GivenUp(queue) = std::mem::replace(&mut *limit, Limit::WaitingForDevice) {
        queue.destroy();
    }
}

fn lock() -> std::sync::MutexGuard<'static, Limit> {
    LIMIT.lock().unwrap_or_else(|e| e.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Card {
        made: u64,
        destroyed: Vec<u64>,
        submitted: Vec<u64>,
        waited: Vec<u64>,
        answer: i32,
    }

    thread_local!(static CARD: RefCell<Card> = RefCell::default());

    fn card<R>(f: impl FnOnce(&mut Card) -> R) -> R {
        CARD.with_borrow_mut(f)
    }

    extern "C" fn create(_: u64, _: *const FenceCreateInfo, _: *const c_void, out: *mut u64) -> i32 {
        card(|c| {
            c.made += 1;
            // SAFETY: the caller's own local.
            unsafe { *out = c.made };
        });
        SUCCESS
    }
    extern "C" fn destroy(_: u64, fence: u64, _: *const c_void) {
        card(|c| c.destroyed.push(fence));
    }
    extern "C" fn wait(_: u64, _: u32, fence: *const u64, _: u32, _: u64) -> i32 {
        // SAFETY: the caller's own local.
        card(|c| c.waited.push(unsafe { *fence }));
        card(|c| c.answer)
    }
    extern "C" fn reset(_: u64, _: u32, _: *const u64) -> i32 {
        SUCCESS
    }
    extern "C" fn submit(_: u64, _: u32, _: *const c_void, fence: u64) -> i32 {
        card(|c| c.submitted.push(fence));
        SUCCESS
    }

    fn queue() -> Queue {
        let commands = Commands {
            create_fence: create,
            destroy_fence: destroy,
            wait_for_fences: wait,
            reset_fences: reset,
            submit,
        };
        Queue::new(1, commands)
    }

    #[test]
    fn one_frame_ahead_waits_for_the_one_before() {
        let mut queue = queue();
        for _ in 0..5 {
            assert!(queue.frame_presented(7, 1));
        }
        card(|c| {
            assert_eq!(c.submitted, [1, 2, 1, 2, 1]);
            assert_eq!(c.waited, [1, 2, 1, 2]);
        });
        queue.destroy();
        card(|c| {
            c.destroyed.sort_unstable();
            assert_eq!(c.destroyed, [1, 2]);
        });
    }

    #[test]
    fn no_frame_ahead_waits_for_the_frame_just_sent() {
        let mut queue = queue();
        for _ in 0..3 {
            assert!(queue.frame_presented(7, 0));
        }
        card(|c| assert_eq!((c.submitted.as_slice(), c.waited.as_slice()), (&[1, 1, 1][..], &[1, 1, 1][..])));
    }

    #[test]
    fn more_frames_ahead_keep_more_markers() {
        let mut queue = queue();
        for _ in 0..9 {
            assert!(queue.frame_presented(7, 3));
        }
        assert_eq!(card(|c| (c.made, c.waited.len())), (4, 6));
    }

    #[test]
    fn a_busy_card_is_caught_up_with_and_a_lost_one_is_reported() {
        let mut queue = queue();
        assert!(queue.frame_presented(7, 1));
        card(|c| c.answer = TIMEOUT);
        assert!(queue.frame_presented(7, 1));
        assert_eq!(queue.sent.len(), 2);
        card(|c| c.answer = SUCCESS);
        assert!(queue.frame_presented(7, 1));
        assert_eq!(queue.sent.len(), 1);
        card(|c| c.answer = -4);
        assert!(!queue.frame_presented(7, 1));
        queue.destroy();
        assert!(card(|c| c.destroyed.len() as u64 == c.made));
    }

    #[test]
    fn only_a_sane_value_turns_it_on() {
        for off in [None, Some("")] {
            assert_eq!(configured(off), (None, None));
        }
        assert_eq!(configured(Some("0")), (Some(0), None));
        assert_eq!(configured(Some(" 1 ")), (Some(1), None));
        for bad in ["4", "-1", "on", "1.5"] {
            let (frames, complaint) = configured(Some(bad));
            assert!(frames.is_none() && complaint.is_some(), "{bad}");
        }
    }
}
