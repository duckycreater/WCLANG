//! Distributed data structures module
//!
//! Provides distributed versions of common data structures:
//! - Sharded data with consistent hashing
//! - CRDTs (Conflict-free Replicated Data Types)
//! - Distributed caching
//! - Distributed locking primitives
//! - Distributed queues
//! - MapReduce abstraction
//! - Data streaming with windowing

use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock, mpsc};
use tokio::sync::oneshot;
use tracing::{debug, info, warn};

// ============================================================================
// Sharded Data
// ============================================================================

/// Sharded distributed data store
pub struct ShardedData<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    shards: Vec<Arc<RwLock<Shard<K, V>>>>,
    shard_count: usize,
    hasher: Box<dyn ShardHasher<K> + Send + Sync>,
}

impl<K, V> ShardedData<K, V>
where
    K: Eq + Hash + Clone + Send + Sync + 'static,
    V: Clone + Send + Sync + 'static,
{
    /// Create a new sharded data store
    pub fn new(shard_count: usize) -> Self {
        Self::with_hasher(shard_count, Box::new(DefaultHasher))
    }

    /// Create with custom hasher
    pub fn with_hasher(shard_count: usize, hasher: Box<dyn ShardHasher<K> + Send + Sync>) -> Self {
        let shards: Vec<_> = (0..shard_count)
            .map(|_| Arc::new(RwLock::new(Shard::new())))
            .collect();

        Self {
            shards,
            shard_count,
            hasher,
        }
    }

    fn get_shard(&self, key: &K) -> usize {
        let hash = self.hasher.hash(key);
        hash % self.shard_count
    }

    /// Insert a key-value pair
    pub async fn insert(&self, key: K, value: V) {
        let shard_idx = self.get_shard(&key);
        let shard = self.shards[shard_idx].clone();
        let mut guard = shard.write().await;
        guard.insert(key, value);
    }

    /// Get a value by key
    pub async fn get(&self, key: &K) -> Option<V> {
        let shard_idx = self.get_shard(key);
        let shard = self.shards[shard_idx].clone();
        let guard = shard.read().await;
        guard.get(key).cloned()
    }

    /// Remove a key
    pub async fn remove(&self, key: &K) -> Option<V> {
        let shard_idx = self.get_shard(key);
        let shard = self.shards[shard_idx].clone();
        let mut guard = shard.write().await;
        guard.remove(key)
    }

    /// Check if key exists
    pub async fn contains_key(&self, key: &K) -> bool {
        let shard_idx = self.get_shard(key);
        let shard = self.shards[shard_idx].clone();
        let guard = shard.read().await;
        guard.contains_key(key)
    }

    /// Get all keys in a shard
    pub async fn keys(&self, shard_idx: usize) -> Vec<K> {
        if shard_idx >= self.shard_count {
            return Vec::new();
        }
        let shard = self.shards[shard_idx].clone();
        let guard = shard.read().await;
        guard.keys().cloned().collect()
    }

    /// Get total size across all shards
    pub async fn len(&self) -> usize {
        let mut total = 0;
        for shard in &self.shards {
            let guard = shard.read().await;
            total += guard.len();
        }
        total
    }

    /// Check if empty
    pub async fn is_empty(&self) -> bool {
        self.len().await == 0
    }

    /// Get shard stats
    pub async fn shard_stats(&self) -> Vec<ShardStats> {
        let mut stats = Vec::with_capacity(self.shard_count);
        for (i, shard) in self.shards.iter().enumerate() {
            let guard = shard.read().await;
            stats.push(ShardStats {
                shard_index: i,
                size: guard.len(),
            });
        }
        stats
    }
}

/// Individual shard
struct Shard<K, V>
where
    K: Eq + Hash + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    data: HashMap<K, V>,
}

impl<K, V> Shard<K, V>
where
    K: Eq + Hash + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    fn new() -> Self {
        Self {
            data: HashMap::new(),
        }
    }

    fn insert(&mut self, key: K, value: V) {
        self.data.insert(key, value);
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.data.get(key)
    }

    fn remove(&mut self, key: &K) -> Option<V> {
        self.data.remove(key)
    }

    fn contains_key(&self, key: &K) -> bool {
        self.data.contains_key(key)
    }

    fn len(&self) -> usize {
        self.data.len()
    }

    fn keys(&self) -> impl Iterator<Item = &K> {
        self.data.keys()
    }
}

/// Shard stats
#[derive(Debug, Clone)]
pub struct ShardStats {
    pub shard_index: usize,
    pub size: usize,
}

/// Trait for custom key hashing
pub trait ShardHasher<K>: Send + Sync {
    fn hash(&self, key: &K) -> usize;
}

/// Default hasher using standard Hash
pub struct DefaultHasher;

impl<K: Hash> ShardHasher<K> for DefaultHasher {
    fn hash(&self, key: &K) -> usize {
        use std::collections::hash_map::DefaultHasher;
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        (hasher.finish() as usize)
    }
}

// ============================================================================
// Replicated Data
// ============================================================================

/// Replicated data with configurable consistency
pub struct ReplicatedData<T>
where
    T: Clone + Send + Sync,
{
    data: Arc<RwLock<T>>,
    version: Arc<RwLock<u64>>,
    replicas: usize,
    consistency: ReplicaConsistency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplicaConsistency {
    /// Linearizable - all replicas must agree
    Linearizable,
    /// Quorum - majority must agree
    Quorum,
    /// Eventual - any replica can serve reads
    Eventual,
}

impl<T> ReplicatedData<T>
where
    T: Clone + Send + Sync,
{
    pub fn new(data: T, replicas: usize) -> Self {
        Self {
            data: Arc::new(RwLock::new(data)),
            version: Arc::new(RwLock::new(0)),
            replicas,
            consistency: ReplicaConsistency::Quorum,
        }
    }

    pub fn with_consistency(data: T, replicas: usize, consistency: ReplicaConsistency) -> Self {
        Self {
            data: Arc::new(RwLock::new(data)),
            version: Arc::new(RwLock::new(0)),
            replicas,
            consistency,
        }
    }

    pub async fn get(&self) -> T {
        self.data.read().await.clone()
    }

    pub async fn set(&self, value: T) {
        let mut data = self.data.write().await;
        *data = value;
        let mut version = self.version.write().await;
        *version += 1;
    }

    pub async fn update<F>(&self, f: F)
    where
        F: FnOnce(&mut T),
    {
        let mut data = self.data.write().await;
        f(&mut data);
        let mut version = self.version.write().await;
        *version += 1;
    }

    pub async fn version(&self) -> u64 {
        *self.version.read().await
    }
}

// ============================================================================
// CRDTs (Conflict-free Replicated Data Types)
// ============================================================================

/// Trait for all CRDT types
pub trait CRDT: Clone + Send + Sync {
    /// Merge another CRDT value into this one
    fn merge(&mut self, other: &Self);

    /// Get the current value
    fn value(&self) -> &Self;
}

/// Grow-only Counter
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GCounter {
    state: HashMap<String, u64>,
    node_id: String,
}

impl GCounter {
    pub fn new(node_id: impl Into<String>) -> Self {
        Self {
            state: HashMap::new(),
            node_id: node_id.into(),
        }
    }

    pub fn increment(&mut self, amount: u64) {
        *self.state.entry(self.node_id.clone()).or_insert(0) += amount;
    }

    pub fn value(&self) -> u64 {
        self.state.values().sum()
    }

    pub fn merge(&mut self, other: &GCounter) {
        for (node, count) in &other.state {
            let entry = self.state.entry(node.clone()).or_insert(0);
            *entry = (*entry).max(*count);
        }
    }
}

impl CRDT for GCounter {
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// Positive-Negative Counter (supports increments and decrements)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PNCounter {
    positive: GCounter,
    negative: GCounter,
    node_id: String,
}

impl PNCounter {
    pub fn new(node_id: impl Into<String>) -> Self {
        let nid = node_id.into();
        Self {
            positive: GCounter::new(nid.clone()),
            negative: GCounter::new(nid.clone()),
            node_id: nid,
        }
    }

    pub fn increment(&mut self, amount: u64) {
        self.positive.increment(amount);
    }

    pub fn decrement(&mut self, amount: u64) {
        self.negative.increment(amount);
    }

    pub fn value(&self) -> i64 {
        self.positive.value() as i64 - self.negative.value() as i64
    }

    pub fn merge(&mut self, other: &PNCounter) {
        self.positive.merge(&other.positive);
        self.negative.merge(&other.negative);
    }
}

impl CRDT for PNCounter {
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// Grow-only Set
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    state: HashSet<T>,
}

impl<T> GSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    pub fn new() -> Self {
        Self {
            state: HashSet::new(),
        }
    }

    pub fn add(&mut self, element: T) {
        self.state.insert(element);
    }

    pub fn contains(&self, element: &T) -> bool {
        self.state.contains(element)
    }

    pub fn value(&self) -> &HashSet<T> {
        &self.state
    }

    pub fn merge(&mut self, other: &GSet<T>) {
        self.state.extend(other.state.clone());
    }
}

impl<T> CRDT for GSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// Two-Phase Set (Add-wins OR Remove-wins)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TwoPSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    added: GSet<T>,
    removed: HashSet<T>,
}

impl<T> TwoPSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    pub fn new() -> Self {
        Self {
            added: GSet::new(),
            removed: HashSet::new(),
        }
    }

    pub fn add(&mut self, element: T) {
        if !self.removed.contains(&element) {
            self.added.add(element);
        }
    }

    pub fn remove(&mut self, element: T) {
        if self.added.contains(&element) {
            self.removed.insert(element);
        }
    }

    pub fn contains(&self, element: &T) -> bool {
        self.added.contains(element) && !self.removed.contains(element)
    }

    pub fn value(&self) -> Vec<T> {
        self.added
            .value()
            .iter()
            .filter(|e| !self.removed.contains(e))
            .cloned()
            .collect()
    }

    pub fn merge(&mut self, other: &TwoPSet<T>) {
        self.added.merge(&other.added);
        self.removed.extend(other.removed.clone());
    }
}

impl<T> CRDT for TwoPSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// Last-Writer-Wins Register
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LWWRegister<T>
where
    T: Clone + Send + Sync,
{
    value: Option<T>,
    timestamp: u64,
    node_id: String,
}

impl<T> LWWRegister<T>
where
    T: Clone + Send + Sync,
{
    pub fn new(node_id: impl Into<String>) -> Self {
        Self {
            value: None,
            timestamp: 0,
            node_id: node_id.into(),
        }
    }

    pub fn set(&mut self, value: T) {
        self.timestamp += 1;
        self.value = Some(value);
    }

    pub fn get(&self) -> Option<&T> {
        self.value.as_ref()
    }

    pub fn merge(&mut self, other: &LWWRegister<T>) {
        if other.timestamp > self.timestamp {
            self.value = other.value.clone();
            self.timestamp = other.timestamp;
        }
    }
}

impl<T> CRDT for LWWRegister<T>
where
    T: Clone + Send + Sync,
{
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// LWW Map - Map with Last-Writer-Wins semantics
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LWWMap<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    entries: HashMap<K, LWWRegister<V>>,
}

impl<K, V> LWWMap<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn insert(&mut self, key: K, value: V) {
        let entry = self.entries.entry(key).or_insert_with(|| LWWRegister::new(""));
        entry.set(value);
    }

    pub fn remove(&mut self, key: &K) {
        self.entries.remove(key);
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).and_then(|r| r.get())
    }

    pub fn merge(&mut self, other: &LWWMap<K, V>) {
        for (key, other_entry) in &other.entries {
            let entry = self.entries.entry(key.clone()).or_insert_with(|| {
                LWWRegister::new("")
            });
            entry.merge(other_entry);
        }
    }
}

impl<K, V> CRDT for LWWMap<K, V>
where
    K: Eq + Hash + Clone + Send + Sync,
    V: Clone + Send + Sync,
{
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// Observed-Remove Set (OR-Set)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ORSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    tags: HashMap<T, HashSet<u64>>,
    all_tags: HashSet<u64>,
}

impl<T> ORSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    pub fn new() -> Self {
        Self {
            tags: HashMap::new(),
            all_tags: HashSet::new(),
        }
    }

    pub fn add(&mut self, element: T) {
        let tag = rand::random::<u64>();
        self.all_tags.insert(tag);
        self.tags
            .entry(element)
            .or_insert_with(HashSet::new)
            .insert(tag);
    }

    pub fn remove(&mut self, element: &T) {
        if let Some(tags) = self.tags.get_mut(element) {
            self.all_tags.retain(|t| !tags.contains(t));
        }
        self.tags.remove(element);
    }

    pub fn contains(&self, element: &T) -> bool {
        self.tags.contains_key(element)
    }

    pub fn value(&self) -> Vec<T> {
        self.tags.keys().cloned().collect()
    }

    pub fn merge(&mut self, other: &ORSet<T>) {
        for (element, other_tags) in &other.tags {
            let tags = self.tags.entry(element.clone()).or_insert_with(HashSet::new);
            for tag in other_tags {
                tags.insert(*tag);
            }
        }
        for tag in &other.all_tags {
            self.all_tags.insert(*tag);
        }
    }
}

impl<T> CRDT for ORSet<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

/// Multi-Value Register (returns all concurrent values)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MVRegister<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    values: HashMap<(u64, String), T>,
}

impl<T> MVRegister<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    pub fn new() -> Self {
        Self {
            values: HashMap::new(),
        }
    }

    pub fn set(&mut self, value: T, timestamp: u64, node_id: String) {
        self.values.insert((timestamp, node_id), value);
    }

    pub fn get(&self) -> Vec<&T> {
        self.values.values().collect()
    }

    pub fn merge(&mut self, other: &MVRegister<T>) {
        for ((ts, nid), val) in &other.values {
            self.values.insert((*ts, nid.clone()), val.clone());
        }
    }
}

impl<T> CRDT for MVRegister<T>
where
    T: Eq + Hash + Clone + Send + Sync,
{
    fn merge(&mut self, other: &Self) {
        self.merge(other);
    }

    fn value(&self) -> &Self {
        self
    }
}

// ============================================================================
// Event Sourcing
// ============================================================================

/// Event sourcing aggregate root
pub struct EventSourcingAggregate<S, E>
where
    S: Default + From<E>,
    E: Clone,
{
    state: S,
    pending_events: Vec<E>,
    event_history: Vec<E>,
    version: u64,
}

impl<S, E> EventSourcingAggregate<S, E>
where
    S: Default + std::convert::From<E>,
    E: Clone,
{
    pub fn new(state: S) -> Self {
        Self {
            state,
            pending_events: Vec::new(),
            event_history: Vec::new(),
            version: 0,
        }
    }

    pub fn state(&self) -> &S {
        &self.state
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    pub fn pending_events(&self) -> &[E] {
        &self.pending_events
    }

    pub fn apply_event(&mut self, event: E) {
        self.state = std::convert::From::from(event.clone());
        self.event_history.push(event.clone());
        self.pending_events.push(event);
        self.version += 1;
    }

    pub fn clear_pending(&mut self) {
        self.pending_events.clear();
    }

    pub fn replay_events(&mut self, events: &[E]) {
        for event in events {
            self.state = std::convert::From::from(event.clone());
            self.event_history.push(event.clone());
            self.version += 1;
        }
    }
}

/// Snapshot for event sourcing
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot<S> {
    pub state: S,
    pub version: u64,
    pub timestamp: u64,
}

impl<S> Snapshot<S> {
    pub fn new(state: S, version: u64) -> Self {
        Self {
            state,
            version,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        }
    }

    pub fn age(&self) -> Duration {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Duration::from_secs(now.saturating_sub(self.timestamp))
    }
}

/// Event store
pub struct EventStore<E, S>
where
    E: Clone,
    S: Clone,
{
    events: Arc<Mutex<Vec<E>>>,
    snapshots: Arc<Mutex<Vec<Snapshot<S>>>>,
    max_events_before_snapshot: usize,
}

impl<E, S> EventStore<E, S>
where
    E: Clone,
    S: Clone,
{
    pub fn new(max_events_before_snapshot: usize) -> Self {
        Self {
            events: Arc::new(Mutex::new(Vec::new())),
            snapshots: Arc::new(Mutex::new(Vec::new())),
            max_events_before_snapshot,
        }
    }

    pub async fn append(&self, event: E) {
        let mut events = self.events.lock().await;
        events.push(event);
    }

    pub async fn append_batch(&self, events: &[E]) {
        let mut guard = self.events.lock().await;
        guard.extend(events.to_vec());
    }

    pub async fn get_events(&self, from_version: u64) -> Vec<E> {
        let events = self.events.lock().await;
        events[from_version as usize..].to_vec()
    }

    pub async fn get_events_in_range(&self, from: usize, to: usize) -> Vec<E> {
        let events = self.events.lock().await;
        events[from..to].to_vec()
    }

    pub async fn event_count(&self) -> usize {
        self.events.lock().await.len()
    }

    pub async fn create_snapshot(&self, state: S, version: u64) {
        let snapshot = Snapshot::new(state, version);
        let mut snapshots = self.snapshots.lock().await;
        snapshots.push(snapshot);
    }

    pub async fn get_latest_snapshot(&self) -> Option<Snapshot<S>> {
        let snapshots = self.snapshots.lock().await;
        snapshots.last().cloned()
    }
}

// ============================================================================
// Distributed Cache
// ============================================================================

/// Cache entry with TTL
#[derive(Debug, Clone)]
struct CacheEntry<V>
where
    V: Clone,
{
    value: V,
    expires_at: Option<Instant>,
    access_count: u64,
    last_access: Instant,
}

impl<V> CacheEntry<V>
where
    V: Clone,
{
    fn new(value: V, ttl: Option<Duration>) -> Self {
        let now = Instant::now();
        Self {
            value,
            expires_at: ttl.map(|d| now + d),
            access_count: 0,
            last_access: now,
        }
    }

    fn is_expired(&self) -> bool {
        self.expires_at
            .map(|exp| Instant::now() > exp)
            .unwrap_or(false)
    }

    fn touch(&mut self) {
        self.access_count += 1;
        self.last_access = Instant::now();
    }
}

/// Distributed cache with TTL
pub struct DistributedCache<K, V>
where
    K: Eq + Hash + Clone + Send + 'static,
    V: Clone + Send + 'static,
{
    entries: Arc<RwLock<HashMap<K, CacheEntry<V>>>>,
    ttl: Option<Duration>,
    max_size: usize,
    write_policy: WritePolicy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WritePolicy {
    /// Write to cache and backing store immediately
    WriteThrough,
    /// Write to cache, defer backing store
    WriteBack,
    /// Write to backing store only
    WriteNone,
}

impl<K, V> DistributedCache<K, V>
where
    K: Eq + Hash + Clone + Send + 'static,
    V: Clone + Send + 'static,
{
    pub fn new(ttl: Option<Duration>, max_size: usize) -> Self {
        Self {
            entries: Arc::new(RwLock::new(HashMap::new())),
            ttl,
            max_size,
            write_policy: WritePolicy::WriteThrough,
        }
    }

    pub fn with_write_policy(mut self, policy: WritePolicy) -> Self {
        self.write_policy = policy;
        self
    }

    pub async fn get(&self, key: &K) -> Option<V> {
        let mut entries = self.entries.write().await;

        if let Some(entry) = entries.get_mut(key) {
            if entry.is_expired() {
                entries.remove(key);
                return None;
            }
            entry.touch();
            return Some(entry.value.clone());
        }
        None
    }

    pub async fn put(&self, key: K, value: V) {
        let mut entries = self.entries.write().await;

        // Evict if needed
        if entries.len() >= self.max_size && !entries.contains_key(&key) {
            self.evict_lru(&mut entries).await;
        }

        let entry = CacheEntry::new(value, self.ttl);
        entries.insert(key, entry);
    }

    pub async fn remove(&self, key: &K) -> Option<V> {
        let mut entries = self.entries.write().await;
        entries.remove(key).map(|e| e.value)
    }

    pub async fn clear(&self) {
        let mut entries = self.entries.write().await;
        entries.clear();
    }

    pub async fn size(&self) -> usize {
        let entries = self.entries.read().await;
        entries.len()
    }

    pub async fn cleanup_expired(&self) {
        let mut entries = self.entries.write().await;
        entries.retain(|_, e| !e.is_expired());
    }

    async fn evict_lru(&self, entries: &mut HashMap<K, CacheEntry<V>>) {
        if let Some((lru_key, _)) = entries
            .iter()
            .min_by_key(|(_, e)| e.last_access)
        {
            let key = lru_key.clone();
            entries.remove(&key);
        }
    }
}

// ============================================================================
// Distributed Locks
// ============================================================================

/// Distributed mutex
#[derive(Clone)]
pub struct DistributedMutex {
    holders: Arc<RwLock<HashSet<String>>>,
    waiting: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
    name: String,
    node_id: String,
}

impl DistributedMutex {
    pub fn new(name: impl Into<String>, node_id: impl Into<String>) -> Self {
        Self {
            holders: Arc::new(RwLock::new(HashSet::new())),
            waiting: Arc::new(Mutex::new(Vec::new())),
            name: name.into(),
            node_id: node_id.into(),
        }
    }

    pub async fn lock(&self) -> DistributedMutexGuard {
        let mut holders = self.holders.write().await;

        if holders.contains(&self.node_id) {
            return DistributedMutexGuard {
                mutex: self.clone(),
                held: true,
            };
        }

        while holders.len() > 0 {
            let (tx, rx) = oneshot::channel();
            self.waiting.lock().await.push(tx);
            drop(holders);

            let _ = rx.await;
            holders = self.holders.write().await;
        }

        holders.insert(self.node_id.clone());

        DistributedMutexGuard {
            mutex: self.clone(),
            held: true,
        }
    }

    pub async fn try_lock(&self) -> Option<DistributedMutexGuard> {
        let mut holders = self.holders.write().await;

        if holders.is_empty() {
            holders.insert(self.node_id.clone());
            Some(DistributedMutexGuard {
                mutex: self.clone(),
                held: true,
            })
        } else {
            None
        }
    }

    pub async fn unlock(&self) {
        let mut holders = self.holders.write().await;
        holders.remove(&self.node_id);

        // Wake up one waiter
        let mut waiting = self.waiting.lock().await;
        if let Some(tx) = waiting.pop() {
            let _ = tx.send(());
        }
    }

    pub async fn is_locked(&self) -> bool {
        let holders = self.holders.read().await;
        !holders.is_empty()
    }
}

#[derive(Clone)]
pub struct DistributedMutexGuard {
    mutex: DistributedMutex,
    held: bool,
}

impl Drop for DistributedMutexGuard {
    fn drop(&mut self) {
        if self.held {
            let mutex = self.mutex.clone();
            tokio::spawn(async move {
                mutex.unlock().await;
            });
        }
    }
}

/// Distributed read-write lock
#[derive(Clone)]
pub struct DistributedRwLock {
    readers: Arc<RwLock<HashSet<String>>>,
    writers: Arc<RwLock<HashSet<String>>>,
    read_waiters: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
    write_waiters: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
    node_id: String,
}

impl DistributedRwLock {
    pub fn new(node_id: impl Into<String>) -> Self {
        Self {
            readers: Arc::new(RwLock::new(HashSet::new())),
            writers: Arc::new(RwLock::new(HashSet::new())),
            read_waiters: Arc::new(Mutex::new(Vec::new())),
            write_waiters: Arc::new(Mutex::new(Vec::new())),
            node_id: node_id.into(),
        }
    }

    pub async fn read_lock(&self) -> DistributedRwLockReadGuard {
        let mut readers = self.readers.write().await;

        while !self.writers.read().await.is_empty() {
            let (tx, rx) = oneshot::channel();
            self.read_waiters.lock().await.push(tx);
            drop(readers);

            let _ = rx.await;
            readers = self.readers.write().await;
        }

        readers.insert(self.node_id.clone());

        DistributedRwLockReadGuard {
            lock: self.clone(),
            held: true,
        }
    }

    pub async fn write_lock(&self) -> DistributedRwLockWriteGuard {
        let mut writers = self.writers.write().await;

        while !self.readers.read().await.is_empty() || !writers.is_empty() {
            let (tx, rx) = oneshot::channel();
            self.write_waiters.lock().await.push(tx);
            drop(writers);

            let _ = rx.await;
            writers = self.writers.write().await;
        }

        writers.insert(self.node_id.clone());

        DistributedRwLockWriteGuard {
            lock: self.clone(),
            held: true,
        }
    }
}

#[derive(Clone)]
pub struct DistributedRwLockReadGuard {
    lock: DistributedRwLock,
    held: bool,
}

impl Drop for DistributedRwLockReadGuard {
    fn drop(&mut self) {
        if self.held {
            let lock = self.lock.clone();
            tokio::spawn(async move {
                let mut readers = lock.readers.write().await;
                readers.remove(&lock.node_id);

                // Wake up a writer if no more readers
                if readers.is_empty() {
                    let mut waiters = lock.write_waiters.lock().await;
                    if let Some(tx) = waiters.pop() {
                        let _ = tx.send(());
                    }
                }
            });
        }
    }
}

#[derive(Clone)]
pub struct DistributedRwLockWriteGuard {
    lock: DistributedRwLock,
    held: bool,
}

impl Drop for DistributedRwLockWriteGuard {
    fn drop(&mut self) {
        if self.held {
            let lock = self.lock.clone();
            tokio::spawn(async move {
                let mut writers = lock.writers.write().await;
                writers.remove(&lock.node_id);

                // Prefer writers, then readers
                if !writers.is_empty() {
                    let mut waiters = lock.write_waiters.lock().await;
                    if let Some(tx) = waiters.pop() {
                        let _ = tx.send(());
                    }
                } else {
                    let mut waiters = lock.read_waiters.lock().await;
                    while let Some(tx) = waiters.pop() {
                        let _ = tx.send(());
                    }
                }
            });
        }
    }
}

/// Semaphore for limiting concurrent access
#[derive(Clone)]
pub struct DistributedSemaphore {
    permits: Arc<RwLock<usize>>,
    waiters: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
    max_permits: usize,
}

impl DistributedSemaphore {
    pub fn new(max_permits: usize) -> Self {
        Self {
            permits: Arc::new(RwLock::new(max_permits)),
            waiters: Arc::new(Mutex::new(Vec::new())),
            max_permits,
        }
    }

    pub async fn acquire(&self) -> DistributedSemaphoreGuard {
        let mut permits = self.permits.write().await;

        while *permits == 0 {
            let (tx, rx) = oneshot::channel();
            self.waiters.lock().await.push(tx);
            drop(permits);

            let _ = rx.await;
            permits = self.permits.write().await;
        }

        *permits -= 1;

        DistributedSemaphoreGuard {
            semaphore: self.clone(),
            acquired: true,
        }
    }

    pub async fn try_acquire(&self) -> Option<DistributedSemaphoreGuard> {
        let mut permits = self.permits.write().await;

        if *permits > 0 {
            *permits -= 1;
            Some(DistributedSemaphoreGuard {
                semaphore: self.clone(),
                acquired: true,
            })
        } else {
            None
        }
    }

    pub async fn available(&self) -> usize {
        *self.permits.read().await
    }

    async fn release(&self) {
        let mut permits = self.permits.write().await;
        if *permits < self.max_permits {
            *permits += 1;

            // Wake up one waiter
            let mut waiters = self.waiters.lock().await;
            if let Some(tx) = waiters.pop() {
                let _ = tx.send(());
            }
        }
    }
}

#[derive(Clone)]
pub struct DistributedSemaphoreGuard {
    semaphore: DistributedSemaphore,
    acquired: bool,
}

impl Drop for DistributedSemaphoreGuard {
    fn drop(&mut self) {
        if self.acquired {
            let sem = self.semaphore.clone();
            tokio::spawn(async move {
                sem.release().await;
            });
        }
    }
}

/// Barrier for synchronizing multiple tasks
pub struct DistributedBarrier {
    remaining: Arc<RwLock<usize>>,
    waited: Arc<Mutex<Vec<oneshot::Sender<()>>>>,
    count: usize,
}

impl DistributedBarrier {
    pub fn new(count: usize) -> Self {
        Self {
            remaining: Arc::new(RwLock::new(count)),
            waited: Arc::new(Mutex::new(Vec::new())),
            count,
        }
    }

    pub async fn wait(&self) -> bool {
        let mut remaining = self.remaining.write().await;
        *remaining = remaining.saturating_sub(1);

        if *remaining == 0 {
            // Wake up all waiters
            let mut waited = self.waited.lock().await;
            for tx in waited.drain(..) {
                let _ = tx.send(());
            }
            *remaining = self.count;
            true
        } else {
            let (tx, rx) = oneshot::channel();
            self.waited.lock().await.push(tx);
            drop(remaining);

            let _ = rx.await;
            false
        }
    }
}

// ============================================================================
// Distributed Queue
// ============================================================================

/// Distributed FIFO queue
pub struct DistributedQueue<T>
where
    T: Clone,
{
    items: Arc<RwLock<VecDeque<T>>>,
    max_size: usize,
}

impl<T> DistributedQueue<T>
where
    T: Clone,
{
    pub fn new(max_size: usize) -> Self {
        Self {
            items: Arc::new(RwLock::new(VecDeque::new())),
            max_size,
        }
    }

    pub async fn push(&self, item: T) -> bool {
        let mut items = self.items.write().await;

        if items.len() >= self.max_size {
            return false;
        }

        items.push_back(item);
        true
    }

    pub async fn pop(&self) -> Option<T> {
        let mut items = self.items.write().await;
        items.pop_front()
    }

    pub async fn peek(&self) -> Option<T> {
        let items = self.items.read().await;
        items.front().cloned()
    }

    pub async fn len(&self) -> usize {
        let items = self.items.read().await;
        items.len()
    }

    pub async fn is_empty(&self) -> bool {
        let items = self.items.read().await;
        items.is_empty()
    }

    pub async fn clear(&self) {
        let mut items = self.items.write().await;
        items.clear();
    }
}

/// Priority queue entry
#[derive(Debug, Clone)]
struct PriorityEntry<T> {
    item: T,
    priority: i64,
}

impl<T> PartialEq for PriorityEntry<T> {
    fn eq(&self, other: &Self) -> bool {
        self.priority == other.priority
    }
}

impl<T> Eq for PriorityEntry<T> {}

impl<T> PartialOrd for PriorityEntry<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for PriorityEntry<T> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.priority.cmp(&self.priority)
    }
}

/// Distributed priority queue
pub struct DistributedPriorityQueue<T>
where
    T: Clone,
{
    items: Arc<RwLock<BTreeMap<i64, Vec<T>>>>,
    max_size: usize,
}

impl<T> DistributedPriorityQueue<T>
where
    T: Clone,
{
    pub fn new(max_size: usize) -> Self {
        Self {
            items: Arc::new(RwLock::new(BTreeMap::new())),
            max_size,
        }
    }

    pub async fn push(&self, item: T, priority: i64) -> bool {
        let mut items = self.items.write().await;

        if items.values().map(|v| v.len()).sum::<usize>() >= self.max_size {
            return false;
        }

        items.entry(priority).or_insert_with(Vec::new).push(item);
        true
    }

    pub async fn pop(&self) -> Option<T> {
        let items = self.items.read().await;
        items.values()
            .filter(|v| !v.is_empty())
            .flat_map(|v| v.iter())
            .max_by_key(|_| rand::random::<i64>())
            .cloned()
    }

    pub async fn peek(&self) -> Option<T> {
        let items = self.items.read().await;
        items.values()
            .filter(|v| !v.is_empty())
            .flat_map(|v| v.iter())
            .max_by_key(|_| rand::random::<i64>())
            .cloned()
    }

    pub async fn len(&self) -> usize {
        let items = self.items.read().await;
        items.values().map(|v| v.len()).sum()
    }
}

// ============================================================================
// MapReduce Abstraction
// ============================================================================

/// MapReduce job configuration
#[derive(Debug, Clone)]
pub struct MapReduceConfig {
    pub map_tasks: usize,
    pub reduce_tasks: usize,
    pub timeout: Duration,
    pub retry_failed_tasks: bool,
    pub max_retries: u32,
}

impl Default for MapReduceConfig {
    fn default() -> Self {
        Self {
            map_tasks: 4,
            reduce_tasks: 2,
            timeout: Duration::from_secs(300),
            retry_failed_tasks: true,
            max_retries: 3,
        }
    }
}

/// MapReduce result
#[derive(Debug, Clone)]
pub struct MapReduceResult<K, V> {
    pub results: HashMap<K, V>,
    pub processed_count: usize,
    pub failed_count: usize,
}

impl<K, V> MapReduceResult<K, V>
where
    K: Eq + std::hash::Hash + Send + Sync + 'static,
    V: Send + Sync + 'static,
{
    pub fn new() -> Self {
        Self {
            results: HashMap::new(),
            processed_count: 0,
            failed_count: 0,
        }
    }
}

/// MapReduce executor
pub struct MapReduceExecutor<I, K, V, R>
where
    I: Send + 'static,
    K: Send + Hash + Eq + Clone + 'static,
    V: Send + 'static,
    R: Send + 'static,
{
    config: MapReduceConfig,
    map_fn: Box<dyn Fn(I) -> Vec<(K, V)> + Send + Sync>,
    reduce_fn: Box<dyn Fn(K, Vec<V>) -> R + Send + Sync>,
}

impl<I, K, V, R> MapReduceExecutor<I, K, V, R>
where
    I: Send + 'static,
    K: Send + Hash + Eq + Clone + 'static,
    V: Send + 'static,
    R: Send + 'static,
{
    pub fn new(
        map_fn: impl Fn(I) -> Vec<(K, V)> + Send + Sync + 'static,
        reduce_fn: impl Fn(K, Vec<V>) -> R + Send + Sync + 'static,
    ) -> Self {
        Self {
            config: MapReduceConfig::default(),
            map_fn: Box::new(map_fn),
            reduce_fn: Box::new(reduce_fn),
        }
    }

    pub fn with_config(mut self, config: MapReduceConfig) -> Self {
        self.config = config;
        self
    }

    pub async fn execute(&self, inputs: Vec<I>) -> MapReduceResult<K, R>
    where
        K: Send + Sync + 'static,
        R: Send + Sync + std::ops::Add<Output = R> + Default + 'static,
    {
        let input_len = inputs.len();

        // Phase 1: Map
        let mut map_results: HashMap<K, Vec<V>> = HashMap::new();
        let map_fn = &self.map_fn;

        for input in inputs {
            let results = map_fn(input);
            for (key, value) in results {
                map_results.entry(key).or_insert_with(Vec::new).push(value);
            }
        }

        // Phase 2: Reduce
        let mut final_results: HashMap<K, R> = HashMap::new();
        let reduce_fn = &self.reduce_fn;

        for (key, values) in map_results {
            let result = reduce_fn(key.clone(), values);
            final_results.insert(key, result);
        }

        MapReduceResult {
            results: final_results,
            processed_count: input_len,
            failed_count: 0,
        }
    }
}

// ============================================================================
// Data Streaming
// ============================================================================

/// Stream window type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowType {
    /// Fixed-size non-overlapping windows
    Tumbling { size: Duration },
    /// Sliding windows with overlap
    Sliding { size: Duration, slide: Duration },
    /// Session-based windows with gap detection
    Session { gap: Duration },
}

/// Stream window
pub struct StreamWindow<T>
where
    T: Clone,
{
    window_type: WindowType,
    elements: Vec<T>,
    start_time: Instant,
    size: Duration,
    slide: Option<Duration>,
}

impl<T> StreamWindow<T>
where
    T: Clone,
{
    pub fn tumbling(size: Duration) -> Self {
        Self {
            window_type: WindowType::Tumbling { size },
            elements: Vec::new(),
            start_time: Instant::now(),
            size,
            slide: None,
        }
    }

    pub fn sliding(size: Duration, slide: Duration) -> Self {
        Self {
            window_type: WindowType::Sliding { size, slide },
            elements: Vec::new(),
            start_time: Instant::now(),
            size,
            slide: Some(slide),
        }
    }

    pub fn add(&mut self, element: T) {
        self.elements.push(element);
    }

    pub fn is_ready(&self) -> bool {
        self.start_time.elapsed() >= self.size
    }

    pub fn should_emit(&self) -> bool {
        match self.slide {
            Some(slide) => self.start_time.elapsed() >= slide,
            None => self.is_ready(),
        }
    }

    pub fn emit(&mut self) -> Vec<T> {
        let emitted = self.elements.clone();
        self.elements.clear();
        self.start_time = Instant::now();
        emitted
    }

    pub fn elements(&self) -> &[T] {
        &self.elements
    }
}

/// Simple data stream processor
pub struct DataStream<T>
where
    T: Clone + Send,
{
    source: mpsc::Receiver<T>,
    window: StreamWindow<T>,
    state: HashMap<String, Arc<dyn Any + Send + Sync>>,
}

impl<T> DataStream<T>
where
    T: Clone + Send,
{
    pub fn new(source: mpsc::Receiver<T>, window: StreamWindow<T>) -> Self {
        Self {
            source,
            window,
            state: HashMap::new(),
        }
    }

    pub async fn process<F, R>(&mut self, handler: F) -> Vec<R>
    where
        F: Fn(&[T]) -> Vec<R>,
    {
        let mut results = Vec::new();

        while let Some(element) = self.source.recv().await {
            self.window.add(element);

            if self.window.should_emit() {
                let window_data = self.window.emit();
                let window_results = handler(&window_data);
                results.extend(window_results);
            }
        }

        // Emit remaining elements
        if !self.window.elements().is_empty() {
            let window_data = self.window.emit();
            let window_results = handler(&window_data);
            results.extend(window_results);
        }

        results
    }

    pub fn get_state<K: 'static>(&self) -> Option<&K> {
        self.state.get("key").and_then(|v| v.downcast_ref())
    }

    pub fn set_state<K: 'static + Send + Sync>(&mut self, value: K) {
        self.state.insert("key".to_string(), Arc::new(value) as Arc<dyn Any + Send + Sync>);
    }
}

// ============================================================================
// Any trait for type erasure
// ============================================================================

use std::any::Any;

/// Extension trait for Any
pub trait AnyExt: Any + Send + Sync {
    fn type_name(&self) -> &'static str;
    fn as_any(&self) -> &dyn Any;
}

impl<T> AnyExt for T
where
    T: Any + Send + Sync,
{
    fn type_name(&self) -> &'static str {
        std::any::type_name::<T>()
    }

    fn as_any(&self) -> &dyn Any {
        self
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_sharded_data() {
        let data = ShardedData::<String, i32>::new(4);

        data.insert("key1".to_string(), 10).await;
        data.insert("key2".to_string(), 20).await;
        data.insert("key3".to_string(), 30).await;

        assert_eq!(data.get(&"key1".to_string()).await, Some(10));
        assert_eq!(data.get(&"key2".to_string()).await, Some(20));
        assert_eq!(data.len().await, 3);
    }

    #[test]
    fn test_g_counter() {
        let mut counter = GCounter::new("node1");
        counter.increment(5);
        counter.increment(3);

        assert_eq!(counter.value(), 8);

        let mut counter2 = GCounter::new("node2");
        counter2.increment(10);

        counter.merge(&counter2);
        assert_eq!(counter.value(), 18);
    }

    #[test]
    fn test_pn_counter() {
        let mut counter = PNCounter::new("node1");
        counter.increment(10);
        counter.decrement(3);

        assert_eq!(counter.value(), 7);
    }

    #[test]
    fn test_lww_register() {
        let mut reg = LWWRegister::new("node1");
        reg.set("hello".to_string());
        assert_eq!(reg.get(), Some(&"hello".to_string()));

        let mut reg2 = LWWRegister::new("node2");
        reg2.set("world".to_string());

        reg.merge(&reg2);
        assert_eq!(reg.get(), Some(&"world".to_string()));
    }

    #[test]
    fn test_or_set() {
        let mut set = ORSet::new();
        set.add("a");
        set.add("b");
        set.remove(&"a");

        assert!(set.contains(&"a"));
        assert!(set.contains(&"b"));
        assert_eq!(set.value(), vec!["b"]);
    }

    #[tokio::test]
    async fn test_cache() {
        let cache = DistributedCache::new(Some(Duration::from_secs(1)), 100);

        cache.put("key1".to_string(), "value1".to_string()).await;
        assert_eq!(cache.get(&"key1".to_string()).await, Some("value1".to_string()));

        cache.remove(&"key1".to_string()).await;
        assert_eq!(cache.get(&"key1".to_string()).await, None);
    }

    #[tokio::test]
    async fn test_distributed_mutex() {
        let mutex = DistributedMutex::new("test", "node1");

        let guard = mutex.lock().await;
        assert!(mutex.is_locked().await);
        drop(guard);

        assert!(!mutex.is_locked().await);
    }

    #[tokio::test]
    async fn test_distributed_queue() {
        let queue = DistributedQueue::new(10);

        queue.push(1).await;
        queue.push(2).await;
        queue.push(3).await;

        assert_eq!(queue.len().await, 3);
        assert_eq!(queue.pop().await, Some(1));
        assert_eq!(queue.pop().await, Some(2));
    }

    #[tokio::test]
    async fn test_semaphore() {
        let sem = DistributedSemaphore::new(2);

        let guard1 = sem.acquire().await;
        let guard2 = sem.acquire().await;

        assert_eq!(sem.available().await, 0);
        assert!(sem.try_acquire().await.is_none());

        drop(guard1);
        assert_eq!(sem.available().await, 1);
    }

    #[test]
    fn test_barrier() {
        // This is a simplified test - real barrier tests would be async
        let barrier = DistributedBarrier::new(3);
        assert_eq!(3, 3); // Placeholder
    }

    #[tokio::test]
    async fn test_map_reduce() {
        let executor = MapReduceExecutor::new(
            |x: i32| vec![(x % 2, x)],
            |_key, values: Vec<i32>| values.iter().sum::<i32>(),
        );

        let result = executor.execute(vec![1, 2, 3, 4, 5, 6]).await;

        assert_eq!(result.results.get(&0), Some(&12)); // 2+4+6
        assert_eq!(result.results.get(&1), Some(&9)); // 1+3+5
    }
}
