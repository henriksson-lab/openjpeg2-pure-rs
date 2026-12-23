//! Thread pool and thread-local workspace for parallel tile/block processing.
//!
//! Translated from the OpenJPEG core module `thread`.

use super::{dwt, t1};
use std::collections::VecDeque;
use std::ptr::NonNull;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

// Translation scaffold for OpenJPEG core module `thread`.

pub type OpjJobFn = unsafe fn(ThreadJobPayload, &mut RustTls);

/// Shared mutex used by translated worker jobs that update shared state.
pub type RustMutex = Mutex<()>;
/// Optional handle to a [`RustMutex`] shared with worker jobs.
///
/// Building a `Some` handle is `unsafe` ([`MutexHandle::new`]): the caller
/// promises the mutex outlives every copy of the handle. That contract is what
/// makes the safe [`lock_manager`] sound.
#[derive(Clone, Copy, Debug, Default)]
pub struct MutexHandle(Option<NonNull<RustMutex>>);

impl MutexHandle {
    /// No mutex: locking yields no guard (single-threaded callers).
    pub const NONE: MutexHandle = MutexHandle(None);

    /// # Safety
    ///
    /// `mutex` must stay alive (and not move) until every copy of the returned
    /// handle is gone, i.e. until all jobs holding it have completed.
    pub unsafe fn new(mutex: &RustMutex) -> MutexHandle {
        MutexHandle(Some(NonNull::from(mutex)))
    }
}

/// Locks the optional event-manager mutex, returning a guard held for the
/// caller's scope so event emission is serialized across worker threads. A
/// [`MutexHandle::NONE`] handle (no serialization required) yields no guard.
///
/// The guard's lifetime is not tied to the handle; callers must drop it within
/// the scope in which the handle is valid (they always bind it to a local).
pub fn lock_manager(handle: MutexHandle) -> Option<std::sync::MutexGuard<'static, ()>> {
    // SAFETY: a `Some` handle can only be built by `MutexHandle::new`, whose
    // contract guarantees the mutex is alive while any copy of the handle is.
    handle.0.map(|mutex| lock_ignore_poison(unsafe { mutex.as_ref() }))
}

/// Locks `mutex`, recovering the guard if a previous holder panicked. The pool
/// state stays consistent across a panic (all updates are single assignments),
/// so poisoning must not cascade into panics on every later lock.
fn lock_ignore_poison<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// `Condvar::wait` that tolerates a poisoned mutex (see `lock_ignore_poison`).
fn wait_ignore_poison<'a, T>(cv: &Condvar, guard: MutexGuard<'a, T>) -> MutexGuard<'a, T> {
    cv.wait(guard).unwrap_or_else(|e| e.into_inner())
}

/// Thread-local codec workspace reused by worker jobs.
pub struct RustTls {
    t1: Option<Box<t1::T1>>,
}

/// Errors returned by the Rust thread-pool compatibility layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreadError {
    InvalidTlsKey,
    InvalidThreadCount,
    NullThreadPool,
    ThreadSpawnFailed,
    WorkerStartupFailed,
    JobPanicked,
}

/// Queued worker job with its payload.
struct WorkerThreadJob {
    job_fn: OpjJobFn,
    payload: ThreadJobPayload,
}

// SAFETY: worker payloads contain transitional raw pointers into tile buffers
// owned by the caller. The translated callers (t1/dwt) submit jobs touching
// disjoint code-block/transform regions and call
// `opj_thread_pool_wait_completion` before those buffers can be dropped or
// accessed again by the submitting thread.
unsafe impl Send for WorkerThreadJob {}

/// Work item payload executed by the OpenJPEG worker pool.
pub enum ThreadJobPayload {
    T1Decode(Box<t1::T1CblkDecodeProcessingJob>),
    T1Encode(Box<t1::T1CblkEncodeProcessingJob>),
    DwtEncodeH(Box<dwt::DwtEncodeHJob>),
    DwtEncodeV(Box<dwt::DwtEncodeVJob>),
    DwtDecodeH(Box<dwt::DwtDecodeHJob>),
    DwtDecodeV(Box<dwt::DwtDecodeVJob>),
    Dwt97DecodeH(Box<dwt::Dwt97DecodeHJob>),
    Dwt97DecodeV(Box<dwt::Dwt97DecodeVJob>),
    /// Test-only payload: a counter bumped (or a panic triggered) by the job.
    #[cfg(test)]
    Test(std::sync::Arc<std::sync::atomic::AtomicUsize>, bool),
}

/// Worker-pool lifecycle state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WorkerThreadState {
    Ok,
    Stop,
    Error,
}

/// Shared queue and counters protected by the pool mutex.
struct PoolState {
    state: WorkerThreadState,
    job_queue: VecDeque<WorkerThreadJob>,
    pending_jobs_count: i32,
    waiting_worker_thread_count: usize,
    signaling_threshold: i32,
    /// Set when a job panicked on a worker thread. The panic is caught so the
    /// worker keeps serving the queue and `pending_jobs_count` stays accurate
    /// (otherwise `wait_completion` would block forever).
    job_panicked: bool,
}

/// Shared synchronization state for the worker pool.
///
/// Two condition variables keep the two wait-predicates on separate channels so
/// a wakeup for one can never be swallowed by a waiter for the other (the
/// single-`Condvar` + `notify_one` design deadlocked via lost wakeups):
/// - `job_available`: all waiters are workers watching the same predicate
///   ("queue non-empty or stop"), so `notify_one` dispatch is correct.
/// - `job_progress`: the producer (submit backpressure / `wait_completion`) and
///   `setup` watch heterogeneous predicates over the counters, so it is always
///   signalled with `notify_all`.
struct PoolShared {
    mutex: Mutex<PoolState>,
    job_available: Condvar,
    job_progress: Condvar,
}

/// Rust worker pool used for tier-1 and DWT parallel jobs.
pub struct RustThreadPool {
    worker_threads: Vec<JoinHandle<()>>,
    worker_threads_count: usize,
    shared: Option<Arc<PoolShared>>,
    tls: Box<RustTls>,
}

impl Drop for RustThreadPool {
    fn drop(&mut self) {
        if self.shared.is_none() {
            return;
        }

        opj_thread_pool_wait_completion(Some(self), 0);

        let Some(shared) = self.shared.as_ref() else {
            return;
        };
        let mut state = lock_ignore_poison(&shared.mutex);
        state.state = WorkerThreadState::Stop;
        shared.job_available.notify_all();
        shared.job_progress.notify_all();
        drop(state);

        for handle in self.worker_threads.drain(..) {
            let _ = handle.join();
        }
    }
}

/// Original C function: `opj_tls_new` (openjpeg/src/lib/openjp2/thread.c:509).
pub fn opj_tls_new(_unnamed: ()) -> Box<RustTls> {
    Box::new(RustTls { t1: None })
}

/// Original C function: `opj_tls_get` (openjpeg/src/lib/openjp2/thread.c:529).
pub fn opj_tls_get(tls: &mut RustTls, key: i32) -> Option<&mut t1::T1> {
    if key == 0 {
        tls.t1.as_deref_mut()
    } else {
        None
    }
}

/// Original C function: `opj_tls_set` (openjpeg/src/lib/openjp2/thread.c:540).
pub fn opj_tls_set(tls: &mut RustTls, key: i32, value: Box<t1::T1>) -> Result<(), ThreadError> {
    if key == 0 {
        tls.t1 = Some(value);
        Ok(())
    } else {
        Err(ThreadError::InvalidTlsKey)
    }
}

/// Original C function: `opj_thread_pool_create` (openjpeg/src/lib/openjp2/thread.c:625).
pub fn opj_thread_pool_create(num_threads: usize) -> Result<Box<RustThreadPool>, ThreadError> {
    let mut tp = Box::new(RustThreadPool {
        worker_threads: Vec::new(),
        worker_threads_count: 0,
        shared: None,
        tls: opj_tls_new(()),
    });

    if num_threads == 0 {
        return Ok(tp);
    }

    opj_thread_pool_setup(&mut tp, num_threads)?;
    Ok(tp)
}

/// Execute a submitted job with the same unwind handling on the calling
/// thread and pool workers. Never reuse workspace left by a failed job.
fn run_job(job: WorkerThreadJob, tls: &mut Box<RustTls>) -> Result<(), ThreadError> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // SAFETY: the submitter provides the matching callback and payload,
        // keeping all referenced buffers alive until completion.
        unsafe { (job.job_fn)(job.payload, tls) }
    }));
    if result.is_err() {
        *tls = opj_tls_new(());
        return Err(ThreadError::JobPanicked);
    }
    Ok(())
}

/// Original C function: `opj_worker_thread_function` (openjpeg/src/lib/openjp2/thread.c:656).
fn opj_worker_thread_function(shared: Arc<PoolShared>, worker_threads_count: usize) {
    let mut tls = opj_tls_new(());
    let mut job_finished = false;
    let mut marked_as_waiting = false;

    while let Some(job) = opj_thread_pool_get_next_job(
        &shared,
        worker_threads_count,
        &mut marked_as_waiting,
        job_finished,
    ) {
        if run_job(job, &mut tls).is_err() {
            lock_ignore_poison(&shared.mutex).job_panicked = true;
        }
        job_finished = true;
    }
}

/// Original C function: `opj_thread_pool_setup` (openjpeg/src/lib/openjp2/thread.c:684).
///
/// # Invariants
///
/// `tp_ref` must not be moved while worker threads are being spawned, because
/// worker records store a raw pointer back to the pool.
pub fn opj_thread_pool_setup(
    tp_ref: &mut RustThreadPool,
    num_threads: usize,
) -> Result<(), ThreadError> {
    if num_threads == 0 || tp_ref.shared.is_some() {
        return Err(ThreadError::InvalidThreadCount);
    }

    tp_ref.shared = Some(Arc::new(PoolShared {
        mutex: Mutex::new(PoolState {
            state: WorkerThreadState::Ok,
            job_queue: VecDeque::new(),
            pending_jobs_count: 0,
            waiting_worker_thread_count: 0,
            signaling_threshold: 0,
            job_panicked: false,
        }),
        job_available: Condvar::new(),
        job_progress: Condvar::new(),
    }));

    let shared_arc = match tp_ref.shared.as_ref() {
        Some(shared) => Arc::clone(shared),
        None => return Err(ThreadError::NullThreadPool),
    };
    for i in 0..num_threads {
        let shared = Arc::clone(&shared_arc);
        let handle = std::thread::Builder::new()
            .spawn(move || opj_worker_thread_function(shared, num_threads))
            .map_err(|_| {
                tp_ref.worker_threads_count = i;
                ThreadError::ThreadSpawnFailed
            })?;
        tp_ref.worker_threads.push(handle);
    }
    tp_ref.worker_threads_count = num_threads;

    let shared = &shared_arc;
    let mut state = lock_ignore_poison(&shared.mutex);
    while state.waiting_worker_thread_count < tp_ref.worker_threads_count {
        state = wait_ignore_poison(&shared.job_progress, state);
        if state.state == WorkerThreadState::Error {
            return Err(ThreadError::WorkerStartupFailed);
        }
    }
    Ok(())
}

/// Original C function: `opj_thread_pool_get_next_job` (openjpeg/src/lib/openjp2/thread.c:757).
///
/// # Invariants
///
fn opj_thread_pool_get_next_job(
    shared: &PoolShared,
    worker_threads_count: usize,
    marked_as_waiting: &mut bool,
    signal_job_finished: bool,
) -> Option<WorkerThreadJob> {
    let mut signal_job_finished = signal_job_finished;

    loop {
        let mut state = lock_ignore_poison(&shared.mutex);

        if signal_job_finished {
            signal_job_finished = false;
            state.pending_jobs_count -= 1;
            if state.pending_jobs_count <= state.signaling_threshold {
                shared.job_progress.notify_all();
            }
        }

        if state.state == WorkerThreadState::Stop {
            return None;
        }

        if let Some(job) = state.job_queue.pop_front() {
            return Some(job);
        }

        if !*marked_as_waiting {
            *marked_as_waiting = true;
            state.waiting_worker_thread_count += 1;
            debug_assert!(state.waiting_worker_thread_count <= worker_threads_count);
        }

        // Announce the increased idle-worker count to `setup`.
        shared.job_progress.notify_all();

        while state.state != WorkerThreadState::Stop && state.job_queue.is_empty() {
            state = wait_ignore_poison(&shared.job_available, state);
        }

        if *marked_as_waiting {
            *marked_as_waiting = false;
            state.waiting_worker_thread_count -= 1;
        }
    }
}

/// Original C function: `opj_thread_pool_submit_job` (openjpeg/src/lib/openjp2/thread.c:827).
pub fn opj_thread_pool_submit_job(
    tp: Option<&mut RustThreadPool>,
    job_fn: OpjJobFn,
    payload: ThreadJobPayload,
) -> Result<(), ThreadError> {
    let tp = tp.ok_or(ThreadError::NullThreadPool)?;

    let job = WorkerThreadJob { job_fn, payload };
    let Some(shared) = tp.shared.as_ref() else {
        return run_job(job, &mut tp.tls);
    };
    let mut state = lock_ignore_poison(&shared.mutex);

    state.signaling_threshold = tp
        .worker_threads_count
        .saturating_mul(100)
        .min(i32::MAX as usize) as i32;
    while state.pending_jobs_count > state.signaling_threshold {
        state = wait_ignore_poison(&shared.job_progress, state);
    }

    state.job_queue.push_back(job);
    state.pending_jobs_count += 1;
    shared.job_available.notify_one();
    Ok(())
}

/// Original C function: `opj_thread_pool_wait_completion` (openjpeg/src/lib/openjp2/thread.c:894).
pub fn opj_thread_pool_wait_completion(tp: Option<&RustThreadPool>, max_remaining_jobs: i32) {
    let Some(tp) = tp else {
        return;
    };
    let Some(shared) = tp.shared.as_ref() else {
        return;
    };

    let max_remaining_jobs = max_remaining_jobs.max(0);
    let mut state = lock_ignore_poison(&shared.mutex);
    state.signaling_threshold = max_remaining_jobs;
    while state.pending_jobs_count > max_remaining_jobs {
        state = wait_ignore_poison(&shared.job_progress, state);
    }
}

/// Returns whether any job panicked on a worker thread since the last call,
/// and clears the flag. Callers use this after `opj_thread_pool_wait_completion`
/// to turn a caught worker panic into a decode/encode error.
pub fn opj_thread_pool_take_job_panicked(tp: Option<&RustThreadPool>) -> bool {
    let Some(shared) = tp.and_then(|tp| tp.shared.as_ref()) else {
        return false;
    };
    let mut state = lock_ignore_poison(&shared.mutex);
    core::mem::take(&mut state.job_panicked)
}

/// Original C function: `opj_thread_pool_get_thread_count` (openjpeg/src/lib/openjp2/thread.c:914).
pub fn opj_thread_pool_get_thread_count(tp: Option<&RustThreadPool>) -> usize {
    tp.map_or(0, |tp| tp.worker_threads_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    unsafe fn test_job(payload: ThreadJobPayload, _tls: &mut RustTls) {
        let ThreadJobPayload::Test(counter, should_panic) = payload else {
            unreachable!()
        };
        if should_panic {
            panic!("intentional test panic");
        }
        counter.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn pool_runs_all_jobs() {
        for threads in [0usize, 1, 3] {
            let mut tp = opj_thread_pool_create(threads).unwrap();
            let counter = Arc::new(AtomicUsize::new(0));
            for _ in 0..16 {
                opj_thread_pool_submit_job(
                    Some(&mut tp),
                    test_job,
                    ThreadJobPayload::Test(Arc::clone(&counter), false),
                )
                .unwrap();
            }
            opj_thread_pool_wait_completion(Some(&tp), 0);
            assert_eq!(counter.load(Ordering::SeqCst), 16);
            assert!(!opj_thread_pool_take_job_panicked(Some(&tp)));
        }
    }

    #[test]
    fn inline_job_panic_returns_error_and_pool_recovers() {
        let mut tp = opj_thread_pool_create(0).unwrap();
        let counter = Arc::new(AtomicUsize::new(0));
        let mut submit = |panic| {
            opj_thread_pool_submit_job(
                Some(&mut tp),
                test_job,
                ThreadJobPayload::Test(Arc::clone(&counter), panic),
            )
        };
        assert_eq!(submit(true), Err(ThreadError::JobPanicked));
        assert_eq!(submit(false), Ok(()));
        assert_eq!(counter.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn worker_panic_does_not_deadlock() {
        let mut tp = opj_thread_pool_create(2).unwrap();
        let counter = Arc::new(AtomicUsize::new(0));
        for i in 0..20 {
            opj_thread_pool_submit_job(
                Some(&mut tp),
                test_job,
                ThreadJobPayload::Test(Arc::clone(&counter), i % 5 == 0),
            )
            .unwrap();
        }
        // Must return (previously a panicking job left pending_jobs_count > 0).
        opj_thread_pool_wait_completion(Some(&tp), 0);
        assert_eq!(counter.load(Ordering::SeqCst), 16);
        assert!(opj_thread_pool_take_job_panicked(Some(&tp)));
        assert!(!opj_thread_pool_take_job_panicked(Some(&tp)));
        drop(tp); // joins workers without hanging
    }

    #[test]
    fn setup_rejects_zero_threads() {
        let mut tp = opj_thread_pool_create(0).unwrap();
        assert_eq!(
            opj_thread_pool_setup(&mut tp, 0),
            Err(ThreadError::InvalidThreadCount)
        );
    }
}
