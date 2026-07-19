//! Thread pool and thread-local workspace for parallel tile/block processing.
//!
//! Translated from the OpenJPEG core module `thread`.

use super::{dwt, t1};
use std::collections::VecDeque;
use std::ptr::NonNull;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;

// Translation scaffold for OpenJPEG core module `thread`.

pub type OpjJobFn = unsafe fn(ThreadJobPayload, &mut RustTls);

/// Shared mutex used by translated worker jobs that update shared state.
pub type RustMutex = Mutex<()>;
pub type MutexHandle = Option<NonNull<RustMutex>>;

/// Locks the optional event-manager mutex, returning a guard held for the
/// caller's scope so event emission is serialized across worker threads. `None`
/// (no serialization required) yields no guard.
///
/// This encapsulates the single `NonNull::as_ref` dereference of the handle, so
/// callers need no `unsafe`.
pub fn lock_manager(handle: MutexHandle) -> Option<std::sync::MutexGuard<'static, ()>> {
    // Safety: a `Some` handle is always built via `NonNull::from(&mutex)` from a
    // live `RustMutex` created higher on the stack that outlives the returned
    // guard (the guard is dropped within the caller's emit scope).
    handle.map(|mutex| unsafe { mutex.as_ref() }.lock().unwrap())
}

/// Thread-local codec workspace reused by worker jobs.
pub struct RustTls {
    t1: Option<Box<t1::T1>>,
}

/// Errors returned by the Rust thread-pool compatibility layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreadError {
    InvalidTlsKey,
    NullThreadPool,
    ThreadSpawnFailed,
    WorkerStartupFailed,
}

/// Queued worker job with its payload.
struct WorkerThreadJob {
    job_fn: OpjJobFn,
    payload: ThreadJobPayload,
}

// Worker payloads contain transitional raw pointers into tile buffers owned by
// the caller. The translated callers submit disjoint code-block/transform jobs
// and wait for pool completion before those buffers can be dropped.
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

        let shared = self.shared.as_ref().unwrap();
        let mut state = shared.mutex.lock().unwrap();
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

    // `tp` is boxed and will not move while workers are spawned; the worker
    // records keep raw back-pointers to this allocation.
    opj_thread_pool_setup(&mut tp, num_threads)?;
    Ok(tp)
}

/// Original C function: `opj_worker_thread_function` (openjpeg/src/lib/openjp2/thread.c:656).
fn opj_worker_thread_function(shared: Arc<PoolShared>, worker_threads_count: usize) {
    let mut tls = opj_tls_new(());
    let mut job_finished = false;
    let mut marked_as_waiting = false;

    loop {
        let Some(job) = opj_thread_pool_get_next_job(
            &shared,
            worker_threads_count,
            &mut marked_as_waiting,
            job_finished,
        ) else {
            break;
        };
        unsafe {
            (job.job_fn)(job.payload, &mut tls);
        }
        job_finished = true;
    }
}

/// Original C function: `opj_thread_pool_setup` (openjpeg/src/lib/openjp2/thread.c:684).
///
/// # Safety
///
/// `tp_ref` must not be moved while worker threads are being spawned, because
/// worker records store a raw pointer back to the pool.
pub fn opj_thread_pool_setup(
    tp_ref: &mut RustThreadPool,
    num_threads: usize,
) -> Result<(), ThreadError> {
    assert!(num_threads > 0);

    tp_ref.shared = Some(Arc::new(PoolShared {
        mutex: Mutex::new(PoolState {
            state: WorkerThreadState::Ok,
            job_queue: VecDeque::new(),
            pending_jobs_count: 0,
            waiting_worker_thread_count: 0,
            signaling_threshold: 0,
        }),
        job_available: Condvar::new(),
        job_progress: Condvar::new(),
    }));

    for i in 0..num_threads {
        let shared = Arc::clone(tp_ref.shared.as_ref().unwrap());
        let handle = std::thread::Builder::new()
            .spawn(move || opj_worker_thread_function(shared, num_threads))
            .map_err(|_| {
                tp_ref.worker_threads_count = i;
                ThreadError::ThreadSpawnFailed
            })?;
        tp_ref.worker_threads.push(handle);
    }
    tp_ref.worker_threads_count = num_threads;

    let shared = tp_ref.shared.as_ref().unwrap();
    let mut state = shared.mutex.lock().unwrap();
    while state.waiting_worker_thread_count < tp_ref.worker_threads_count {
        state = shared.job_progress.wait(state).unwrap();
        if state.state == WorkerThreadState::Error {
            return Err(ThreadError::WorkerStartupFailed);
        }
    }
    Ok(())
}

/// Original C function: `opj_thread_pool_get_next_job` (openjpeg/src/lib/openjp2/thread.c:757).
///
/// # Safety
///
fn opj_thread_pool_get_next_job(
    shared: &PoolShared,
    worker_threads_count: usize,
    marked_as_waiting: &mut bool,
    signal_job_finished: bool,
) -> Option<WorkerThreadJob> {
    let mut signal_job_finished = signal_job_finished;

    loop {
        let mut state = shared.mutex.lock().unwrap();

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
            assert!(state.waiting_worker_thread_count <= worker_threads_count);
        }

        // Announce the increased idle-worker count to `setup`.
        shared.job_progress.notify_all();

        while state.state != WorkerThreadState::Stop && state.job_queue.is_empty() {
            state = shared.job_available.wait(state).unwrap();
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

    if tp.shared.is_none() {
        unsafe {
            // Safety: direct execution preserves the submitted job callback contract;
            // callers construct typed payloads for the matching translated T1/DWT job.
            job_fn(payload, &mut tp.tls);
        }
        return Ok(());
    }

    let shared = tp.shared.as_ref().unwrap();
    let mut state = shared.mutex.lock().unwrap();

    state.signaling_threshold = (100 * tp.worker_threads_count) as i32;
    while state.pending_jobs_count > state.signaling_threshold {
        state = shared.job_progress.wait(state).unwrap();
    }

    state
        .job_queue
        .push_back(WorkerThreadJob { job_fn, payload });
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
    let mut state = shared.mutex.lock().unwrap();
    state.signaling_threshold = max_remaining_jobs;
    while state.pending_jobs_count > max_remaining_jobs {
        state = shared.job_progress.wait(state).unwrap();
    }
}

/// Original C function: `opj_thread_pool_get_thread_count` (openjpeg/src/lib/openjp2/thread.c:914).
pub fn opj_thread_pool_get_thread_count(tp: Option<&RustThreadPool>) -> usize {
    tp.map_or(0, |tp| tp.worker_threads_count)
}
