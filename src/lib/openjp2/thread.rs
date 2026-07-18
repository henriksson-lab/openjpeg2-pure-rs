use super::{dwt, t1};
use std::cell::UnsafeCell;
use std::collections::VecDeque;
use std::mem;
use std::ptr::NonNull;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

// Translation scaffold for OpenJPEG core module `thread`.

pub type OpjThreadFn = unsafe fn(*mut WorkerThread);
pub type OpjJobFn = unsafe fn(ThreadJobPayload, &mut RustTls);

pub struct RustMutex {
    mutex: Mutex<()>,
    guard: UnsafeCell<Option<MutexGuard<'static, ()>>>,
}

unsafe impl Send for RustMutex {}
unsafe impl Sync for RustMutex {}

pub type MutexHandle = Option<NonNull<RustMutex>>;

pub struct RustCond {
    cond: Condvar,
}

pub type CondHandle = Option<NonNull<RustCond>>;

pub struct RustThread {
    thread_fn: OpjThreadFn,
    user_data: *mut WorkerThread,
    handle: Option<JoinHandle<()>>,
}

pub struct RustTls {
    t1: Option<Box<t1::T1>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreadError {
    InvalidTlsKey,
    NullThreadPool,
    ThreadSpawnFailed,
    WorkerStartupFailed,
}

struct WorkerThreadJob {
    job_fn: OpjJobFn,
    payload: ThreadJobPayload,
}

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WorkerThreadState {
    Ok,
    Stop,
    Error,
}

struct PoolState {
    state: WorkerThreadState,
    job_queue: VecDeque<WorkerThreadJob>,
    pending_jobs_count: i32,
    waiting_worker_thread_count: usize,
    signaling_threshold: i32,
}

struct PoolShared {
    mutex: Mutex<PoolState>,
    cond: Condvar,
}

pub struct WorkerThread {
    tp: *mut RustThreadPool,
    thread: *mut RustThread,
    marked_as_waiting: bool,
}

pub struct RustThreadPool {
    worker_threads: Vec<Box<WorkerThread>>,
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
        shared.cond.notify_all();
        drop(state);

        for worker_thread in &mut self.worker_threads {
            unsafe {
                // Worker thread handles are raw because each worker stores a
                // self-referential pointer passed to the OS thread callback.
                opj_thread_join(worker_thread.thread);
            }
            worker_thread.thread = core::ptr::null_mut();
        }
    }
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:69).
pub fn opj_mutex_create(_unnamed: ()) -> MutexHandle {
    NonNull::new(Box::into_raw(Box::new(RustMutex {
        mutex: Mutex::new(()),
        guard: UnsafeCell::new(None),
    })))
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:79).
///
/// # Safety
///
/// `mutex` must be a live handle returned by `opj_mutex_create`, and the caller
/// must not lock it recursively on the same thread. The guard is stored inside
/// the heap-allocated handle until `opj_mutex_unlock` or `opj_mutex_destroy`.
pub unsafe fn opj_mutex_lock(mutex: MutexHandle) {
    let Some(mutex) = mutex else {
        return;
    };
    let mutex = mutex.as_ref();
    let guard = mutex.mutex.lock().unwrap();
    *mutex.guard.get() = Some(mem::transmute::<MutexGuard<'_, ()>, MutexGuard<'static, ()>>(guard));
}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:84).
///
/// # Safety
///
/// `mutex` must be a live handle returned by `opj_mutex_create`.
pub unsafe fn opj_mutex_unlock(mutex: MutexHandle) {
    let Some(mutex) = mutex else {
        return;
    };
    let mutex = mutex.as_ref();
    (*mutex.guard.get()).take();
}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:89).
///
/// # Safety
///
/// `mutex` must either be `None` or a handle returned by `opj_mutex_create`
/// that has not already been destroyed.
pub unsafe fn opj_mutex_destroy(mutex: MutexHandle) {
    let Some(mutex) = mutex else {
        return;
    };
    let mutex = Box::from_raw(mutex.as_ptr());
    (*mutex.guard.get()).take();
}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:113).
pub fn opj_cond_create(_unnamed: ()) -> CondHandle {
    NonNull::new(Box::into_raw(Box::new(RustCond {
        cond: Condvar::new(),
    })))
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:153).
///
/// # Safety
///
/// `cond` and `mutex` must be live handles returned by their create functions,
/// and `mutex` must currently be locked through `opj_mutex_lock`.
pub unsafe fn opj_cond_wait(cond: CondHandle, mutex: MutexHandle) {
    let Some(cond) = cond else {
        return;
    };
    let Some(mutex) = mutex else {
        return;
    };
    let cond = cond.as_ref();
    let mutex = mutex.as_ref();
    let guard = (*mutex.guard.get())
        .take()
        .expect("opj_cond_wait with unlocked mutex");
    let guard = cond.cond.wait(guard).unwrap();
    *mutex.guard.get() = Some(guard);
}

/// Original C function: `opj_cond_signal` (openjpeg/src/lib/openjp2/thread.c:191).
///
/// # Safety
///
/// `cond` must be a live handle returned by `opj_cond_create`.
pub unsafe fn opj_cond_signal(cond: CondHandle) {
    let Some(cond) = cond else {
        return;
    };
    cond.as_ref().cond.notify_one();
}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:208).
///
/// # Safety
///
/// `cond` must either be `None` or a handle returned by `opj_cond_create` that
/// has not already been destroyed.
pub unsafe fn opj_cond_destroy(cond: CondHandle) {
    let Some(cond) = cond else {
        return;
    };
    drop(Box::from_raw(cond.as_ptr()));
}

/// Original C function: `opj_thread_callback_adapter` (openjpeg/src/lib/openjp2/thread.c:224).
///
/// # Safety
///
/// `info` must point to a live `RustThread` allocated by `opj_thread_create`.
/// The pointed thread record must outlive this callback, and its `user_data`
/// must satisfy the safety contract of the stored `thread_fn`.
pub unsafe fn opj_thread_callback_adapter(info: *mut RustThread) -> u32 {
    let thread = &*info;
    (thread.thread_fn)(thread.user_data);
    0
}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:254).
///
/// # Safety
///
/// `user_data` must remain valid until `opj_thread_join` completes. `thread_fn`
/// must be safe to execute on a spawned OS thread with that user data.
pub unsafe fn opj_thread_create(
    thread_fn: OpjThreadFn,
    user_data: *mut WorkerThread,
) -> *mut RustThread {
    let thread = Box::new(RustThread {
        thread_fn,
        user_data,
        handle: None,
    });
    let thread_ptr = Box::into_raw(thread);
    let info = thread_ptr as usize;
    match std::thread::Builder::new().spawn(move || unsafe {
        opj_thread_callback_adapter(info as *mut RustThread);
    }) {
        Ok(handle) => {
            (*thread_ptr).handle = Some(handle);
            thread_ptr
        }
        Err(_) => {
            drop(Box::from_raw(thread_ptr));
            core::ptr::null_mut()
        }
    }
}

/// Original C function: `opj_thread_join` (openjpeg/src/lib/openjp2/thread.c:277).
///
/// # Safety
///
/// `thread` must either be null or a pointer returned by `opj_thread_create`
/// that has not already been joined.
pub unsafe fn opj_thread_join(thread: *mut RustThread) {
    if thread.is_null() {
        return;
    }
    let mut thread = Box::from_raw(thread);
    if let Some(handle) = thread.handle.take() {
        let _ = handle.join();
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

    unsafe {
        // `tp` is boxed and will not move while workers are spawned; the worker
        // records keep raw back-pointers to this allocation.
        opj_thread_pool_setup(&mut tp, num_threads)?;
    }
    Ok(tp)
}

/// Original C function: `opj_worker_thread_function` (openjpeg/src/lib/openjp2/thread.c:656).
///
/// # Safety
///
/// `worker_thread` must point to a live worker owned by its `RustThreadPool`.
/// The owning pool must remain alive until this function exits.
pub unsafe fn opj_worker_thread_function(worker_thread: *mut WorkerThread) {
    let tp = (*worker_thread).tp;
    let mut tls = opj_tls_new(());
    let mut job_finished = false;

    loop {
        let Some(job) = opj_thread_pool_get_next_job(tp, worker_thread, job_finished) else {
            break;
        };
        (job.job_fn)(job.payload, &mut tls);
        job_finished = true;
    }
}

/// Original C function: `opj_thread_pool_setup` (openjpeg/src/lib/openjp2/thread.c:684).
///
/// # Safety
///
/// `tp_ref` must not be moved while worker threads are being spawned, because
/// worker records store a raw pointer back to the pool.
pub unsafe fn opj_thread_pool_setup(
    tp_ref: &mut RustThreadPool,
    num_threads: usize,
) -> Result<(), ThreadError> {
    assert!(num_threads > 0);

    let tp = tp_ref as *mut RustThreadPool;
    tp_ref.shared = Some(Arc::new(PoolShared {
        mutex: Mutex::new(PoolState {
            state: WorkerThreadState::Ok,
            job_queue: VecDeque::new(),
            pending_jobs_count: 0,
            waiting_worker_thread_count: 0,
            signaling_threshold: 0,
        }),
        cond: Condvar::new(),
    }));

    for i in 0..num_threads {
        let mut worker_thread = Box::new(WorkerThread {
            tp,
            thread: core::ptr::null_mut(),
            marked_as_waiting: false,
        });
        let worker_thread_ptr = (&mut *worker_thread) as *mut WorkerThread;
        let thread = opj_thread_create(opj_worker_thread_function, worker_thread_ptr);
        if thread.is_null() {
            tp_ref.worker_threads_count = i;
            return Err(ThreadError::ThreadSpawnFailed);
        }
        worker_thread.thread = thread;
        tp_ref.worker_threads.push(worker_thread);
    }
    tp_ref.worker_threads_count = num_threads;

    let shared = tp_ref.shared.as_ref().unwrap();
    let mut state = shared.mutex.lock().unwrap();
    while state.waiting_worker_thread_count < tp_ref.worker_threads_count {
        state = shared.cond.wait(state).unwrap();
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
/// `tp` must be null or point to a live thread pool. `worker_thread` must be
/// null or point to a live worker owned by that pool.
unsafe fn opj_thread_pool_get_next_job(
    tp: *mut RustThreadPool,
    worker_thread: *mut WorkerThread,
    signal_job_finished: bool,
) -> Option<WorkerThreadJob> {
    if tp.is_null() {
        return None;
    }
    let tp = &*tp;
    let Some(shared) = tp.shared.as_ref() else {
        return None;
    };
    let mut signal_job_finished = signal_job_finished;

    loop {
        let mut state = shared.mutex.lock().unwrap();

        if signal_job_finished {
            signal_job_finished = false;
            state.pending_jobs_count -= 1;
            if state.pending_jobs_count <= state.signaling_threshold {
                shared.cond.notify_one();
            }
        }

        if state.state == WorkerThreadState::Stop {
            return None;
        }

        if let Some(job) = state.job_queue.pop_front() {
            return Some(job);
        }

        if !worker_thread.is_null() && !(*worker_thread).marked_as_waiting {
            (*worker_thread).marked_as_waiting = true;
            state.waiting_worker_thread_count += 1;
            assert!(state.waiting_worker_thread_count <= tp.worker_threads_count);
        }

        shared.cond.notify_one();

        while state.state != WorkerThreadState::Stop && state.job_queue.is_empty() {
            state = shared.cond.wait(state).unwrap();
        }

        if !worker_thread.is_null() && (*worker_thread).marked_as_waiting {
            (*worker_thread).marked_as_waiting = false;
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
        state = shared.cond.wait(state).unwrap();
    }

    state
        .job_queue
        .push_back(WorkerThreadJob { job_fn, payload });
    state.pending_jobs_count += 1;
    shared.cond.notify_one();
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
        state = shared.cond.wait(state).unwrap();
    }
}

/// Original C function: `opj_thread_pool_get_thread_count` (openjpeg/src/lib/openjp2/thread.c:914).
pub fn opj_thread_pool_get_thread_count(tp: Option<&RustThreadPool>) -> usize {
    tp.map_or(0, |tp| tp.worker_threads_count)
}
