/*!
Carries panics of event callbacks over the system code between the callback and the events loop.

A panic must not unwind through the window procedures called by the system: Rust aborts the process in that case. While one of the
NWG event loops is running, a panic is stored instead, and it is raised again as soon as the control is back in the loop.
*/
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe};

thread_local! {
    static LOOP_DEPTH: Cell<u32> = Cell::new(0);
    static PENDING: RefCell<Option<Box<dyn Any + Send>>> = RefCell::new(None);
}

/// Marks the current thread as running an events loop
pub struct LoopGuard(());

impl LoopGuard {
    pub fn enter() -> LoopGuard {
        LOOP_DEPTH.with(|d| d.set(d.get() + 1));
        LoopGuard(())
    }
}

impl Drop for LoopGuard {
    fn drop(&mut self) {
        let _ = LOOP_DEPTH.try_with(|d| d.set(d.get() - 1));
    }
}

/// Run a user callback. Returns `None` if it panicked, or if it was not called because of an earlier panic that is still on its way
/// to the events loop. Outside of an events loop there is nothing to carry the panic to, so it is left alone.
pub fn guard<R, F: FnOnce() -> R>(callback: F) -> Option<R> {
    use winapi::um::winuser::PostQuitMessage;

    let in_loop = LOOP_DEPTH.try_with(|d| d.get() > 0).unwrap_or(false);
    if !in_loop {
        return Some(callback());
    }

    if PENDING.with(|p| p.borrow().is_some()) {
        return None;
    }

    match panic::catch_unwind(AssertUnwindSafe(callback)) {
        Ok(value) => Some(value),
        Err(payload) => {
            PENDING.with(|p| *p.borrow_mut() = Some(payload));

            // Ends the loops owned by the system, such as the one of a message box
            unsafe { PostQuitMessage(1); }

            None
        }
    }
}

/// Raise the stored panic, if there is one
pub fn resume() {
    use winapi::um::winuser::{MSG, PeekMessageW, PM_REMOVE, WM_QUIT};

    if let Some(payload) = PENDING.with(|p| p.borrow_mut().take()) {
        // The quit message was only meant for the loops of the system
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, std::ptr::null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE);
        }

        panic::resume_unwind(payload);
    }
}
