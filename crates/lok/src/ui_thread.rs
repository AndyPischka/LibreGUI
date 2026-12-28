// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Runs calls on the thread that owns LibreOffice's windows.
//!
//! On Windows LibreOffice handles its windows on a thread of its own. Loading a
//! presentation from another thread ends in a deadlock: that thread holds
//! LibreOffice's lock and waits for the window thread, which waits for the
//! lock. Elsewhere [`run`] simply calls the function.

#[cfg(not(windows))]
use crate::Error;

#[cfg(not(windows))]
pub fn attach() -> Result<(), Error> {
    Ok(())
}

#[cfg(not(windows))]
pub fn run<R>(f: impl FnOnce() -> R) -> Result<R, Error> {
    Ok(f())
}

#[cfg(windows)]
pub use windows::{attach, run};

#[cfg(windows)]
mod windows {
    use std::any::Any;
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
    use std::ptr;
    use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, CreateWindowExW, DefWindowProcW, EnumWindows, GetClassNameW,
        GetWindowThreadProcessId, HWND_MESSAGE, PostMessageW, PostThreadMessageW, RegisterClassW,
        SetWindowsHookExW, UnhookWindowsHookEx, WH_GETMESSAGE, WM_APP, WM_NULL, WNDCLASSW,
    };
    use windows_sys::core::{BOOL, w};

    use crate::Error;

    type Job = Box<dyn FnOnce()>;
    type Panic = Box<dyn Any + Send + 'static>;
    type JobResult<R> = Result<R, Panic>;

    /// Our message: `wparam` is a `Box<Job>` turned into a pointer.
    const RUN: u32 = WM_APP + 77;
    const PATIENCE: Duration = Duration::from_secs(10);

    /// Our window on LibreOffice's thread: 0 before it exists, -1 while it is
    /// being created.
    static WINDOW: AtomicIsize = AtomicIsize::new(0);
    static THREAD: AtomicU32 = AtomicU32::new(0);

    /// Returns `None` to run inline only when already on the attached window
    /// thread, or `Some(window)` when the job must be posted. An invalid window
    /// or thread ID 0 means attachment did not complete. This is an error even
    /// if the thread IDs match: failed attachment must never enable the old
    /// caller-thread fallback or leave a partially attached window usable.
    fn destination(window: isize, thread: u32, current: u32) -> Result<Option<isize>, Error> {
        if window <= 0 || thread == 0 {
            Err(Error::WindowThreadUnavailable)
        } else if thread == current {
            Ok(None)
        } else {
            Ok(Some(window))
        }
    }

    fn receive<R>(receiver: mpsc::Receiver<JobResult<R>>) -> Result<R, Error> {
        receive_for(receiver, PATIENCE)
    }

    fn receive_for<R>(
        receiver: mpsc::Receiver<JobResult<R>>,
        patience: Duration,
    ) -> Result<R, Error> {
        match receiver.recv_timeout(patience) {
            Ok(Ok(result)) => Ok(result),
            Ok(Err(panic)) => resume_unwind(panic),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(Error::WindowThreadTimeout),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(Error::WindowThreadDisconnected),
        }
    }

    unsafe extern "system" fn procedure(
        window: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == RUN {
            // SAFETY: only `run` sends this message, with a leaked box.
            let job = unsafe { Box::from_raw(wparam as *mut Job) };
            job();
            return 0;
        }
        unsafe { DefWindowProcW(window, message, wparam, lparam) }
    }

    /// Called on LibreOffice's thread; creates our window there.
    unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if WINDOW
            .compare_exchange(0, -1, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            // SAFETY: plain window creation with a static class name.
            let window = unsafe {
                let instance = GetModuleHandleW(ptr::null());
                let class = WNDCLASSW {
                    lpfnWndProc: Some(procedure),
                    hInstance: instance,
                    lpszClassName: w!("LibreGuiJobs"),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&class);
                CreateWindowExW(
                    0,
                    w!("LibreGuiJobs"),
                    w!(""),
                    0,
                    0,
                    0,
                    0,
                    0,
                    HWND_MESSAGE,
                    ptr::null_mut(),
                    instance,
                    ptr::null(),
                )
            };
            WINDOW.store(window as isize, Ordering::SeqCst);
        }
        unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
    }

    /// Looks for LibreOffice's window for internal messages in our process.
    unsafe extern "system" fn find(window: HWND, thread: LPARAM) -> BOOL {
        let mut process = 0;
        let mut name = [0u16; 32];
        // SAFETY: `thread` points to the local variable in `attach`.
        unsafe {
            let id = GetWindowThreadProcessId(window, &mut process);
            let length = GetClassNameW(window, name.as_mut_ptr(), name.len() as i32);
            let name = String::from_utf16_lossy(&name[..length.max(0) as usize]);
            if process == GetCurrentProcessId() && name == "SALCOMWND" {
                *(thread as *mut u32) = id;
                return 0;
            }
        }
        1
    }

    /// Puts our window onto LibreOffice's thread. Call once, after LibreOffice
    /// has started. Failure is returned to the caller; it never permits calls
    /// to run on the caller's thread.
    pub fn attach() -> Result<(), Error> {
        // Thread ID 0 means that no attachment has completed. Clear any stale
        // state so every failure below leaves dispatch fail-closed.
        THREAD.store(0, Ordering::SeqCst);
        let start = Instant::now();
        let mut thread_id = 0u32;
        while thread_id == 0 && start.elapsed() < PATIENCE {
            unsafe { EnumWindows(Some(find), &raw mut thread_id as LPARAM) };
            thread::sleep(Duration::from_millis(5));
        }
        if thread_id == 0 {
            return Err(Error::WindowThreadUnavailable);
        }

        // SAFETY: the hook only runs in our own process and is removed again.
        let hook =
            unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(hook), ptr::null_mut(), thread_id) };
        if hook.is_null() {
            return Err(Error::WindowThreadUnavailable);
        }

        let mut post_failed = false;
        while WINDOW.load(Ordering::SeqCst) <= 0 && start.elapsed() < PATIENCE {
            // The thread's queue may not exist yet, so a failed wake-up post is
            // retried. If the window never appears, the failure is returned.
            if unsafe { PostThreadMessageW(thread_id, WM_NULL, 0, 0) } == 0 {
                post_failed = true;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let unhooked = unsafe { UnhookWindowsHookEx(hook) } != 0;
        if !unhooked {
            return Err(Error::WindowThreadUnavailable);
        }

        let window = WINDOW.load(Ordering::SeqCst);
        if window <= 0 {
            return Err(if post_failed {
                Error::WindowThreadPostFailed
            } else {
                Error::WindowThreadUnavailable
            });
        }
        THREAD.store(thread_id, Ordering::SeqCst);
        Ok(())
    }

    /// Calls `f` on LibreOffice's thread and waits for the result. If the
    /// window is unavailable or the post fails, returns an error instead of
    /// executing `f` on the caller's thread.
    pub fn run<R>(f: impl FnOnce() -> R) -> Result<R, Error> {
        let current = unsafe { GetCurrentThreadId() };
        let window = match destination(
            WINDOW.load(Ordering::SeqCst),
            THREAD.load(Ordering::SeqCst),
            current,
        )? {
            None => return Ok(f()),
            Some(window) => window,
        };

        let (sender, receiver) = mpsc::channel();
        let job: Box<dyn FnOnce() + '_> = Box::new(move || {
            // A panic must not unwind into LibreOffice.
            let _ = sender.send(catch_unwind(AssertUnwindSafe(f)));
        });
        // SAFETY: every return path waits until the job has run or dropped its
        // sender. A disconnected channel means the job was dropped without
        // running, so everything it borrows still outlives the job.
        let job: Job = unsafe { std::mem::transmute(job) };
        let job = Box::into_raw(Box::new(job));
        // Not SendMessage: LibreOffice's COM calls fail inside a sent message.
        if unsafe { PostMessageW(window as HWND, RUN, job as WPARAM, 0) } == 0 {
            // SAFETY: the message was not queued, so the job is still ours.
            // Drop it without running: caller-thread execution is forbidden.
            drop(unsafe { Box::from_raw(job) });
            return Err(Error::WindowThreadPostFailed);
        }
        receive(receiver)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn failed_attachment_never_selects_inline_execution() {
            assert!(matches!(
                destination(0, 7, 7),
                Err(Error::WindowThreadUnavailable)
            ));
            assert!(matches!(
                destination(1, 0, 7),
                Err(Error::WindowThreadUnavailable)
            ));
        }

        #[test]
        fn attached_window_thread_alone_runs_inline() {
            assert!(matches!(destination(1, 7, 7), Ok(None)));
            assert!(matches!(destination(1, 7, 8), Ok(Some(1))));
        }

        #[test]
        fn disconnected_job_returns_an_error() {
            let (sender, receiver) = mpsc::channel::<JobResult<()>>();
            drop(sender);
            assert!(matches!(
                receive(receiver),
                Err(Error::WindowThreadDisconnected)
            ));
        }

        #[test]
        fn unanswered_job_reaches_a_controlled_timeout() {
            let (sender, receiver) = mpsc::channel::<JobResult<()>>();
            let result = receive_for(receiver, Duration::ZERO);
            assert!(matches!(result, Err(Error::WindowThreadTimeout)));
            drop(sender);
        }

        #[test]
        fn completed_job_returns_its_value() {
            let (sender, receiver) = mpsc::channel();
            let _ = sender.send(Ok(42));
            assert!(matches!(receive(receiver), Ok(42)));
        }
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::{attach, run};

    #[test]
    fn non_windows_behavior_remains_direct() {
        let mut called = false;
        let result = run(|| {
            called = true;
            42
        });
        assert!(matches!(result, Ok(42)));
        assert!(called);
        assert!(attach().is_ok());
    }
}
