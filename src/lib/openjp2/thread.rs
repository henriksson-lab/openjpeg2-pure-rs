use super::*;
use std::cell::UnsafeCell;
use std::collections::VecDeque;
use std::mem;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;

// Translation scaffold for OpenJPEG core module `thread`.

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_mutex_t {
    /// C type: `CRITICAL_SECTION`
    pub cs: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_cond_waiter_list_t {
    /// C type: `HANDLE`
    pub h_event: OpjStubField,
    /// C type: `struct opj_cond_waiter_list_t *`
    pub next: *mut core::ffi::c_void,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_cond_t {
    /// C type: `opj_mutex_t *`
    pub internal_mutex: *mut core::ffi::c_void,
    /// C type: `opj_cond_waiter_list_t *`
    pub waiter_list: *mut core::ffi::c_void,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_thread_t {
    /// C type: `opj_thread_fn`
    pub thread_fn: OpjStubField,
    /// C type: `void *`
    pub user_data: *mut core::ffi::c_void,
    /// C type: `HANDLE`
    pub h_thread: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_mutex_t_line_309 {
    /// C type: `pthread_mutex_t`
    pub mutex: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_cond_t_line_344 {
    /// C type: `pthread_cond_t`
    pub cond: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_thread_t_line_383 {
    /// C type: `opj_thread_fn`
    pub thread_fn: OpjStubField,
    /// C type: `void *`
    pub user_data: *mut core::ffi::c_void,
    /// C type: `pthread_t`
    pub thread: OpjStubField,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_tls_t {
    /// C type: `opj_tls_key_val_t *`
    pub key_val: *mut core::ffi::c_void,
    /// C type: `int`
    pub key_val_count: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_job_list_t {
    /// C type: `opj_worker_thread_job_t *`
    pub job: *mut core::ffi::c_void,
    /// C type: `struct opj_job_list_t *`
    pub next: *mut core::ffi::c_void,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_worker_thread_list_t {
    /// C type: `opj_worker_thread_t *`
    pub worker_thread: *mut core::ffi::c_void,
    /// C type: `struct opj_worker_thread_list_t *`
    pub next: *mut core::ffi::c_void,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct opj_thread_pool_t {
    /// C type: `opj_worker_thread_t *`
    pub worker_threads: *mut core::ffi::c_void,
    /// C type: `int`
    pub worker_threads_count: i32,
    /// C type: `opj_cond_t *`
    pub cond: *mut core::ffi::c_void,
    /// C type: `opj_mutex_t *`
    pub mutex: *mut core::ffi::c_void,
    /// C type: `opj_worker_thread_state`
    pub state: OpjStubField,
    /// C type: `opj_job_list_t *`
    pub job_queue: *mut core::ffi::c_void,
    /// C type: `int`
    pub pending_jobs_count: i32,
    /// C type: `opj_worker_thread_list_t *`
    pub waiting_worker_thread_list: *mut core::ffi::c_void,
    /// C type: `int`
    pub waiting_worker_thread_count: i32,
    /// C type: `opj_tls_t *`
    pub tls: *mut core::ffi::c_void,
    /// C type: `int`
    pub signaling_threshold: i32,
}

type OpjThreadFn = unsafe fn(OpjStubField);
type OpjJobFn = unsafe fn(OpjStubField, OpjStubField);
type OpjTlsFreeFunc = unsafe fn(OpjStubField);

struct RustMutex {
    mutex: *mut Mutex<()>,
    guard: UnsafeCell<Option<MutexGuard<'static, ()>>>,
}

unsafe impl Send for RustMutex {}
unsafe impl Sync for RustMutex {}

struct RustCond {
    cond: Condvar,
}

struct RustThread {
    thread_fn: OpjStubField,
    user_data: OpjStubField,
    handle: Option<JoinHandle<()>>,
}

struct TlsKeyVal {
    key: i32,
    value: OpjStubField,
    opj_free_func: OpjStubField,
}

struct RustTls {
    key_val: Vec<TlsKeyVal>,
}

struct WorkerThreadJob {
    job_fn: OpjStubField,
    user_data: OpjStubField,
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
    waiting_worker_thread_count: i32,
    signaling_threshold: i32,
}

struct PoolShared {
    mutex: Mutex<PoolState>,
    cond: Condvar,
}

struct WorkerThread {
    tp: OpjStubField,
    thread: OpjStubField,
    marked_as_waiting: bool,
}

struct RustThreadPool {
    worker_threads: Vec<Box<WorkerThread>>,
    worker_threads_count: i32,
    shared: Option<Arc<PoolShared>>,
    tls: OpjStubField,
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:69).
pub unsafe fn opj_mutex_create(_unnamed: ()) -> OpjStubField {
    let mutex = Box::into_raw(Box::new(Mutex::new(())));
    Box::into_raw(Box::new(RustMutex {
        mutex,
        guard: UnsafeCell::new(None),
    })) as OpjStubField
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:79).
pub unsafe fn opj_mutex_lock(mutex: OpjStubField) {
    if mutex == 0 {
        return;
    }
    let mutex = &*(mutex as *mut RustMutex);
    let guard = (*mutex.mutex).lock().unwrap();
    *mutex.guard.get() = Some(mem::transmute::<MutexGuard<'_, ()>, MutexGuard<'static, ()>>(guard));
}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:84).
pub unsafe fn opj_mutex_unlock(mutex: OpjStubField) {
    if mutex == 0 {
        return;
    }
    let mutex = &*(mutex as *mut RustMutex);
    (*mutex.guard.get()).take();
}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:89).
pub unsafe fn opj_mutex_destroy(mutex: OpjStubField) {
    if mutex == 0 {
        return;
    }
    let mutex = Box::from_raw(mutex as *mut RustMutex);
    (*mutex.guard.get()).take();
    drop(Box::from_raw(mutex.mutex));
}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:113).
pub unsafe fn opj_cond_create(_unnamed: ()) -> OpjStubField {
    Box::into_raw(Box::new(RustCond {
        cond: Condvar::new(),
    })) as OpjStubField
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:153).
pub unsafe fn opj_cond_wait(cond: OpjStubField, mutex: OpjStubField) {
    if cond == 0 || mutex == 0 {
        return;
    }
    let cond = &*(cond as *mut RustCond);
    let mutex = &*(mutex as *mut RustMutex);
    let guard = (*mutex.guard.get())
        .take()
        .expect("opj_cond_wait with unlocked mutex");
    let guard = cond.cond.wait(guard).unwrap();
    *mutex.guard.get() = Some(guard);
}

/// Original C function: `opj_cond_signal` (openjpeg/src/lib/openjp2/thread.c:191).
pub unsafe fn opj_cond_signal(cond: OpjStubField) {
    if cond == 0 {
        return;
    }
    (*(cond as *mut RustCond)).cond.notify_one();
}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:208).
pub unsafe fn opj_cond_destroy(cond: OpjStubField) {
    if cond == 0 {
        return;
    }
    drop(Box::from_raw(cond as *mut RustCond));
}

/// Original C function: `opj_thread_callback_adapter` (openjpeg/src/lib/openjp2/thread.c:224).
pub unsafe fn opj_thread_callback_adapter(info: OpjStubField) -> u32 {
    let thread = &*(info as *mut RustThread);
    let thread_fn: OpjThreadFn = mem::transmute(thread.thread_fn);
    thread_fn(thread.user_data);
    0
}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:254).
pub unsafe fn opj_thread_create(thread_fn: OpjStubField, user_data: OpjStubField) -> OpjStubField {
    assert!(thread_fn != 0);

    let thread = Box::new(RustThread {
        thread_fn,
        user_data,
        handle: None,
    });
    let thread_ptr = Box::into_raw(thread);
    let info = thread_ptr as OpjStubField;
    match std::thread::Builder::new().spawn(move || unsafe {
        opj_thread_callback_adapter(info);
    }) {
        Ok(handle) => {
            (*thread_ptr).handle = Some(handle);
            thread_ptr as OpjStubField
        }
        Err(_) => {
            drop(Box::from_raw(thread_ptr));
            0
        }
    }
}

/// Original C function: `opj_thread_join` (openjpeg/src/lib/openjp2/thread.c:277).
pub unsafe fn opj_thread_join(thread: OpjStubField) {
    if thread == 0 {
        return;
    }
    let mut thread = Box::from_raw(thread as *mut RustThread);
    if let Some(handle) = thread.handle.take() {
        let _ = handle.join();
    }
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:313).
pub unsafe fn opj_mutex_create_line_313(unnamed: ()) -> OpjStubField {
    opj_mutex_create(unnamed)
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:325).
pub unsafe fn opj_mutex_lock_line_325(mutex: OpjStubField) {
    opj_mutex_lock(mutex);
}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:330).
pub unsafe fn opj_mutex_unlock_line_330(mutex: OpjStubField) {
    opj_mutex_unlock(mutex);
}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:335).
pub unsafe fn opj_mutex_destroy_line_335(mutex: OpjStubField) {
    opj_mutex_destroy(mutex);
}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:348).
pub unsafe fn opj_cond_create_line_348(unnamed: ()) -> OpjStubField {
    opj_cond_create(unnamed)
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:361).
pub unsafe fn opj_cond_wait_line_361(cond: OpjStubField, mutex: OpjStubField) {
    opj_cond_wait(cond, mutex);
}

/// Original C function: `opj_cond_signal` (openjpeg/src/lib/openjp2/thread.c:366).
pub unsafe fn opj_cond_signal_line_366(cond: OpjStubField) {
    opj_cond_signal(cond);
}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:373).
pub unsafe fn opj_cond_destroy_line_373(cond: OpjStubField) {
    opj_cond_destroy(cond);
}

/// Original C function: `opj_thread_callback_adapter` (openjpeg/src/lib/openjp2/thread.c:389).
pub unsafe fn opj_thread_callback_adapter_line_389(info: OpjStubField) {
    let thread = &*(info as *mut RustThread);
    let thread_fn: OpjThreadFn = mem::transmute(thread.thread_fn);
    thread_fn(thread.user_data);
}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:396).
pub unsafe fn opj_thread_create_line_396(
    thread_fn: OpjStubField,
    user_data: OpjStubField,
) -> OpjStubField {
    opj_thread_create(thread_fn, user_data)
}

/// Original C function: `opj_thread_join` (openjpeg/src/lib/openjp2/thread.c:420).
pub unsafe fn opj_thread_join_line_420(thread: OpjStubField) {
    opj_thread_join(thread);
}

/// Original C function: `opj_mutex_create` (openjpeg/src/lib/openjp2/thread.c:443).
pub unsafe fn opj_mutex_create_line_443(_unnamed: ()) -> OpjStubField {
    0
}

/// Original C function: `opj_mutex_lock` (openjpeg/src/lib/openjp2/thread.c:448).
pub unsafe fn opj_mutex_lock_line_448(_mutex: OpjStubField) {}

/// Original C function: `opj_mutex_unlock` (openjpeg/src/lib/openjp2/thread.c:453).
pub unsafe fn opj_mutex_unlock_line_453(_mutex: OpjStubField) {}

/// Original C function: `opj_mutex_destroy` (openjpeg/src/lib/openjp2/thread.c:458).
pub unsafe fn opj_mutex_destroy_line_458(_mutex: OpjStubField) {}

/// Original C function: `opj_cond_create` (openjpeg/src/lib/openjp2/thread.c:463).
pub unsafe fn opj_cond_create_line_463(_unnamed: ()) -> OpjStubField {
    0
}

/// Original C function: `opj_cond_wait` (openjpeg/src/lib/openjp2/thread.c:468).
pub unsafe fn opj_cond_wait_line_468(_cond: OpjStubField, _mutex: OpjStubField) {}

/// Original C function: `opj_cond_signal` (openjpeg/src/lib/openjp2/thread.c:474).
pub unsafe fn opj_cond_signal_line_474(_cond: OpjStubField) {}

/// Original C function: `opj_cond_destroy` (openjpeg/src/lib/openjp2/thread.c:479).
pub unsafe fn opj_cond_destroy_line_479(_cond: OpjStubField) {}

/// Original C function: `opj_thread_create` (openjpeg/src/lib/openjp2/thread.c:484).
pub unsafe fn opj_thread_create_line_484(
    _thread_fn: OpjStubField,
    _user_data: OpjStubField,
) -> OpjStubField {
    0
}

/// Original C function: `opj_thread_join` (openjpeg/src/lib/openjp2/thread.c:491).
pub unsafe fn opj_thread_join_line_491(_thread: OpjStubField) {}

/// Original C function: `opj_tls_new` (openjpeg/src/lib/openjp2/thread.c:509).
pub unsafe fn opj_tls_new(_unnamed: ()) -> OpjStubField {
    Box::into_raw(Box::new(RustTls {
        key_val: Vec::new(),
    })) as OpjStubField
}

/// Original C function: `opj_tls_destroy` (openjpeg/src/lib/openjp2/thread.c:514).
pub unsafe fn opj_tls_destroy(tls: OpjStubField) {
    if tls == 0 {
        return;
    }
    let mut tls = Box::from_raw(tls as *mut RustTls);
    for key_val in tls.key_val.drain(..) {
        if key_val.opj_free_func != 0 {
            let opj_free_func: OpjTlsFreeFunc = mem::transmute(key_val.opj_free_func);
            opj_free_func(key_val.value);
        }
    }
}

/// Original C function: `opj_tls_get` (openjpeg/src/lib/openjp2/thread.c:529).
pub unsafe fn opj_tls_get(tls: OpjStubField, key: i32) -> OpjStubField {
    if tls == 0 {
        return 0;
    }
    let tls = &*(tls as *mut RustTls);
    for key_val in &tls.key_val {
        if key_val.key == key {
            return key_val.value;
        }
    }
    0
}

/// Original C function: `opj_tls_set` (openjpeg/src/lib/openjp2/thread.c:540).
pub unsafe fn opj_tls_set(
    tls: OpjStubField,
    key: i32,
    value: OpjStubField,
    opj_free_func: OpjStubField,
) -> i32 {
    if tls == 0 {
        return 0;
    }
    let tls = &mut *(tls as *mut RustTls);
    if tls.key_val.len() == i32::MAX as usize {
        return 0;
    }
    for key_val in &mut tls.key_val {
        if key_val.key == key {
            if key_val.opj_free_func != 0 {
                let old_free_func: OpjTlsFreeFunc = mem::transmute(key_val.opj_free_func);
                old_free_func(key_val.value);
            }
            key_val.value = value;
            key_val.opj_free_func = opj_free_func;
            return 1;
        }
    }
    tls.key_val.push(TlsKeyVal {
        key,
        value,
        opj_free_func,
    });
    1
}

/// Original C function: `opj_thread_pool_create` (openjpeg/src/lib/openjp2/thread.c:625).
pub unsafe fn opj_thread_pool_create(num_threads: i32) -> OpjStubField {
    let tp = Box::new(RustThreadPool {
        worker_threads: Vec::new(),
        worker_threads_count: 0,
        shared: None,
        tls: 0,
    });
    let tp = Box::into_raw(tp);

    if num_threads <= 0 {
        (*tp).tls = opj_tls_new(());
        if (*tp).tls == 0 {
            drop(Box::from_raw(tp));
            return 0;
        }
        return tp as OpjStubField;
    }

    if opj_thread_pool_setup(tp as OpjStubField, num_threads) == 0 {
        opj_thread_pool_destroy(tp as OpjStubField);
        return 0;
    }
    tp as OpjStubField
}

/// Original C function: `opj_worker_thread_function` (openjpeg/src/lib/openjp2/thread.c:656).
pub unsafe fn opj_worker_thread_function(user_data: OpjStubField) {
    let worker_thread = user_data;
    let tp = (*(worker_thread as *mut WorkerThread)).tp;
    let tls = opj_tls_new(());
    let mut job_finished = 0;

    loop {
        let job = opj_thread_pool_get_next_job(tp, worker_thread, job_finished);
        if job == 0 {
            break;
        }

        let job = Box::from_raw(job as *mut WorkerThreadJob);
        if job.job_fn != 0 {
            let job_fn: OpjJobFn = mem::transmute(job.job_fn);
            job_fn(job.user_data, tls);
        }
        job_finished = 1;
    }

    opj_tls_destroy(tls);
}

/// Original C function: `opj_thread_pool_setup` (openjpeg/src/lib/openjp2/thread.c:684).
pub unsafe fn opj_thread_pool_setup(tp: OpjStubField, num_threads: i32) -> i32 {
    assert!(num_threads > 0);
    if tp == 0 {
        return 0;
    }

    let tp_ref = &mut *(tp as *mut RustThreadPool);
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
            thread: 0,
            marked_as_waiting: false,
        });
        let worker_thread_ptr = (&mut *worker_thread) as *mut WorkerThread as OpjStubField;
        let thread = opj_thread_create(
            opj_worker_thread_function as OpjStubField,
            worker_thread_ptr,
        );
        if thread == 0 {
            tp_ref.worker_threads_count = i;
            return 0;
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
            return 0;
        }
    }
    1
}

/// Original C function: `opj_thread_pool_get_next_job` (openjpeg/src/lib/openjp2/thread.c:757).
pub unsafe fn opj_thread_pool_get_next_job(
    tp: OpjStubField,
    worker_thread: OpjStubField,
    signal_job_finished: i32,
) -> OpjStubField {
    if tp == 0 {
        return 0;
    }
    let tp = &*(tp as *mut RustThreadPool);
    let Some(shared) = tp.shared.as_ref() else {
        return 0;
    };
    let mut signal_job_finished = signal_job_finished != 0;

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
            return 0;
        }

        if let Some(job) = state.job_queue.pop_front() {
            return Box::into_raw(Box::new(job)) as OpjStubField;
        }

        if worker_thread != 0 && !(*(worker_thread as *mut WorkerThread)).marked_as_waiting {
            (*(worker_thread as *mut WorkerThread)).marked_as_waiting = true;
            state.waiting_worker_thread_count += 1;
            assert!(state.waiting_worker_thread_count <= tp.worker_threads_count);
        }

        shared.cond.notify_one();

        while state.state != WorkerThreadState::Stop && state.job_queue.is_empty() {
            state = shared.cond.wait(state).unwrap();
        }

        if worker_thread != 0 && (*(worker_thread as *mut WorkerThread)).marked_as_waiting {
            (*(worker_thread as *mut WorkerThread)).marked_as_waiting = false;
            state.waiting_worker_thread_count -= 1;
        }
    }
}

/// Original C function: `opj_thread_pool_submit_job` (openjpeg/src/lib/openjp2/thread.c:827).
pub unsafe fn opj_thread_pool_submit_job(
    tp: OpjStubField,
    job_fn: OpjStubField,
    user_data: OpjStubField,
) -> i32 {
    if tp == 0 || job_fn == 0 {
        return 0;
    }
    let tp = &*(tp as *mut RustThreadPool);

    if tp.shared.is_none() {
        let job_fn: OpjJobFn = mem::transmute(job_fn);
        job_fn(user_data, tp.tls);
        return 1;
    }

    let shared = tp.shared.as_ref().unwrap();
    let mut state = shared.mutex.lock().unwrap();

    state.signaling_threshold = 100 * tp.worker_threads_count;
    while state.pending_jobs_count > state.signaling_threshold {
        state = shared.cond.wait(state).unwrap();
    }

    state
        .job_queue
        .push_back(WorkerThreadJob { job_fn, user_data });
    state.pending_jobs_count += 1;
    shared.cond.notify_one();
    1
}

/// Original C function: `opj_thread_pool_wait_completion` (openjpeg/src/lib/openjp2/thread.c:894).
pub unsafe fn opj_thread_pool_wait_completion(tp: OpjStubField, max_remaining_jobs: i32) {
    if tp == 0 {
        return;
    }
    let tp = &*(tp as *mut RustThreadPool);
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
pub unsafe fn opj_thread_pool_get_thread_count(tp: OpjStubField) -> i32 {
    if tp == 0 {
        return 0;
    }
    (*(tp as *mut RustThreadPool)).worker_threads_count
}

/// Original C function: `opj_thread_pool_destroy` (openjpeg/src/lib/openjp2/thread.c:919).
pub unsafe fn opj_thread_pool_destroy(tp: OpjStubField) {
    if tp == 0 {
        return;
    }
    let mut tp = Box::from_raw(tp as *mut RustThreadPool);

    let tp_ptr = (&mut *tp) as *mut RustThreadPool as OpjStubField;
    if tp.shared.is_some() {
        opj_thread_pool_wait_completion(tp_ptr, 0);

        let shared = tp.shared.as_ref().unwrap();
        let mut state = shared.mutex.lock().unwrap();
        state.state = WorkerThreadState::Stop;
        shared.cond.notify_all();
        drop(state);

        for worker_thread in &mut tp.worker_threads {
            opj_thread_join(worker_thread.thread);
            worker_thread.thread = 0;
        }
    }

    opj_tls_destroy(tp.tls);
}
