use super::*;
use std::cell::UnsafeCell;
use std::collections::VecDeque;
use std::mem;
use std::ptr::NonNull;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

// Translation scaffold for OpenJPEG core module `thread`.

pub type OpjThreadFn = unsafe fn(*mut WorkerThread);
pub type OpjJobFn = unsafe fn(ThreadJobPayload, *mut RustTls);

pub struct RustMutex {
    mutex: *mut Mutex<()>,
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
    tls: *mut RustTls,
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:69).
pub unsafe fn opj_mutex_create(_unnamed: ()) -> MutexHandle {
    let mutex = Box::into_raw(Box::new(Mutex::new(())));
    NonNull::new(Box::into_raw(Box::new(RustMutex {
        mutex,
        guard: UnsafeCell::new(None),
    })))
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:79).
pub unsafe fn opj_mutex_lock(mutex: MutexHandle) {
    let Some(mutex) = mutex else {
        return;
    };
    let mutex = mutex.as_ref();
    let guard = (*mutex.mutex).lock().unwrap();
    *mutex.guard.get() = Some(mem::transmute::<MutexGuard<'_, ()>, MutexGuard<'static, ()>>(guard));
}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:84).
pub unsafe fn opj_mutex_unlock(mutex: MutexHandle) {
    let Some(mutex) = mutex else {
        return;
    };
    let mutex = mutex.as_ref();
    (*mutex.guard.get()).take();
}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:89).
pub unsafe fn opj_mutex_destroy(mutex: MutexHandle) {
    let Some(mutex) = mutex else {
        return;
    };
    let mutex = Box::from_raw(mutex.as_ptr());
    (*mutex.guard.get()).take();
    drop(Box::from_raw(mutex.mutex));
}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:113).
pub unsafe fn opj_cond_create(_unnamed: ()) -> CondHandle {
    NonNull::new(Box::into_raw(Box::new(RustCond {
        cond: Condvar::new(),
    })))
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:153).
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
pub unsafe fn opj_cond_signal(cond: CondHandle) {
    let Some(cond) = cond else {
        return;
    };
    cond.as_ref().cond.notify_one();
}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:208).
pub unsafe fn opj_cond_destroy(cond: CondHandle) {
    let Some(cond) = cond else {
        return;
    };
    drop(Box::from_raw(cond.as_ptr()));
}

/// Original C function: `opj_thread_callback_adapter` (openjpeg/src/lib/openjp2/thread.c:224).
pub unsafe fn opj_thread_callback_adapter(info: *mut RustThread) -> u32 {
    let thread = &*info;
    (thread.thread_fn)(thread.user_data);
    0
}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:254).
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
pub unsafe fn opj_thread_join(thread: *mut RustThread) {
    if thread.is_null() {
        return;
    }
    let mut thread = Box::from_raw(thread);
    if let Some(handle) = thread.handle.take() {
        let _ = handle.join();
    }
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:313).
pub unsafe fn opj_mutex_create_line_313(unnamed: ()) -> MutexHandle {
    opj_mutex_create(unnamed)
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:325).
pub unsafe fn opj_mutex_lock_line_325(mutex: MutexHandle) {
    opj_mutex_lock(mutex);
}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:330).
pub unsafe fn opj_mutex_unlock_line_330(mutex: MutexHandle) {
    opj_mutex_unlock(mutex);
}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:335).
pub unsafe fn opj_mutex_destroy_line_335(mutex: MutexHandle) {
    opj_mutex_destroy(mutex);
}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:348).
pub unsafe fn opj_cond_create_line_348(unnamed: ()) -> CondHandle {
    opj_cond_create(unnamed)
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:361).
pub unsafe fn opj_cond_wait_line_361(cond: CondHandle, mutex: MutexHandle) {
    opj_cond_wait(cond, mutex);
}

/// Original C function: `opj_cond_signal` (openjpeg/src/lib/openjp2/thread.c:366).
pub unsafe fn opj_cond_signal_line_366(cond: CondHandle) {
    opj_cond_signal(cond);
}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:373).
pub unsafe fn opj_cond_destroy_line_373(cond: CondHandle) {
    opj_cond_destroy(cond);
}

/// Original C function: `opj_thread_callback_adapter` (openjpeg/src/lib/openjp2/thread.c:389).
pub unsafe fn opj_thread_callback_adapter_line_389(info: *mut RustThread) {
    let thread = &*info;
    (thread.thread_fn)(thread.user_data);
}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:396).
pub unsafe fn opj_thread_create_line_396(
    thread_fn: OpjThreadFn,
    user_data: *mut WorkerThread,
) -> *mut RustThread {
    opj_thread_create(thread_fn, user_data)
}

/// Original C function: `opj_thread_join` (openjpeg/src/lib/openjp2/thread.c:420).
pub unsafe fn opj_thread_join_line_420(thread: *mut RustThread) {
    opj_thread_join(thread);
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:443).
pub unsafe fn opj_mutex_create_line_443(_unnamed: ()) -> MutexHandle {
    None
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:448).
pub unsafe fn opj_mutex_lock_line_448(_mutex: MutexHandle) {}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:453).
pub unsafe fn opj_mutex_unlock_line_453(_mutex: MutexHandle) {}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:458).
pub unsafe fn opj_mutex_destroy_line_458(_mutex: MutexHandle) {}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:463).
pub unsafe fn opj_cond_create_line_463(_unnamed: ()) -> CondHandle {
    None
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:468).
pub unsafe fn opj_cond_wait_line_468(_cond: CondHandle, _mutex: MutexHandle) {}

/// Original C function: `opj_cond_signal` (openjpeg/src/lib/openjp2/thread.c:474).
pub unsafe fn opj_cond_signal_line_474(_cond: CondHandle) {}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:479).
pub unsafe fn opj_cond_destroy_line_479(_cond: CondHandle) {}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:484).
pub unsafe fn opj_thread_create_line_484(
    _thread_fn: OpjThreadFn,
    _user_data: *mut WorkerThread,
) -> *mut RustThread {
    core::ptr::null_mut()
}

/// Original C function: `opj_thread_join` (openjpeg/src/lib/openjp2/thread.c:491).
pub unsafe fn opj_thread_join_line_491(_thread: *mut RustThread) {}

/// Original C function: `opj_tls_new` (openjpeg/src/lib/openjp2/thread.c:509).
pub unsafe fn opj_tls_new(_unnamed: ()) -> *mut RustTls {
    Box::into_raw(Box::new(RustTls { t1: None }))
}

/// Original C function: `opj_tls_destroy` (openjpeg/src/lib/openjp2/thread.c:514).
pub unsafe fn opj_tls_destroy(tls: *mut RustTls) {
    if tls.is_null() {
        return;
    }
    drop(Box::from_raw(tls));
}

/// Original C function: `opj_tls_get` (openjpeg/src/lib/openjp2/thread.c:529).
pub unsafe fn opj_tls_get(tls: *mut RustTls, key: i32) -> *mut t1::T1 {
    if tls.is_null() || key != 0 {
        return core::ptr::null_mut();
    }
    match (*tls).t1.as_deref_mut() {
        Some(t1) => t1 as *mut t1::T1,
        None => core::ptr::null_mut(),
    }
}

/// Original C function: `opj_tls_set` (openjpeg/src/lib/openjp2/thread.c:540).
pub unsafe fn opj_tls_set(tls: *mut RustTls, key: i32, value: Box<t1::T1>) -> bool {
    if tls.is_null() || key != 0 {
        return false;
    }
    let tls = &mut *tls;
    tls.t1 = Some(value);
    true
}

/// Original C function: `opj_thread_pool_create` (openjpeg/src/lib/openjp2/thread.c:625).
pub unsafe fn opj_thread_pool_create(num_threads: usize) -> *mut RustThreadPool {
    let tp = Box::new(RustThreadPool {
        worker_threads: Vec::new(),
        worker_threads_count: 0,
        shared: None,
        tls: core::ptr::null_mut(),
    });
    let tp = Box::into_raw(tp);

    if num_threads == 0 {
        (*tp).tls = opj_tls_new(());
        if (*tp).tls.is_null() {
            drop(Box::from_raw(tp));
            return core::ptr::null_mut();
        }
        return tp;
    }

    if !opj_thread_pool_setup(tp, num_threads) {
        opj_thread_pool_destroy(tp);
        return core::ptr::null_mut();
    }
    tp
}

/// Original C function: `opj_worker_thread_function` (openjpeg/src/lib/openjp2/thread.c:656).
pub unsafe fn opj_worker_thread_function(worker_thread: *mut WorkerThread) {
    let tp = (*worker_thread).tp;
    let tls = opj_tls_new(());
    let mut job_finished = false;

    loop {
        let Some(job) = opj_thread_pool_get_next_job(tp, worker_thread, job_finished) else {
            break;
        };
        (job.job_fn)(job.payload, tls);
        job_finished = true;
    }

    opj_tls_destroy(tls);
}

/// Original C function: `opj_thread_pool_setup` (openjpeg/src/lib/openjp2/thread.c:684).
pub unsafe fn opj_thread_pool_setup(tp: *mut RustThreadPool, num_threads: usize) -> bool {
    assert!(num_threads > 0);
    if tp.is_null() {
        return false;
    }

    let tp_ref = &mut *tp;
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
            return false;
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
            return false;
        }
    }
    true
}

/// Original C function: `opj_thread_pool_get_next_job` (openjpeg/src/lib/openjp2/thread.c:757).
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
pub unsafe fn opj_thread_pool_submit_job(
    tp: *mut RustThreadPool,
    job_fn: OpjJobFn,
    payload: ThreadJobPayload,
) -> bool {
    if tp.is_null() {
        return false;
    }
    let tp = &*tp;

    if tp.shared.is_none() {
        job_fn(payload, tp.tls);
        return true;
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
    true
}

/// Original C function: `opj_thread_pool_wait_completion` (openjpeg/src/lib/openjp2/thread.c:894).
pub unsafe fn opj_thread_pool_wait_completion(tp: *mut RustThreadPool, max_remaining_jobs: i32) {
    if tp.is_null() {
        return;
    }
    let tp = &*tp;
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
pub unsafe fn opj_thread_pool_get_thread_count(tp: *mut RustThreadPool) -> usize {
    if tp.is_null() {
        return 0;
    }
    (*tp).worker_threads_count
}

/// Original C function: `opj_thread_pool_destroy` (openjpeg/src/lib/openjp2/thread.c:919).
pub unsafe fn opj_thread_pool_destroy(tp: *mut RustThreadPool) {
    if tp.is_null() {
        return;
    }
    let mut tp = Box::from_raw(tp);

    let tp_ptr = (&mut *tp) as *mut RustThreadPool;
    if tp.shared.is_some() {
        opj_thread_pool_wait_completion(tp_ptr, 0);

        let shared = tp.shared.as_ref().unwrap();
        let mut state = shared.mutex.lock().unwrap();
        state.state = WorkerThreadState::Stop;
        shared.cond.notify_all();
        drop(state);

        for worker_thread in &mut tp.worker_threads {
            opj_thread_join(worker_thread.thread);
            worker_thread.thread = core::ptr::null_mut();
        }
    }

    opj_tls_destroy(tp.tls);
}
