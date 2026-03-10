/// WCLANG Ultimate Runtime - Async & Reactive Module
/// Implements async/await, signals, effects, and structured concurrency

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, RwLock};
use std::task::{Context, Poll, Waker};
use std::collections::HashMap;

// ============================================================================
// Reactive Signals (Like SolidJS/Vue)
// ============================================================================

pub type SignalId = usize;
pub type EffectId = usize;

static SIGNAL_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);
static EFFECT_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

#[derive(Clone)]
pub struct Signal<T: Clone + Send + Sync + 'static> {
    id: SignalId,
    value: Arc<RwLock<T>>,
    subscribers: Arc<Mutex<Vec<EffectId>>>,
}

impl<T: Clone + Send + Sync + 'static> Signal<T> {
    pub fn new(initial: T) -> Self {
        Signal {
            id: SIGNAL_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst),
            value: Arc::new(RwLock::new(initial)),
            subscribers: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn get(&self) -> T {
        self.value.read().unwrap().clone()
    }

    pub fn set(&self, new_value: T) {
        *self.value.write().unwrap() = new_value;
        self.notify_subscribers();
    }

    pub fn update<F: FnOnce(&mut T)>(&self, f: F) {
        let mut value = self.value.write().unwrap();
        f(&mut *value);
        drop(value);
        self.notify_subscribers();
    }

    pub fn subscribe(&self, effect_id: EffectId) {
        self.subscribers.lock().unwrap().push(effect_id);
    }

    fn notify_subscribers(&self) {
        let subs = self.subscribers.lock().unwrap().clone();
        for effect_id in subs {
            EFFECT_RUNNER.with(|runner| {
                runner.run_effect(effect_id);
            });
        }
    }
}

// ============================================================================
// Effect System (Reactive side effects)
// ============================================================================

pub struct Effect {
    id: EffectId,
    callback: Box<dyn Fn() + Send + Sync>,
}

pub struct EffectRunner {
    effects: Mutex<HashMap<EffectId, Arc<Effect>>>,
}

impl EffectRunner {
    pub fn new() -> Self {
        EffectRunner {
            effects: Mutex::new(HashMap::new()),
        }
    }

    pub fn create_effect<F: Fn() + Send + Sync + 'static>(&self, f: F) -> EffectId {
        let id = EFFECT_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let effect = Arc::new(Effect {
            id,
            callback: Box::new(f),
        });
        self.effects.lock().unwrap().insert(id, effect.clone());
        // Run immediately
        (effect.callback)();
        id
    }

    pub fn run_effect(&self, id: EffectId) {
        if let Some(effect) = self.effects.lock().unwrap().get(&id) {
            (effect.callback)();
        }
    }

    pub fn dispose(&self, id: EffectId) {
        self.effects.lock().unwrap().remove(&id);
    }
}

thread_local! {
    static EFFECT_RUNNER: EffectRunner = EffectRunner::new();
}

// ============================================================================
// Structured Concurrency (Spawn/Join)
// ============================================================================

pub struct TaskHandle<T> {
    result: Arc<Mutex<Option<T>>>,
    waker: Arc<Mutex<Option<Waker>>>,
}

impl<T> TaskHandle<T> {
    pub fn new() -> Self {
        TaskHandle {
            result: Arc::new(Mutex::new(None)),
            waker: Arc::new(Mutex::new(None)),
        }
    }

    pub fn complete(&self, value: T) {
        *self.result.lock().unwrap() = Some(value);
        if let Some(waker) = self.waker.lock().unwrap().take() {
            waker.wake();
        }
    }
}

impl<T: Clone> Future for TaskHandle<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut result = self.result.lock().unwrap();
        if let Some(v) = result.take() {
            Poll::Ready(v)
        } else {
            *self.waker.lock().unwrap() = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

pub fn spawn<F, T>(f: F) -> TaskHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    let handle = TaskHandle::new();
    let result_ref = handle.result.clone();
    let waker_ref = handle.waker.clone();
    
    std::thread::spawn(move || {
        let value = f();
        *result_ref.lock().unwrap() = Some(value);
        if let Some(waker) = waker_ref.lock().unwrap().take() {
            waker.wake();
        }
    });
    
    handle
}

// ============================================================================
// Async/Await Runtime (Simple executor)
// ============================================================================

pub struct Runtime {
    // Simple single-threaded executor
}

impl Runtime {
    pub fn new() -> Self {
        Runtime {}
    }

    pub fn block_on<F: Future>(&self, future: F) -> F::Output {
        let waker = futures::task::noop_waker();
        let mut cx = Context::from_waker(&waker);
        let mut pinned = Box::pin(future);
        
        loop {
            match pinned.as_mut().poll(&mut cx) {
                Poll::Ready(result) => return result,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }
}

// ============================================================================
// C ABI Exports
// ============================================================================

#[no_mangle]
pub extern "C" fn wc_signal_create_int(initial: i64) -> *mut Signal<i64> {
    Box::into_raw(Box::new(Signal::new(initial)))
}

#[no_mangle]
pub extern "C" fn wc_signal_get_int(signal: *const Signal<i64>) -> i64 {
    unsafe { (*signal).get() }
}

#[no_mangle]
pub extern "C" fn wc_signal_set_int(signal: *const Signal<i64>, value: i64) {
    unsafe { (*signal).set(value) }
}

#[no_mangle]
pub extern "C" fn wc_effect_create(callback: extern "C" fn()) -> EffectId {
    EFFECT_RUNNER.with(|runner| {
        runner.create_effect(move || callback())
    })
}

#[no_mangle]
pub extern "C" fn wc_effect_dispose(id: EffectId) {
    EFFECT_RUNNER.with(|runner| {
        runner.dispose(id);
    });
}
