//! State shared between the HTTP server (core 0) and the generator thread (core 1).
use sigcore::Mode;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

pub struct Inner {
    pub mode: Mode,
    pub error: Option<String>,
}

pub struct State {
    pub inner: Mutex<Inner>,
    /// Bumped on every mode change; the generator polls it to know when to stop.
    pub gen: AtomicU32,
    /// u32: Xtensa has no 64-bit atomics. Wraps after 2^32 frames.
    pub frames: AtomicU32,
    /// Generation whose drivers are up (or which failed / is idle).
    pub applied: AtomicU32,
}

impl State {
    pub fn new() -> Self {
        Self { inner: Mutex::new(Inner { mode: Mode::Idle, error: None }), gen: AtomicU32::new(0), frames: AtomicU32::new(0), applied: AtomicU32::new(u32::MAX) }
    }

    /// Returns the new generation number.
    pub fn set_mode(&self, mode: Mode) -> u32 {
        let mut i = self.inner.lock().unwrap();
        i.mode = mode;
        i.error = None;
        self.frames.store(0, Ordering::SeqCst);
        self.gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// (mode, error, frames, applied)
    pub fn snapshot(&self) -> (Mode, Option<String>, u64, bool) {
        let i = self.inner.lock().unwrap();
        let applied = self.applied.load(Ordering::SeqCst) == self.gen.load(Ordering::SeqCst);
        (i.mode.clone(), i.error.clone(), self.frames.load(Ordering::SeqCst).into(), applied)
    }

    pub fn mark_applied(&self, gen: u32) {
        self.applied.store(gen, Ordering::SeqCst);
    }

    pub fn is_applied(&self, gen: u32) -> bool {
        self.applied.load(Ordering::SeqCst) == gen
    }

    /// Mode + generation read atomically with respect to `set_mode`.
    pub fn current(&self) -> (Mode, u32) {
        let i = self.inner.lock().unwrap();
        (i.mode.clone(), self.gen.load(Ordering::SeqCst))
    }

    pub fn is_current(&self, gen: u32) -> bool {
        self.gen.load(Ordering::Relaxed) == gen
    }

    pub fn set_error(&self, gen: u32, err: String) {
        let mut i = self.inner.lock().unwrap();
        if self.is_current(gen) {
            i.error = Some(err);
        }
    }

    pub fn count(&self, gen: u32) {
        if self.is_current(gen) {
            self.frames.fetch_add(1, Ordering::Relaxed);
        }
    }
}
