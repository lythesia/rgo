//! A process-wide Tokio [`Runtime`] held in a `static` [`OnceLock`], so you can spawn
//! fire-and-forget work from sync contexts (similar in spirit to Go’s `go`).
//!
//! # Keeping the runtime alive
//!
//! The full [`Runtime`] is stored in [`OnceLock`]. It is created on the first call to
//! [`init`], [`go`]/[`go!`](macro@go)/[`go_now!`](macro@go_now), or anything that touches the runtime. It is never dropped, so the
//! multi-thread scheduler and I/O/timer drivers stay available for the rest of the
//! process—no extra “keeper” [`std::thread`] or infinite `block_on` loop is required.
//!
//! # Waiting for results
//!
//! [`go`] returns a [`ResultHandle`]. Call [`ResultHandle::get`] on the **calling OS
//! thread** to block until the task completes and obtain `Result<R, JoinError>`.
//! The [`go_now!`](macro@go_now) macro is shorthand for `go!(...).get()` with the same
//! blocking semantics and deadlock caveats as [`ResultHandle::get`].
//! In async code, prefer spawning with this runtime’s [`Handle`] and awaiting the
//! [`JoinHandle`] instead of [`ResultHandle::get`], to avoid blocking a thread.
//!
//! # Deadlock caution
//!
//! Do **not** call [`ResultHandle::get`] from inside a task that is already running on
//! this same runtime: nested [`Handle::block_on`](Handle::block_on) on the runtime’s
//! worker threads can deadlock.
//!
//! # Example
//!
//! ```
//! use rgo::{go, init};
//!
//! init(); // optional; go() initializes the runtime on first use anyway
//!
//! let value = go!(async { 21 + 21 }).get().expect("task should succeed");
//! assert_eq!(value, 42);
//! ```
//!
//! # Panics
//!
//! - Building the runtime in [`init`] / first use panics if Tokio’s
//!   [`Builder::build`](tokio::runtime::Builder::build) fails (e.g. resource limits).

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Handle, Runtime};
use tokio::task::{JoinError, JoinHandle};

/// Lazily created process-wide Tokio runtime; never released, so workers stay up.
static GLOBAL_RT: OnceLock<Runtime> = OnceLock::new();

/// Returns the global multi-thread [`Runtime`]; initializes it on first call.
fn runtime() -> &'static Runtime {
    GLOBAL_RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("failed to create tokio runtime")
    })
}

/// [`Handle`] for the global runtime (cheap to clone if you need an owned handle).
fn handle() -> &'static Handle {
    runtime().handle()
}

/// Creates the global runtime up front (same effect as the first [`go`] call).
///
/// Use this in `main` if you want initialization (and any failure) to happen eagerly
/// or to make startup order obvious in logs.
pub fn init() {
    let _ = runtime();
}

/// Owning wrapper around [`JoinHandle`]: use [`ResultHandle::get`] to block for the
/// output from synchronous code.
pub struct ResultHandle<R> {
    handle: JoinHandle<R>,
}

impl<R> ResultHandle<R> {
    /// Blocks the current **OS thread** until the spawned task completes.
    ///
    /// Returns [`Ok`] with the task’s return value, or [`Err`] with a [`JoinError`] if
    /// the task was cancelled or panicked.
    ///
    /// # Panics
    ///
    /// Forwards any panic behavior of the inner [`JoinHandle`] when polled via
    /// [`Handle::block_on`](Handle::block_on) (same as awaiting the join handle in async
    /// code).
    ///
    /// # Deadlock
    ///
    /// Calling this from a task that already runs on the **global** runtime can
    /// deadlock. From pure sync code (not inside a worker of this runtime), this is the
    /// intended way to retrieve `R`.
    pub fn get(self) -> Result<R, JoinError> {
        handle().block_on(self.handle)
    }
}

/// Spawns `f` on the global runtime (Go-style “fire and forget” with a sync wait path).
///
/// The task is scheduled as soon as this returns; you do not need [`init`] or any extra
/// call to start execution.
///
/// To retrieve the result synchronously, use [`ResultHandle::get`]. For fire-and-forget,
/// drop the [`ResultHandle`] without calling [`ResultHandle::get`].
#[doc(alias = "spawn")]
pub fn go<F, R>(f: F) -> ResultHandle<R>
where
    F: Future<Output = R> + Send + 'static,
    R: Send + 'static,
{
    let handle = runtime().spawn(f);
    ResultHandle { handle }
}

/// Shorthand for [`go`] with an [`async` block](https://doc.rust-lang.org/stable/reference/expressions/block-expr.html#async-blocks).
///
/// Use this when you want ad-hoc `async` code without naming a separate `async fn` or
/// binding a future to a variable.
///
/// # Example
///
/// ```
/// use rgo::{go, init};
///
/// init();
///
/// let n = go!(async { 21 + 21 }).get().expect("task should succeed");
/// assert_eq!(n, 42);
/// ```
///
/// For [`async move`](https://doc.rust-lang.org/stable/reference/expressions/block-expr.html#async-move-blocks)
/// blocks, use `go!(async move { ... })`.
///
/// The same [`Send`] + `'static` requirements apply as for [`go`].
///
/// To block the current thread on the result immediately, use [`go_now!`](macro@go_now)
/// (`go!(...).get()`).
#[macro_export]
macro_rules! go {
    (async $body:block) => {
        $crate::go(async $body)
    };
    (async move $body:block) => {
        $crate::go(async move $body)
    };
}

/// Like [`go!`](macro@go), but immediately [`ResultHandle::get`]s on the **current OS
/// thread** and returns `Result<R, JoinError>`.
///
/// Equivalent to `go!(...).get()`.
///
/// # Example
///
/// ```
/// use rgo::{go_now, init};
///
/// init();
///
/// let n = go_now!(async { 21 + 21 }).expect("task should succeed");
/// assert_eq!(n, 42);
/// ```
///
/// For [`async move`](https://doc.rust-lang.org/stable/reference/expressions/block-expr.html#async-move-blocks)
/// blocks, use `go_now!(async move { ... })`.
///
/// The same [`Send`] + `'static` requirements and [`ResultHandle::get`] deadlock caution
/// apply as for [`go`].
#[macro_export]
macro_rules! go_now {
    (async $body:block) => {
        $crate::go(async $body).get()
    };
    (async move $body:block) => {
        $crate::go(async move $body).get()
    };
}
