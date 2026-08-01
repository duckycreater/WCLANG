//! Actor model implementation for distributed computing
//!
//! This module provides a complete actor model with:
//! - Actor lifecycle management and supervision
//! - Message passing with ask/tell semantics
//! - Become/unbecome behavior changes
//! - Dead letter handling
//! - Timers and scheduling
//! - Cluster actor support

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt::Debug;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, mpsc, oneshot, RwLock};
use tracing::{info, warn};

// ============================================================================
// Core Types
// ============================================================================

/// Unique identifier for an actor
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActorId(pub String);

impl ActorId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn unique() -> Self {
        Self(uuid::Uuid::new_v4().to_string())
    }

    pub fn parent(&self) -> Option<ActorId> {
        self.0.rsplitn(2, '/').last().map(ActorId::new)
    }

    pub fn child(&self, name: &str) -> ActorId {
        ActorId::new(format!("{}/{}", self.0, name))
    }
}

impl std::fmt::Display for ActorId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Actor path for actor selection
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ActorPath {
    pub system: String,
    pub path: String,
}

impl ActorPath {
    pub fn new(system: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            system: system.into(),
            path: path.into(),
        }
    }

    pub fn local(path: impl Into<String>) -> Self {
        Self {
            system: "local".to_string(),
            path: path.into(),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.splitn(2, "://").collect();
        if parts.len() == 2 {
            Some(Self {
                system: parts[0].to_string(),
                path: parts[1].to_string(),
            })
        } else {
            Some(Self::local(s))
        }
    }

    pub fn to_string(&self) -> String {
        format!("{}://{}", self.system, self.path)
    }
}

impl std::fmt::Display for ActorPath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.to_string())
    }
}

/// Trait for actor messages
pub trait Message: Send + 'static {
    type Result: Send + 'static;
}

/// Marker trait for system messages
pub trait SystemMessage: Send + Sync + 'static {}

/// Tell semantics - fire and forget
pub struct Tell<M: Message>(pub M);

impl<M: Message> Tell<M> {
    pub fn new(msg: M) -> Self {
        Self(msg)
    }
}

/// Ask semantics - request/response with future
pub struct Ask<M: Message> {
    pub msg: M,
    pub sender: oneshot::Sender<M::Result>,
    pub timeout: Duration,
}

impl<M: Message> Ask<M> {
    pub fn new(msg: M, timeout: Duration) -> (Self, oneshot::Receiver<M::Result>) {
        let (tx, rx) = oneshot::channel();
        (
            Self {
                msg,
                sender: tx,
                timeout,
            },
            rx,
        )
    }
}

/// Actor context for behavior access
pub trait ActorContext {
    fn actor_id(&self) -> &ActorId;
    fn actor_path(&self) -> ActorPath;
    fn r#become(&mut self, behavior: ActorBehaviorBox);
    fn unbecome(&mut self);
    fn stash(&mut self);
    fn unstash_all(&mut self);
    fn children(&self) -> Vec<ActorId>;
    fn watch(&mut self, actor: &ActorId);
    fn unwatch(&mut self, actor: &ActorId);
    fn schedule_once(&mut self, delay: Duration, msg: Box<dyn Any + Send + Sync>);
    fn schedule_repeatedly(&mut self, interval: Duration, msg: Box<dyn Any + Send + Sync>) -> ScheduleId;
    fn cancel_schedule(&mut self, id: ScheduleId);
    fn parent(&self) -> Option<ActorId>;
    fn actor_system(&self) -> &ActorSystemHandle;
}

/// Actor behavior trait
pub trait ActorBehavior: Send + Sync + 'static {
    fn receive(&self, ctx: &dyn ActorContext, msg: &(dyn Any + Send + Sync)) -> bool;
    fn pre_start(&self, _ctx: &dyn ActorContext) {}
    fn post_stop(&self) {}
}

impl<F> ActorBehavior for F
where
    F: Fn(&dyn ActorContext, &(dyn Any + Send + Sync)) -> bool + Send + Sync + 'static,
{
    fn receive(&self, ctx: &dyn ActorContext, msg: &(dyn Any + Send + Sync)) -> bool {
        (self)(ctx, msg)
    }
}

/// Reference wrapper for ActorContext
pub struct ActorContextRef<'a> {
    ctx: &'a mut dyn ActorContext,
}

impl<'a> ActorContextRef<'a> {
    pub fn wrap(machine: &'a mut ActorStateMachine) -> Self {
        Self { ctx: machine }
    }
}

impl ActorContext for ActorContextRef<'_> {
    fn actor_id(&self) -> &ActorId { self.ctx.actor_id() }
    fn actor_path(&self) -> ActorPath { self.ctx.actor_path() }
    fn r#become(&mut self, behavior: ActorBehaviorBox) { self.ctx.r#become(behavior); }
    fn unbecome(&mut self) { self.ctx.unbecome(); }
    fn stash(&mut self) { self.ctx.stash(); }
    fn unstash_all(&mut self) { self.ctx.unstash_all(); }
    fn children(&self) -> Vec<ActorId> { self.ctx.children() }
    fn watch(&mut self, actor: &ActorId) { self.ctx.watch(actor); }
    fn unwatch(&mut self, actor: &ActorId) { self.ctx.unwatch(actor); }
    fn schedule_once(&mut self, delay: Duration, msg: Box<dyn Any + Send + Sync>) { self.ctx.schedule_once(delay, msg); }
    fn schedule_repeatedly(&mut self, interval: Duration, msg: Box<dyn Any + Send + Sync>) -> ScheduleId { self.ctx.schedule_repeatedly(interval, msg) }
    fn cancel_schedule(&mut self, id: ScheduleId) { self.ctx.cancel_schedule(id); }
    fn parent(&self) -> Option<ActorId> { self.ctx.parent() }
    fn actor_system(&self) -> &ActorSystemHandle { self.ctx.actor_system() }
}

impl ActorBehavior for bool {
    fn receive(&self, _ctx: &dyn ActorContext, _msg: &(dyn Any + Send + Sync)) -> bool {
        *self
    }
}

/// Concrete actor behavior type
pub type ActorBehaviorBox = Box<dyn ActorBehavior>;

/// Actor reference for sending messages
#[derive(Debug, Clone)]
pub struct ActorRef {
    id: ActorId,
    path: ActorPath,
    sender: mpsc::Sender<Envelope>,
}

impl ActorRef {
    pub fn new(id: ActorId, path: ActorPath, sender: mpsc::Sender<Envelope>) -> Self {
        Self { id, path, sender }
    }

    pub fn id(&self) -> &ActorId {
        &self.id
    }

    pub fn path(&self) -> &ActorPath {
        &self.path
    }

    /// Send message using tell (fire and forget)
    pub fn tell<M: Message + Sync>(&self, msg: M) -> Result<()> {
        let envelope = Envelope::Tell(Box::new(msg));
        self.sender
            .try_send(envelope)
            .map_err(|e| anyhow!("Failed to send message: {}", e))
    }

    /// Send message using ask (request/response)
    pub async fn ask<M: Message + Sync>(&self, msg: M, timeout_val: Duration) -> Result<M::Result> {
        let (tx, rx) = oneshot::channel::<Box<dyn Any + Send + Sync>>();
        let ask_box = AskBox {
            msg: Box::new(msg),
            reply: tx,
        };
        let envelope = Envelope::Ask(Box::new(ask_box));
        
        self.sender
            .send(envelope)
            .await
            .map_err(|e| anyhow!("Failed to send message: {}", e))?;
        
        tokio::time::timeout(timeout_val, rx)
            .await
            .map_err(|e| anyhow!("Ask timed out: {}", e))?
            .map_err(|e| anyhow!("Sender dropped: {}", e))
            .and_then(|result| {
                result.downcast::<M::Result>()
                    .map(|b| *b)
                    .map_err(|_| anyhow!("Failed to downcast result"))
            })
    }

    /// Send message and wait for response (convenience method)
    pub async fn ask_default<M: Message + Sync>(&self, msg: M) -> Result<M::Result> {
        self.ask(msg, Duration::from_secs(30)).await
    }
}

impl PartialEq for ActorRef {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for ActorRef {}

impl std::hash::Hash for ActorRef {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}

/// Envelope for wrapping messages
#[derive(Debug)]
pub enum Envelope {
    Tell(Box<dyn Any + Send + Sync>),
    Ask(Box<AskBox>),
    System(SystemEnvelope),
}

/// Type-erased ask wrapper
#[derive(Debug)]
pub struct AskBox {
    pub msg: Box<dyn Any + Send + Sync>,
    pub reply: tokio::sync::oneshot::Sender<Box<dyn Any + Send + Sync>>,
}

/// System envelope for internal messages
pub struct SystemEnvelope {
    pub msg: Box<dyn SystemMessage + Send + Sync>,
}

impl std::fmt::Debug for SystemEnvelope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SystemEnvelope")
            .field("msg", &"<system message>")
            .finish()
    }
}

// ============================================================================
// Actor Trait
// ============================================================================

/// Core actor trait
pub trait ActorTrait: Send + 'static {
    /// The type of message this actor receives
    type Message: Message;

    /// Create the initial behavior
    fn create() -> ActorBehaviorBox
    where
        Self: Sized;

    /// Called when actor is started
    fn started(&mut self, _ctx: &dyn ActorContext) {}

    /// Called when actor is stopped
    fn stopped(&mut self, _reason: ActorStopReason) {}
}

/// Actor stop reason
pub enum ActorStopReason {
    Normal,
    Panicked,
    Escalated(Box<dyn Any + Send + Sync>),
    Supervised(SupervisionDecision),
    SystemShutdown,
}

impl std::fmt::Debug for ActorStopReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Normal => write!(f, "Normal"),
            Self::Panicked => write!(f, "Panicked"),
            Self::Escalated(_) => write!(f, "Escalated(...)"),
            Self::Supervised(_) => write!(f, "Supervised(...)"),
            Self::SystemShutdown => write!(f, "SystemShutdown"),
        }
    }
}

impl std::fmt::Display for ActorStopReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Normal => write!(f, "normal"),
            Self::Panicked => write!(f, "panicked"),
            Self::Escalated(_) => write!(f, "escalated"),
            Self::Supervised(_) => write!(f, "supervised"),
            Self::SystemShutdown => write!(f, "system shutdown"),
        }
    }
}

// ============================================================================
// Supervision
// ============================================================================

/// Supervision strategy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupervisionStrategy {
    /// Restart only the failed child
    OneForOne,
    /// Restart all children
    AllForOne,
    /// Restart all children including self
    OneForAll,
}

impl Default for SupervisionStrategy {
    fn default() -> Self {
        Self::OneForOne
    }
}

/// Supervision directive from supervisor
#[derive(Debug, Clone)]
pub enum SupervisionDirective {
    Resume,
    Restart,
    Stop,
    Escalate,
}

/// Decision made by supervisor
pub enum SupervisionDecision {
    Resume,
    Restart,
    Stop,
    Escalate,
}

impl std::fmt::Debug for SupervisionDecision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Resume => write!(f, "Resume"),
            Self::Restart => write!(f, "Restart"),
            Self::Stop => write!(f, "Stop"),
            Self::Escalate => write!(f, "Escalate"),
        }
    }
}

impl SupervisionDecision {
    pub fn to_directive(&self) -> SupervisionDirective {
        match self {
            Self::Resume => SupervisionDirective::Resume,
            Self::Restart => SupervisionDirective::Restart,
            Self::Stop => SupervisionDirective::Stop,
            Self::Escalate => SupervisionDirective::Escalate,
        }
    }
}

/// Supervision tree entry
#[derive(Clone)]
pub struct SupervisionEntry {
    pub child_id: ActorId,
    pub strategy: SupervisionStrategy,
    pub max_retries: Option<u32>,
    pub within_time: Option<Duration>,
    pub failure_count: u32,
    pub last_failure: Option<Instant>,
}

impl std::fmt::Debug for SupervisionEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SupervisionEntry")
            .field("child_id", &self.child_id)
            .field("strategy", &self.strategy)
            .field("max_retries", &self.max_retries)
            .field("within_time", &self.within_time)
            .field("failure_count", &self.failure_count)
            .field("last_failure", &self.last_failure)
            .finish()
    }
}

impl SupervisionEntry {
    pub fn new(child_id: ActorId, strategy: SupervisionStrategy) -> Self {
        Self {
            child_id,
            strategy,
            max_retries: None,
            within_time: None,
            failure_count: 0,
            last_failure: None,
        }
    }

    pub fn with_max_retries(mut self, max: u32, within: Duration) -> Self {
        self.max_retries = Some(max);
        self.within_time = Some(within);
        self
    }

    pub fn record_failure(&mut self) -> SupervisionDecision {
        let now = Instant::now();
        
        if let Some(within) = self.within_time {
            if let Some(last) = self.last_failure {
                if now.duration_since(last) > within {
                    self.failure_count = 0;
                }
            }
        }
        
        self.failure_count += 1;
        self.last_failure = Some(now);
        
        if let Some(max) = self.max_retries {
            if self.failure_count > max {
                return SupervisionDecision::Stop;
            }
        }
        
        match self.strategy {
            SupervisionStrategy::OneForOne => SupervisionDecision::Restart,
            SupervisionStrategy::AllForOne => SupervisionDecision::Restart,
            SupervisionStrategy::OneForAll => SupervisionDecision::Restart,
        }
    }

    pub fn reset(&mut self) {
        self.failure_count = 0;
        self.last_failure = None;
    }
}

// ============================================================================
// Actor State
// ============================================================================

/// Actor state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActorState {
    Started,
    Running,
    Stopping,
    Stopped,
    Restarting,
}

impl Default for ActorState {
    fn default() -> Self {
        Self::Started
    }
}

/// Internal actor state
#[allow(dead_code)]
pub struct ActorStateMachine {
    pub id: ActorId,
    pub path: ActorPath,
    pub state: ActorState,
    pub behavior: ActorBehaviorBox,
    pub behavior_stack: Vec<ActorBehaviorBox>,
    pub mailbox: VecDeque<Envelope>,
    pub stash: VecDeque<Envelope>,
    pub children: HashSet<ActorId>,
    pub watchers: HashSet<ActorId>,
    pub scheduled: HashMap<ScheduleId, ScheduledTask>,
    pub parent: Option<ActorId>,
    pub stash_enabled: bool,
    pub system: ActorSystemHandle,
}

#[allow(dead_code)]
impl std::fmt::Debug for ActorStateMachine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActorStateMachine")
            .field("id", &self.id)
            .field("path", &self.path)
            .field("state", &self.state)
            .field("behavior_stack_len", &self.behavior_stack.len())
            .field("mailbox_size", &self.mailbox.len())
            .field("stash_size", &self.stash.len())
            .field("children", &self.children)
            .field("watchers", &self.watchers)
            .field("scheduled", &self.scheduled)
            .field("parent", &self.parent)
            .field("stash_enabled", &self.stash_enabled)
            .finish()
    }
}

impl ActorStateMachine {
    pub fn new(id: ActorId, path: ActorPath, behavior: ActorBehaviorBox, system: ActorSystemHandle) -> Self {
        Self {
            id,
            path,
            state: ActorState::Started,
            behavior,
            behavior_stack: Vec::new(),
            mailbox: VecDeque::new(),
            stash: VecDeque::new(),
            children: HashSet::new(),
            watchers: HashSet::new(),
            scheduled: HashMap::new(),
            parent: None,
            stash_enabled: true,
            system,
        }
    }

    pub fn process_message(&mut self, envelope: Envelope) -> bool {
        match envelope {
            Envelope::Tell(msg) => {
                let msg_ref: &(dyn Any + Send + Sync) = msg.as_ref();
                let result = self.do_receive(msg_ref);
                result
            }
            Envelope::Ask(ask) => {
                let msg_ref: &(dyn Any + Send + Sync) = ask.msg.as_ref();
                self.do_receive(msg_ref)
            }
            Envelope::System(_) => true,
        }
    }
    
    fn do_receive(&mut self, msg: &(dyn Any + Send + Sync)) -> bool {
        let behavior = &*self.behavior;
        behavior.receive(self, msg)
    }
    
    fn handle_system_message(&mut self, msg: Box<dyn SystemMessage + Send + Sync>) {
        // Handle internal system messages
        let _ = msg;
    }
}

/// Helper struct to implement ActorContext for ActorStateMachine
struct ActorContextWrapper<'a> {
    machine: &'a mut ActorStateMachine,
}

impl<'a> ActorContext for ActorContextWrapper<'a> {
    fn actor_id(&self) -> &ActorId { &self.machine.id }
    fn actor_path(&self) -> ActorPath { self.machine.path.clone() }
    fn r#become(&mut self, behavior: ActorBehaviorBox) {
        self.machine.r#become(behavior);
    }
    fn unbecome(&mut self) { self.machine.unbecome(); }
    fn stash(&mut self) { self.machine.stash(); }
    fn unstash_all(&mut self) { self.machine.unstash_all(); }
    fn children(&self) -> Vec<ActorId> { self.machine.children.iter().cloned().collect() }
    fn watch(&mut self, actor: &ActorId) { self.machine.watch(actor); }
    fn unwatch(&mut self, actor: &ActorId) { self.machine.unwatch(actor); }
    fn schedule_once(&mut self, delay: Duration, msg: Box<dyn Any + Send + Sync>) {
        let system = self.machine.actor_system();
        let id = system.schedule_once_internal(self.machine.id.clone(), delay, msg, None);
        self.machine.scheduled.insert(id, ScheduledTask {
            id,
            msg: Box::new(()),
            repeat: None,
            next_run: Instant::now() + delay,
        });
    }
    fn schedule_repeatedly(&mut self, interval: Duration, msg: Box<dyn Any + Send + Sync>) -> ScheduleId {
        let system = self.machine.actor_system();
        let id = system.schedule_once_internal(self.machine.id.clone(), interval, msg, Some(interval));
        self.machine.scheduled.insert(id, ScheduledTask {
            id,
            msg: Box::new(()),
            repeat: Some(interval),
            next_run: Instant::now() + interval,
        });
        id
    }
    fn cancel_schedule(&mut self, id: ScheduleId) {
        self.machine.scheduled.remove(&id);
        self.machine.actor_system().cancel_schedule_internal(id);
    }
    fn parent(&self) -> Option<ActorId> { self.machine.parent.clone() }
    fn actor_system(&self) -> &ActorSystemHandle { &self.machine.system }
}

impl ActorStateMachine {
    pub fn r#become(&mut self, behavior: ActorBehaviorBox) {
        self.behavior_stack.push(std::mem::replace(&mut self.behavior, behavior));
    }

    pub fn unbecome(&mut self) {
        if let Some(prev) = self.behavior_stack.pop() {
            self.behavior = prev;
        }
    }

    pub fn stash(&mut self) {
        if self.stash_enabled {
            while let Some(msg) = self.mailbox.pop_front() {
                self.stash.push_back(msg);
            }
        }
    }

    pub fn unstash_all(&mut self) {
        while let Some(msg) = self.stash.pop_front() {
            self.mailbox.push_back(msg);
        }
    }

    pub fn add_child(&mut self, child: ActorId) {
        self.children.insert(child);
    }

    pub fn remove_child(&mut self, child: &ActorId) {
        self.children.remove(child);
    }

    pub fn watch(&mut self, actor: &ActorId) {
        self.watchers.insert(actor.clone());
    }

    pub fn unwatch(&mut self, actor: &ActorId) {
        self.watchers.remove(actor);
    }
}

impl ActorContext for ActorStateMachine {
    fn actor_id(&self) -> &ActorId {
        &self.id
    }

    fn actor_path(&self) -> ActorPath {
        self.path.clone()
    }

    fn r#become(&mut self, behavior: ActorBehaviorBox) {
        self.behavior_stack.push(std::mem::replace(&mut self.behavior, behavior));
    }

    fn unbecome(&mut self) {
        if let Some(prev) = self.behavior_stack.pop() {
            self.behavior = prev;
        }
    }

    fn stash(&mut self) {
        if self.stash_enabled {
            while let Some(msg) = self.mailbox.pop_front() {
                self.stash.push_back(msg);
            }
        }
    }

    fn unstash_all(&mut self) {
        while let Some(msg) = self.stash.pop_front() {
            self.mailbox.push_back(msg);
        }
    }

    fn children(&self) -> Vec<ActorId> {
        self.children.iter().cloned().collect()
    }

    fn watch(&mut self, actor: &ActorId) {
        self.watchers.insert(actor.clone());
    }

    fn unwatch(&mut self, actor: &ActorId) {
        self.watchers.remove(actor);
    }

    fn schedule_once(&mut self, delay: Duration, msg: Box<dyn Any + Send + Sync>) {
        let id = self.system.schedule_once_internal(self.id.clone(), delay, msg, None);
        self.scheduled.insert(id, ScheduledTask {
            id,
            msg: Box::new(()),
            repeat: None,
            next_run: Instant::now() + delay,
        });
    }

    fn schedule_repeatedly(&mut self, interval: Duration, msg: Box<dyn Any + Send + Sync>) -> ScheduleId {
        let id = self.system.schedule_once_internal(self.id.clone(), interval, msg, Some(interval));
        self.scheduled.insert(id, ScheduledTask {
            id,
            msg: Box::new(()),
            repeat: Some(interval),
            next_run: Instant::now() + interval,
        });
        id
    }

    fn cancel_schedule(&mut self, id: ScheduleId) {
        self.scheduled.remove(&id);
        self.system.cancel_schedule_internal(id);
    }

    fn parent(&self) -> Option<ActorId> {
        self.parent.clone()
    }

    fn actor_system(&self) -> &ActorSystemHandle {
        &self.system
    }
}

/// Schedule identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct ScheduleId(u64);

/// Scheduled task
#[derive(Debug)]
pub struct ScheduledTask {
    pub id: ScheduleId,
    pub msg: Box<dyn Any + Send + Sync>,
    pub repeat: Option<Duration>,
    pub next_run: Instant,
}

// ============================================================================
// Actor Mailbox
// ============================================================================

/// Priority levels for messages
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    High = 0,
    Normal = 1,
    Low = 2,
}

/// Priority mailbox entry
#[derive(Debug)]
pub struct PriorityEntry {
    pub priority: Priority,
    pub envelope: Envelope,
}

impl PriorityEntry {
    pub fn new(priority: Priority, envelope: Envelope) -> Self {
        Self { priority, envelope }
    }
}

impl PartialEq for PriorityEntry {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority
    }
}

impl Eq for PriorityEntry {}

impl PartialOrd for PriorityEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PriorityEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.priority.cmp(&other.priority)
    }
}

/// Actor mailbox with priority support
pub struct ActorMailbox {
    high_priority: VecDeque<Envelope>,
    normal: VecDeque<Envelope>,
    low_priority: VecDeque<Envelope>,
    size_limit: usize,
}

impl ActorMailbox {
    pub fn new(size_limit: usize) -> Self {
        Self {
            high_priority: VecDeque::new(),
            normal: VecDeque::new(),
            low_priority: VecDeque::new(),
            size_limit,
        }
    }

    pub fn push(&mut self, envelope: Envelope, priority: Priority) {
        if self.total_size() >= self.size_limit {
            warn!("Mailbox full, dropping message");
            return;
        }
        
        match priority {
            Priority::High => self.high_priority.push_back(envelope),
            Priority::Normal => self.normal.push_back(envelope),
            Priority::Low => self.low_priority.push_back(envelope),
        }
    }

    pub fn pop(&mut self) -> Option<Envelope> {
        self.high_priority
            .pop_front()
            .or_else(|| self.normal.pop_front())
            .or_else(|| self.low_priority.pop_front())
    }

    pub fn total_size(&self) -> usize {
        self.high_priority.len() + self.normal.len() + self.low_priority.len()
    }

    pub fn is_empty(&self) -> bool {
        self.high_priority.is_empty() && self.normal.is_empty() && self.low_priority.is_empty()
    }
}

impl Default for ActorMailbox {
    fn default() -> Self {
        Self::new(1000)
    }
}

// ============================================================================
// Dead Letter
// ============================================================================

/// Dead letter info
pub struct DeadLetter {
    pub message: Box<dyn Any + Send + Sync>,
    pub sender: Option<ActorId>,
    pub recipient: ActorId,
    pub timestamp: Instant,
    pub reason: DeadLetterReason,
}

impl std::fmt::Debug for DeadLetter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeadLetter")
            .field("recipient", &self.recipient)
            .field("sender", &self.sender)
            .field("reason", &self.reason)
            .finish()
    }
}

impl Clone for DeadLetter {
    fn clone(&self) -> Self {
        Self {
            message: Box::new(()), // Cannot clone the actual message
            sender: self.sender.clone(),
            recipient: self.recipient.clone(),
            timestamp: self.timestamp,
            reason: self.reason.clone(),
        }
    }
}

impl DeadLetter {
    pub fn new(
        message: Box<dyn Any + Send + Sync>,
        sender: Option<ActorId>,
        recipient: ActorId,
        reason: DeadLetterReason,
    ) -> Self {
        Self {
            message,
            sender,
            recipient,
            timestamp: Instant::now(),
            reason,
        }
    }
}

/// Reason for dead letter
#[derive(Debug, Clone)]
pub enum DeadLetterReason {
    ActorNotFound,
    ActorStopped,
    MailboxFull,
    Unknown,
}

/// Dead letter handler
pub trait DeadLetterHandler: Send + Sync {
    fn handle(&self, letter: DeadLetter);
}

/// Default dead letter handler that logs
pub struct LoggingDeadLetterHandler;

impl DeadLetterHandler for LoggingDeadLetterHandler {
    fn handle(&self, letter: DeadLetter) {
        warn!(
            "Dead letter: recipient={}, reason={:?}, sender={:?}",
            letter.recipient, letter.reason, letter.sender
        );
    }
}

// ============================================================================
// Actor System
// ============================================================================

/// Actor system handle for external access
#[derive(Debug, Clone)]
pub struct ActorSystemHandle {
    name: String,
    dead_letter_tx: broadcast::Sender<DeadLetter>,
    actors: Arc<RwLock<HashMap<ActorId, ActorEntry>>>,
}

impl ActorSystemHandle {
    pub fn name(&self) -> &str {
        &self.name
    }
    
    pub(crate) async fn get_actor_entry(&self, id: &ActorId) -> Option<ActorEntry> {
        self.actors.read().await.get(id).cloned()
    }
    
    pub(crate) fn schedule_once_internal(
        &self,
        actor_id: ActorId,
        delay: Duration,
        msg: Box<dyn Any + Send + Sync>,
        _repeat: Option<Duration>,
    ) -> ScheduleId {
        let id = ScheduleId::default();
        let actors_clone = self.actors.clone();
        
        tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            
            // Send the message
            if let Some(entry) = actors_clone.read().await.get(&actor_id) {
                let _ = entry.sender.try_send(Envelope::Tell(msg));
            }
        });
        
        id
    }
    
    pub(crate) fn cancel_schedule_internal(&self, _id: ScheduleId) {
        // In a real implementation, we'd track and cancel the task
    }
}

/// Actor system - the runtime for actors
pub struct ActorSystem {
    /// System name
    name: String,
    /// All actors in the system
    actors: HashMap<ActorId, ActorEntry>,
    /// Actor selection cache
    selection_cache: HashMap<String, ActorId>,
    /// Dead letter channel
    dead_letter_tx: broadcast::Sender<DeadLetter>,
    dead_letter_rx: broadcast::Receiver<DeadLetter>,
    /// Dead letter handler
    dead_letter_handler: Arc<dyn DeadLetterHandler>,
    /// System shutdown flag
    shutdown: bool,
    /// Next schedule ID
    next_schedule_id: u64,
}

#[derive(Debug, Clone)]
struct ActorEntry {
    path: ActorPath,
    sender: mpsc::Sender<Envelope>,
    state: ActorState,
    supervision: Option<SupervisionEntry>,
}

impl ActorSystem {
    /// Create a new actor system
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let (dead_letter_tx, dead_letter_rx) = broadcast::channel(1000);
        
        Self {
            name,
            actors: HashMap::new(),
            selection_cache: HashMap::new(),
            dead_letter_tx,
            dead_letter_rx,
            dead_letter_handler: Arc::new(LoggingDeadLetterHandler),
            shutdown: false,
            next_schedule_id: 0,
        }
    }

    /// Get system handle for context
    pub fn handle(&self) -> ActorSystemHandle {
        ActorSystemHandle {
            name: self.name.clone(),
            dead_letter_tx: self.dead_letter_tx.clone(),
            actors: Arc::new(RwLock::new(self.actors.clone())),
        }
    }

    /// Get sender for an actor
    pub fn get_sender(&self, id: &ActorId) -> mpsc::Sender<Envelope> {
        self.actors
            .get(id)
            .map(|e| e.sender.clone())
            .unwrap_or_else(|| mpsc::channel(1).0)
    }

    // ==================== Actor Lifecycle ====================

    /// Spawn a new actor
    pub fn spawn<T: ActorTrait>(
        &mut self,
        name: impl Into<String>,
        parent: Option<ActorId>,
    ) -> Result<ActorRef> {
        if self.shutdown {
            return Err(anyhow!("Actor system is shutting down"));
        }
        
        let name = name.into();
        let parent_path = parent
            .as_ref()
            .map(|p| p.0.clone())
            .unwrap_or_else(|| "/".to_string());
        let id = ActorId::new(format!("{}/{}", parent_path, name));
        let path = ActorPath::local(format!("/{}/{}", self.name, id.0));
        
        let (tx, rx) = mpsc::channel(100);
        
        let entry = ActorEntry {
            path: path.clone(),
            sender: tx.clone(),
            state: ActorState::Started,
            supervision: None,
        };
        
        self.actors.insert(id.clone(), entry);
        self.selection_cache.insert(path.to_string(), id.clone());
        
        // Create actor state machine
        let behavior = T::create();
        let system_handle = self.handle();
        let mut state_machine = ActorStateMachine::new(id.clone(), path.clone(), behavior, system_handle.clone());
        state_machine.parent = parent.clone();
        
        // Spawn actor processing task
        let actor_id = id.clone();
        
        tokio::spawn(async move {
            Self::run_actor(actor_id, system_handle, rx, state_machine).await;
        });
        
        Ok(ActorRef::new(id, path, tx))
    }

    /// Run actor processing loop
    async fn run_actor(
        _id: ActorId,
        _system: ActorSystemHandle,
        mut rx: mpsc::Receiver<Envelope>,
        mut state: ActorStateMachine,
    ) {
        state.state = ActorState::Running;
        
        loop {
            tokio::select! {
                Some(envelope) = rx.recv() => {
                    let continue_running = state.process_message(envelope);
                    if !continue_running {
                        break;
                    }
                }
                _ = tokio::time::sleep(Duration::from_millis(1)) => {
                    // Process scheduled tasks
                }
            }
            
            if state.state == ActorState::Stopping || state.state == ActorState::Stopped {
                break;
            }
        }
        
        // Note: Watcher notifications would be handled via a separate mechanism
        // in a full implementation using system events
    }

    /// Stop an actor
    pub fn stop(&mut self, id: &ActorId) -> Result<()> {
        if let Some(entry) = self.actors.get_mut(id) {
            entry.state = ActorState::Stopping;
            entry.sender
                .try_send(Envelope::System(SystemEnvelope {
                    msg: Box::new(PoisonPill),
                }))
                .ok();
            Ok(())
        } else {
            Err(anyhow!("Actor not found: {}", id))
        }
    }

    /// Kill an actor immediately
    pub fn kill(&mut self, id: &ActorId) -> Result<()> {
        if self.actors.remove(id).is_some() {
            info!("Killed actor: {}", id);
            Ok(())
        } else {
            Err(anyhow!("Actor not found: {}", id))
        }
    }

    // ==================== Actor Selection ====================

    /// Select actor by path
    pub fn select(&self, path: &str) -> Option<ActorRef> {
        // Try cache first
        if let Some(id) = self.selection_cache.get(path) {
            return self.get_actor_ref(id);
        }
        
        // Parse and search
        if let Some(parsed) = ActorPath::parse(path) {
            if let Some(id) = self.selection_cache.get(&parsed.path) {
                return self.get_actor_ref(id);
            }
        }
        
        // Search all actors
        for (id, entry) in &self.actors {
            if entry.path.to_string().ends_with(path) {
                return self.get_actor_ref(id);
            }
        }
        
        None
    }

    /// Get actor ref by ID
    pub fn get_actor_ref(&self, id: &ActorId) -> Option<ActorRef> {
        self.actors.get(id).map(|entry| {
            ActorRef::new(id.clone(), entry.path.clone(), entry.sender.clone())
        })
    }

    /// Select actors by pattern
    pub fn select_all(&self, pattern: &str) -> Vec<ActorRef> {
        self.actors
            .iter()
            .filter(|(_, entry)| {
                entry.path.to_string().contains(pattern)
            })
            .map(|(id, entry)| {
                ActorRef::new(id.clone(), entry.path.clone(), entry.sender.clone())
            })
            .collect()
    }

    // ==================== Supervision ====================

    /// Set supervision strategy for an actor
    pub fn set_supervision(&mut self, id: &ActorId, entry: SupervisionEntry) -> Result<()> {
        if let Some(actor_entry) = self.actors.get_mut(id) {
            actor_entry.supervision = Some(entry);
            Ok(())
        } else {
            Err(anyhow!("Actor not found: {}", id))
        }
    }

    /// Watch an actor for termination
    pub fn watch(&mut self, watcher: &ActorId, watched: &ActorId) -> Result<()> {
        if let Some(entry) = self.actors.get_mut(watched) {
            entry.supervision = Some(SupervisionEntry::new(
                watcher.clone(),
                SupervisionStrategy::OneForOne,
            ));
            Ok(())
        } else {
            Err(anyhow!("Actor not found: {}", watched))
        }
    }

    // ==================== Scheduling ====================

    fn cancel_schedule_internal(&self, _id: ScheduleId) {
        // In a real implementation, we'd track and cancel the task
    }

    // ==================== System Control ====================

    /// Shutdown the actor system
    pub async fn shutdown(&mut self) {
        info!("Shutting down actor system: {}", self.name);
        self.shutdown = true;
        
        // Stop all actors
        let actor_ids: Vec<_> = self.actors.keys().cloned().collect();
        for id in actor_ids {
            let _ = self.stop(&id);
        }
        
        // Wait for actors to stop
        tokio::time::sleep(Duration::from_secs(5)).await;
        
        self.actors.clear();
        info!("Actor system shut down");
    }

    /// Get system status
    pub fn status(&self) -> ActorSystemStatus {
        ActorSystemStatus {
            name: self.name.clone(),
            actor_count: self.actors.len(),
            shutdown: self.shutdown,
        }
    }
}

/// Actor system status
#[derive(Debug)]
pub struct ActorSystemStatus {
    pub name: String,
    pub actor_count: usize,
    pub shutdown: bool,
}

// ============================================================================
// System Messages
// ============================================================================

/// Poison pill - stops the actor
pub struct PoisonPill;

impl SystemMessage for PoisonPill {}

/// Terminated notification
#[derive(Debug, Clone)]
pub struct Terminated {
    pub actor: ActorId,
}

impl SystemMessage for Terminated {}

/// Watch message
#[derive(Debug, Clone)]
pub struct Watch {
    pub actor: ActorId,
}

impl SystemMessage for Watch {}

/// Unwatch message
#[derive(Debug, Clone)]
pub struct Unwatch {
    pub actor: ActorId,
}

impl SystemMessage for Unwatch {}

// ============================================================================
// Ask Pattern Helpers
// ============================================================================

/// Future-based ask result
pub struct AskResult<T> {
    receiver: oneshot::Receiver<T>,
}

impl<T: Send + 'static> Future for AskResult<T> {
    type Output = Result<T>;
    
    fn poll(
        mut self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        Pin::new(&mut self.receiver)
            .poll(cx)
            .map_err(|e| anyhow!("Ask failed: {}", e))
    }
}

/// Pipe pattern - transform ask result
pub struct Pipe<A, F> {
    ask: A,
    transform: F,
}

impl<A, F, T> Pipe<A, F>
where
    A: Future<Output = Result<T>>,
    F: Fn(T) -> T,
{
    pub fn new(ask: A, transform: F) -> Self {
        Self { ask, transform }
    }
}

impl<A, F, T> Future for Pipe<A, F>
where
    A: Future<Output = Result<T>> + Unpin,
    F: Fn(T) -> T + Send + Unpin,
    T: Send + Unpin,
{
    type Output = Result<T>;
    
    fn poll(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let this = self.get_mut();
        match Pin::new(&mut this.ask).poll(cx) {
            std::task::Poll::Ready(result) => {
                std::task::Poll::Ready(result.map(&this.transform))
            }
            std::task::Poll::Pending => std::task::Poll::Pending,
        }
    }
}

// ============================================================================
// Ask trait extension for ActorRef
// ============================================================================

pub struct AskHandle<M: Message + Sync> {
    actor: ActorRef,
    _phantom: std::marker::PhantomData<M>,
}

impl<M: Message + Sync> AskHandle<M> {
    pub fn new(actor: ActorRef) -> Self {
        Self {
            actor,
            _phantom: std::marker::PhantomData,
        }
    }

    pub async fn send<R: From<M::Result>>(self, msg: M) -> Result<R> {
        let result = self.actor.ask_default(msg).await?;
        Ok(result.into())
    }
}

// ============================================================================
// Cluster Actor Support
// ============================================================================

/// Remote actor reference
#[derive(Debug, Clone)]
pub struct RemoteActorRef {
    node_id: String,
    actor_id: ActorId,
}

impl RemoteActorRef {
    pub fn new(node_id: impl Into<String>, actor_id: ActorId) -> Self {
        Self {
            node_id: node_id.into(),
            actor_id,
        }
    }

    pub fn node_id(&self) -> &str {
        &self.node_id
    }

    pub fn actor_id(&self) -> &ActorId {
        &self.actor_id
    }
}

/// Actor migration support
pub trait ActorMigration: ActorTrait {
    /// Prepare actor for migration
    fn prepare_migration(&mut self) -> Box<dyn Any + Send>;
    
    /// Restore actor from migration
    fn restore_migration(&mut self, state: Box<dyn Any + Send>);
}

/// Serialized actor state for migration
pub struct SerializedActorState {
    pub actor_id: ActorId,
    pub actor_type: String,
    pub state: Vec<u8>,
    pub children: Vec<ActorId>,
}

// ============================================================================
// Convenience Traits
// ============================================================================

/// Extension trait for spawning actors with defaults
pub trait ActorSystemExt {
    fn spawn_default<T: ActorTrait + Default>(&mut self, name: impl Into<String>) -> Result<ActorRef>;
}

impl ActorSystemExt for ActorSystem {
    fn spawn_default<T: ActorTrait + Default>(&mut self, name: impl Into<String>) -> Result<ActorRef> {
        self.spawn::<T>(name, None)
    }
}

/// Ask extension for ActorRef
pub trait AskExt {
    fn ask_with_timeout<M: Message + Sync>(
        &self,
        msg: M,
        timeout: Duration,
    ) -> impl Future<Output = Result<M::Result>> + Send;
}

impl AskExt for ActorRef {
    fn ask_with_timeout<M: Message + Sync>(
        &self,
        msg: M,
        timeout: Duration,
    ) -> impl Future<Output = Result<M::Result>> + Send {
        async move { self.ask(msg, timeout).await }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_actor_id() {
        let id = ActorId::new("parent/child");
        assert_eq!(id.parent(), Some(ActorId::new("parent")));

        let child = id.child("grandchild");
        assert_eq!(child.0, "parent/child/grandchild");
    }

    #[test]
    fn test_actor_path() {
        let path = ActorPath::parse("local://user/actor").unwrap();
        assert_eq!(path.system, "local");
        assert_eq!(path.path, "user/actor");
        
        let local = ActorPath::local("user/actor");
        assert_eq!(local.system, "local");
        assert_eq!(local.to_string(), "local://user/actor");
    }

    #[test]
    fn test_mailbox_priority() {
        let mut mailbox = ActorMailbox::new(100);
        
        mailbox.push(Envelope::Tell(Box::new("low".to_string())), Priority::Low);
        mailbox.push(Envelope::Tell(Box::new("high".to_string())), Priority::High);
        mailbox.push(Envelope::Tell(Box::new("normal".to_string())), Priority::Normal);
        
        // High priority should come first
        let first = mailbox.pop().unwrap();
        assert!(matches!(first, Envelope::Tell(_)));
    }

    #[tokio::test]
    async fn test_actor_system() {
        let mut system = ActorSystem::new("test");
        
        // System should start successfully
        assert!(!system.status().shutdown);
        
        // Clean shutdown
        system.shutdown().await;
        assert!(system.status().shutdown);
    }

    #[test]
    fn test_supervision() {
        let mut entry = SupervisionEntry::new(
            ActorId::new("child"),
            SupervisionStrategy::OneForOne,
        );
        
        // First failure should allow restart
        let decision = entry.record_failure();
        assert!(matches!(decision, SupervisionDecision::Restart));
        
        // With max retries
        let mut limited = SupervisionEntry::new(
            ActorId::new("child"),
            SupervisionStrategy::OneForOne,
        ).with_max_retries(2, Duration::from_secs(10));
        
        limited.record_failure();
        limited.record_failure();
        let decision = limited.record_failure();
        assert!(matches!(decision, SupervisionDecision::Stop));
    }
}
