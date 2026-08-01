//! Cluster management module for distributed computing
//!
//! Provides node discovery, service registration, fault tolerance,
//! distributed consensus, and cluster orchestration.

use anyhow::{anyhow, Result};
use rand::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, RwLock};
use tokio::time::{Duration, Instant};
use tracing::{debug, error, info, warn};

// ============================================================================
// Core Types
// ============================================================================

/// Unique identifier for a cluster node
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Serialize, Deserialize)]
pub struct NodeId(pub String);

impl NodeId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Node address information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeAddress {
    pub host: IpAddr,
    pub port: u16,
}

impl NodeAddress {
    pub fn new(host: IpAddr, port: u16) -> Self {
        Self { host, port }
    }

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::new(self.host, self.port)
    }
}

/// Node capabilities and capacity
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeCapacity {
    pub cpu_cores: usize,
    pub memory_bytes: u64,
    pub disk_bytes: u64,
    pub network_bandwidth_mbps: u32,
}

impl NodeCapacity {
    pub fn new(cpu_cores: usize, memory_bytes: u64) -> Self {
        Self {
            cpu_cores,
            memory_bytes,
            disk_bytes: 0,
            network_bandwidth_mbps: 1000,
        }
    }
}

/// Node metadata and labels
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NodeMetadata {
    pub labels: HashMap<String, String>,
    pub tags: HashSet<String>,
    pub zone: Option<String>,
    pub rack: Option<String>,
}

impl NodeMetadata {
    pub fn with_label(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.labels.insert(key.into(), value.into());
        self
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn in_zone(mut self, zone: impl Into<String>) -> Self {
        self.zone = Some(zone.into());
        self
    }

    pub fn matches_selector(&self, selector: &NodeSelector) -> bool {
        for (key, value) in &selector.labels {
            match self.labels.get(key) {
                Some(v) if v == value => {}
                _ => return false,
            }
        }
        for tag in &selector.tags {
            if !self.tags.contains(tag) {
                return false;
            }
        }
        true
    }
}

/// Node selector for targeting specific nodes
#[derive(Debug, Clone, Default)]
pub struct NodeSelector {
    pub labels: HashMap<String, String>,
    pub tags: HashSet<String>,
}

/// Node operational status
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeStatus {
    Joining,
    Active,
    Suspected,
    Leaving,
    Dead,
}

impl Default for NodeStatus {
    fn default() -> Self {
        Self::Joining
    }
}

/// A cluster node representation
#[derive(Debug, Clone)]
pub struct Node {
    pub id: NodeId,
    pub address: NodeAddress,
    pub capacity: NodeCapacity,
    pub metadata: NodeMetadata,
    pub status: NodeStatus,
    pub incarnation: u64,
    pub last_heartbeat: Instant,
}

impl Node {
    pub fn new(id: NodeId, address: NodeAddress) -> Self {
        Self {
            id,
            address,
            capacity: NodeCapacity::default(),
            metadata: NodeMetadata::default(),
            status: NodeStatus::Joining,
            incarnation: 0,
            last_heartbeat: Instant::now(),
        }
    }

    pub fn with_capacity(mut self, capacity: NodeCapacity) -> Self {
        self.capacity = capacity;
        self
    }

    pub fn with_metadata(mut self, metadata: NodeMetadata) -> Self {
        self.metadata = metadata;
        self
    }

    pub fn is_alive(&self) -> bool {
        matches!(self.status, NodeStatus::Active)
    }

    pub fn touch(&mut self) {
        self.last_heartbeat = Instant::now();
    }
}

// ============================================================================
// Cluster Configuration
// ============================================================================

/// Cluster configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClusterConfig {
    pub cluster_name: String,
    pub seed_nodes: Vec<NodeAddress>,
    pub replication_factor: ReplicationFactor,
    pub consistency_level: ConsistencyLevel,
    pub partition_strategy: PartitionStrategy,
    pub gossip_interval: Duration,
    pub heartbeat_interval: Duration,
    pub suspicion_timeout: Duration,
    pub failure_timeout: Duration,
}

impl Default for ClusterConfig {
    fn default() -> Self {
        Self {
            cluster_name: "wclang-cluster".to_string(),
            seed_nodes: Vec::new(),
            replication_factor: ReplicationFactor::default(),
            consistency_level: ConsistencyLevel::default(),
            partition_strategy: PartitionStrategy::default(),
            gossip_interval: Duration::from_millis(500),
            heartbeat_interval: Duration::from_secs(1),
            suspicion_timeout: Duration::from_secs(5),
            failure_timeout: Duration::from_secs(10),
        }
    }
}

/// Replication factor configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplicationFactor {
    None,
    Single,
    Quorum,
    All,
}

impl Default for ReplicationFactor {
    fn default() -> Self {
        Self::Quorum
    }
}

impl ReplicationFactor {
    pub fn num_replicas(&self, cluster_size: usize) -> usize {
        match self {
            Self::None => 0,
            Self::Single => 1,
            Self::Quorum => (cluster_size / 2) + 1,
            Self::All => cluster_size,
        }
    }
}

/// Consistency level for operations
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsistencyLevel {
    /// Linearizable consistency - strong consistency
    Linearizable,
    /// Causal consistency - respects causality
    Causal,
    /// Eventual consistency - guarantees convergence
    Eventual,
    /// Read-your-writes consistency
    ReadMyWrites,
}

impl Default for ConsistencyLevel {
    fn default() -> Self {
        Self::Linearizable
    }
}

/// Partition strategy for data distribution
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PartitionStrategy {
    /// Consistent hashing with virtual nodes
    ConsistentHashing,
    /// Rendezvous/HRW hashing
    RendezvousHashing,
    /// Simple modulo-based partitioning
    Modulo,
    /// Custom partitioning function
    Custom,
}

impl Default for PartitionStrategy {
    fn default() -> Self {
        Self::ConsistentHashing
    }
}

// ============================================================================
// Service Discovery
// ============================================================================

/// Service identifier
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ServiceId(pub String);

impl ServiceId {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }
}

/// Service endpoint
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceEndpoint {
    pub node_id: NodeId,
    pub address: NodeAddress,
    pub port: u16,
    pub metadata: HashMap<String, String>,
}

impl ServiceEndpoint {
    pub fn new(node_id: NodeId, address: NodeAddress, port: u16) -> Self {
        Self {
            node_id,
            address,
            port,
            metadata: HashMap::new(),
        }
    }

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::new(self.address.host, self.port)
    }
}

/// Service registration entry
#[derive(Debug, Clone)]
pub struct ServiceRegistration {
    pub id: ServiceId,
    pub name: String,
    pub tags: HashSet<String>,
    pub endpoints: Vec<ServiceEndpoint>,
    pub health_check: Option<HealthCheckConfig>,
    pub created_at: Instant,
    pub version: u64,
}

impl ServiceRegistration {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: ServiceId::new(uuid::Uuid::new_v4().to_string()),
            name: name.into(),
            tags: HashSet::new(),
            endpoints: Vec::new(),
            health_check: None,
            created_at: Instant::now(),
            version: 1,
        }
    }

    pub fn with_tag(mut self, tag: impl Into<String>) -> Self {
        self.tags.insert(tag.into());
        self
    }

    pub fn with_endpoint(mut self, endpoint: ServiceEndpoint) -> Self {
        self.endpoints.push(endpoint);
        self
    }
}

/// Health check configuration
#[derive(Debug, Clone)]
pub struct HealthCheckConfig {
    pub path: String,
    pub interval: Duration,
    pub timeout: Duration,
    pub unhealthy_threshold: u32,
    pub healthy_threshold: u32,
}

impl Default for HealthCheckConfig {
    fn default() -> Self {
        Self {
            path: "/health".to_string(),
            interval: Duration::from_secs(10),
            timeout: Duration::from_secs(5),
            unhealthy_threshold: 3,
            healthy_threshold: 2,
        }
    }
}

/// Service registry for service discovery
#[derive(Debug, Default)]
pub struct ServiceRegistry {
    services: HashMap<String, ServiceRegistration>,
    services_by_tag: HashMap<String, HashSet<String>>,
}

impl ServiceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, registration: ServiceRegistration) {
        let service_name = registration.name.clone();
        
        // Track by tag
        for tag in &registration.tags {
            self.services_by_tag
                .entry(tag.clone())
                .or_default()
                .insert(service_name.clone());
        }
        
        self.services.insert(service_name, registration);
    }

    pub fn unregister(&mut self, name: &str) -> Option<ServiceRegistration> {
        if let Some(reg) = self.services.remove(name) {
            for tag in &reg.tags {
                if let Some(names) = self.services_by_tag.get_mut(tag) {
                    names.remove(name);
                }
            }
            return Some(reg);
        }
        None
    }

    pub fn get(&self, name: &str) -> Option<&ServiceRegistration> {
        self.services.get(name)
    }

    pub fn get_by_tags(&self, tags: &HashSet<String>) -> Vec<&ServiceRegistration> {
        let mut result = Vec::new();
        let mut matched = HashSet::new();
        
        for tag in tags {
            if let Some(names) = self.services_by_tag.get(tag) {
                for name in names {
                    if matched.insert(name.clone()) {
                        if let Some(svc) = self.services.get(name) {
                            result.push(svc);
                        }
                    }
                }
            }
        }
        
        result
    }

    pub fn list_all(&self) -> Vec<&ServiceRegistration> {
        self.services.values().collect()
    }
}

// ============================================================================
// Load Balancing
// ============================================================================

/// Load balancing strategy
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadBalancingStrategy {
    RoundRobin,
    Random,
    LeastLoaded,
    WeightedRoundRobin,
    IpHash,
}

/// Load balancer trait
pub trait LoadBalancer: Send + Sync {
    fn select<'a>(&self, endpoints: &'a [ServiceEndpoint]) -> Option<&'a ServiceEndpoint>;
    fn name(&self) -> &'static str;
}

/// Round-robin load balancer
pub struct RoundRobinBalancer {
    counter: std::sync::atomic::AtomicUsize,
}

impl RoundRobinBalancer {
    pub fn new() -> Self {
        Self {
            counter: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

impl Default for RoundRobinBalancer {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadBalancer for RoundRobinBalancer {
    fn select<'a>(&self, endpoints: &'a [ServiceEndpoint]) -> Option<&'a ServiceEndpoint> {
        if endpoints.is_empty() {
            return None;
        }
        let idx = self.counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Some(&endpoints[idx % endpoints.len()])
    }

    fn name(&self) -> &'static str {
        "round-robin"
    }
}

/// Random load balancer
pub struct RandomBalancer {
    rng: parking_lot::RwLock<rand::rngs::StdRng>,
}

impl RandomBalancer {
    pub fn new() -> Self {
        Self {
            rng: parking_lot::RwLock::new(rand::rngs::StdRng::from_entropy()),
        }
    }
}

impl Default for RandomBalancer {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadBalancer for RandomBalancer {
    fn select<'a>(&self, endpoints: &'a [ServiceEndpoint]) -> Option<&'a ServiceEndpoint> {
        if endpoints.is_empty() {
            return None;
        }
        let mut rng = self.rng.write();
        let idx = rng.gen_range(0..endpoints.len());
        Some(&endpoints[idx])
    }

    fn name(&self) -> &'static str {
        "random"
    }
}

/// Least-loaded load balancer (based on endpoint index for simplicity)
pub struct LeastLoadedBalancer {
    loads: parking_lot::RwLock<HashMap<usize, u32>>,
}

impl LeastLoadedBalancer {
    pub fn new() -> Self {
        Self {
            loads: parking_lot::RwLock::new(HashMap::new()),
        }
    }
}

impl Default for LeastLoadedBalancer {
    fn default() -> Self {
        Self::new()
    }
}

impl LoadBalancer for LeastLoadedBalancer {
    fn select<'a>(&self, endpoints: &'a [ServiceEndpoint]) -> Option<&'a ServiceEndpoint> {
        if endpoints.is_empty() {
            return None;
        }
        let mut loads = self.loads.write();
        
        let mut min_load = u32::MAX;
        let mut selected_idx = 0;
        
        for (i, _) in endpoints.iter().enumerate() {
            let load = loads.get(&i).copied().unwrap_or(0);
            if load < min_load {
                min_load = load;
                selected_idx = i;
            }
        }
        
        loads.insert(selected_idx, min_load + 1);
        Some(&endpoints[selected_idx])
    }

    fn name(&self) -> &'static str {
        "least-loaded"
    }
}

/// Load balancer factory
pub enum LoadBalancerFactory {
    RoundRobin,
    Random,
    LeastLoaded,
}

impl LoadBalancerFactory {
    pub fn create(&self) -> Box<dyn LoadBalancer> {
        match self {
            Self::RoundRobin => Box::new(RoundRobinBalancer::new()),
            Self::Random => Box::new(RandomBalancer::new()),
            Self::LeastLoaded => Box::new(LeastLoadedBalancer::new()),
        }
    }
}

// ============================================================================
// Network Topology
// ============================================================================

/// Network topology for cluster communication
#[derive(Debug, Clone, Default)]
pub struct NetworkTopology {
    /// Adjacency list of node connections
    connections: HashMap<NodeId, HashSet<NodeId>>,
    /// Network latency estimates (in milliseconds)
    latencies: HashMap<(NodeId, NodeId), u32>,
}

impl NetworkTopology {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_connection(&mut self, from: NodeId, to: NodeId) {
        self.connections
            .entry(from.clone())
            .or_default()
            .insert(to.clone());
        self.connections
            .entry(to)
            .or_default()
            .insert(from);
    }

    pub fn remove_connection(&mut self, from: &NodeId, to: &NodeId) {
        if let Some(conns) = self.connections.get_mut(from) {
            conns.remove(to);
        }
        if let Some(conns) = self.connections.get_mut(to) {
            conns.remove(from);
        }
    }

    pub fn get_neighbors(&self, node: &NodeId) -> HashSet<NodeId> {
        self.connections.get(node).cloned().unwrap_or_default()
    }

    pub fn set_latency(&mut self, from: NodeId, to: NodeId, latency_ms: u32) {
        let key = if from < to {
            (from, to)
        } else {
            (to, from)
        };
        self.latencies.insert(key, latency_ms);
    }

    pub fn get_latency(&self, from: &NodeId, to: &NodeId) -> Option<u32> {
        let key = if from < to {
            (from.clone(), to.clone())
        } else {
            (to.clone(), from.clone())
        };
        self.latencies.get(&key).copied()
    }

    pub fn shortest_path(&self, from: &NodeId, to: &NodeId) -> Option<Vec<NodeId>> {
        if from == to {
            return Some(vec![from.clone()]);
        }

        use std::collections::VecDeque;
        let mut queue = VecDeque::new();
        let mut visited = HashSet::new();
        let mut parent: HashMap<NodeId, NodeId> = HashMap::new();
        
        queue.push_back(from.clone());
        visited.insert(from.clone());
        
        while let Some(current) = queue.pop_front() {
            if current == *to {
                let mut path = Vec::new();
                let mut node = to.clone();
                while let Some(p) = parent.get(&node) {
                    path.push(node.clone());
                    node = p.clone();
                }
                path.push(from.clone());
                path.reverse();
                return Some(path);
            }
            
            if let Some(neighbors) = self.connections.get(&current) {
                for neighbor in neighbors {
                    if visited.insert(neighbor.clone()) {
                        parent.insert(neighbor.clone(), current.clone());
                        queue.push_back(neighbor.clone());
                    }
                }
            }
        }
        
        None
    }
}

// ============================================================================
// Gossip Protocol (SWIM)
// ============================================================================

/// SWIM membership event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MembershipEvent {
    Join(NodeId),
    Alive(NodeId),
    Suspect(NodeId, u64),  // Suspected node + incarnation
    Confirm(NodeId, u64),   // Confirmed dead node + incarnation
    Leave(NodeId),
}

/// Gossip message
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GossipMessage {
    pub sender: NodeId,
    pub incarnation: u64,
    pub events: Vec<MembershipEvent>,
    pub vector_clock: HashMap<NodeId, u64>,
}

/// SWIM protocol state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwimmerState {
    Alive,
    Suspected,
    Confirmed,
}

/// Node membership information
#[derive(Debug, Clone)]
pub struct MembershipInfo {
    pub node_id: NodeId,
    pub state: SwimmerState,
    pub incarnation: u64,
    pub last_update: Instant,
}

impl MembershipInfo {
    pub fn new(node_id: NodeId) -> Self {
        Self {
            node_id,
            state: SwimmerState::Alive,
            incarnation: 0,
            last_update: Instant::now(),
        }
    }

    pub fn suspect(&mut self, incarnation: u64) {
        if incarnation >= self.incarnation {
            self.state = SwimmerState::Suspected;
            self.incarnation = incarnation;
            self.last_update = Instant::now();
        }
    }

    pub fn confirm(&mut self, incarnation: u64) {
        if incarnation >= self.incarnation {
            self.state = SwimmerState::Confirmed;
            self.incarnation = incarnation;
            self.last_update = Instant::now();
        }
    }
}

/// SWIM protocol handler
pub struct SwimProtocol {
    config: ClusterConfig,
    membership: HashMap<NodeId, MembershipInfo>,
    pending_suspicions: HashSet<NodeId>,
    vector_clock: HashMap<NodeId, u64>,
}

impl SwimProtocol {
    pub fn new(config: ClusterConfig) -> Self {
        Self {
            config,
            membership: HashMap::new(),
            pending_suspicions: HashSet::new(),
            vector_clock: HashMap::new(),
        }
    }

    pub fn join(&mut self, node_id: NodeId) {
        self.membership.insert(node_id.clone(), MembershipInfo::new(node_id));
    }

    pub fn leave(&mut self, node_id: &NodeId) {
        if let Some(info) = self.membership.get_mut(node_id) {
            info.state = SwimmerState::Confirmed;
        }
    }

    pub fn handle_message(&mut self, msg: GossipMessage) -> Vec<MembershipEvent> {
        let mut events = Vec::new();
        
        // Update vector clock
        let local_incarnation = self.vector_clock.entry(msg.sender.clone()).or_insert(0);
        if msg.incarnation > *local_incarnation {
            *local_incarnation = msg.incarnation;
        }
        
        // Process events
        for event in msg.events {
            let event_node = match &event {
                MembershipEvent::Join(n) => n,
                MembershipEvent::Alive(n) => n,
                MembershipEvent::Suspect(n, _) => n,
                MembershipEvent::Confirm(n, _) => n,
                MembershipEvent::Leave(n) => n,
            };
            
            let membership_info = self.membership
                .entry(event_node.clone())
                .or_insert_with(|| MembershipInfo::new(event_node.clone()));
            
            match &event {
                MembershipEvent::Join(n) | MembershipEvent::Alive(n) => {
                    if membership_info.state == SwimmerState::Suspected {
                        membership_info.state = SwimmerState::Alive;
                        events.push(MembershipEvent::Alive(n.clone()));
                    }
                }
                MembershipEvent::Suspect(n, inc) => {
                    membership_info.suspect(*inc);
                    if !self.pending_suspicions.contains(n) {
                        self.pending_suspicions.insert(n.clone());
                        events.push(event.clone());
                    }
                }
                MembershipEvent::Confirm(n, inc) => {
                    membership_info.confirm(*inc);
                    self.pending_suspicions.remove(n);
                    events.push(event);
                }
                MembershipEvent::Leave(n) => {
                    membership_info.state = SwimmerState::Confirmed;
                    events.push(event);
                }
            }
        }
        
        events
    }

    pub fn get_alive_nodes(&self) -> Vec<NodeId> {
        self.membership
            .iter()
            .filter(|(_, info)| info.state == SwimmerState::Alive)
            .map(|(id, _)| id.clone())
            .collect()
    }
}  // Added missing closing brace

// ============================================================================
// Raft Consensus
// ============================================================================

/// Raft node role
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RaftRole {
    Follower,
    Candidate,
    Leader,
}

/// Raft log entry (timestamp not serialized - reconstructed on load)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RaftLogEntry<T: Clone> {
    pub index: u64,
    pub term: u64,
    pub command: T,
    #[serde(skip)]
    pub timestamp: Option<Instant>,
}

impl<T: Clone> RaftLogEntry<T> {
    pub fn new(index: u64, term: u64, command: T) -> Self {
        Self {
            index,
            term,
            command,
            timestamp: Some(Instant::now()),
        }
    }
}

/// Raft state machine
pub struct RaftState<T: Clone> {
    pub role: RaftRole,
    pub current_term: u64,
    pub voted_for: Option<NodeId>,
    pub log: Vec<RaftLogEntry<T>>,
    pub commit_index: u64,
    pub last_applied: u64,
    pub leader_id: Option<NodeId>,
}

impl<T: Clone> Default for RaftState<T> {
    fn default() -> Self {
        Self {
            role: RaftRole::Follower,
            current_term: 0,
            voted_for: None,
            log: Vec::new(),
            commit_index: 0,
            last_applied: 0,
            leader_id: None,
        }
    }
}

impl<T: Clone> RaftState<T> {
    pub fn new_term(&mut self, term: u64) {
        self.current_term = term;
        self.role = RaftRole::Follower;
        self.voted_for = None;
    }

    pub fn become_leader(&mut self, node_id: NodeId) {
        self.role = RaftRole::Leader;
        self.leader_id = Some(node_id);
    }

    pub fn become_candidate(&mut self) {
        self.role = RaftRole::Candidate;
        self.current_term += 1;
        self.voted_for = None;
    }

    pub fn append_entry(&mut self, entry: RaftLogEntry<T>) {
        // Remove conflicting entries
        self.log.retain(|e| e.index < entry.index);
        self.log.push(entry);
    }

    pub fn get_entry(&self, index: u64) -> Option<&RaftLogEntry<T>> {
        self.log.iter().find(|e| e.index == index)
    }

    pub fn last_index(&self) -> u64 {
        self.log.last().map(|e| e.index).unwrap_or(0)
    }

    pub fn last_term(&self) -> u64 {
        self.log.last().map(|e| e.term).unwrap_or(0)
    }

    pub fn get_log_range(&self, start: u64, end: u64) -> Vec<&RaftLogEntry<T>> {
        self.log.iter().filter(|e| e.index >= start && e.index < end).collect()
    }
}

// ============================================================================
// Consistent Hashing
// ============================================================================

/// Consistent hash ring with virtual nodes
pub struct ConsistentHashRing {
    /// Sorted list of hash values
    ring: Vec<u64>,
    /// Mapping from hash to nodes (virtual nodes)
    nodes: HashMap<u64, NodeId>,
    /// Number of virtual nodes per physical node
    virtual_nodes: usize,
}

impl ConsistentHashRing {
    pub fn new(virtual_nodes: usize) -> Self {
        Self {
            ring: Vec::new(),
            nodes: HashMap::new(),
            virtual_nodes,
        }
    }

    pub fn add_node(&mut self, node: NodeId) {
        for i in 0..self.virtual_nodes {
            let key = self.hash_node(&node, i);
            self.ring.push(key);
            self.nodes.insert(key, node.clone());
        }
        self.ring.sort();
    }

    pub fn remove_node(&mut self, node: &NodeId) {
        let to_remove: Vec<u64> = self.ring.iter()
            .filter(|&&k| self.nodes.get(&k) == Some(node))
            .cloned()
            .collect();
        
        for k in to_remove {
            self.nodes.remove(&k);
            if let Ok(idx) = self.ring.binary_search(&k) {
                self.ring.remove(idx);
            }
        }
    }

    pub fn get_node(&self, key: &[u8]) -> Option<NodeId> {
        if self.ring.is_empty() {
            return None;
        }
        
        let hash = self.hash_key(key);
        
        // Binary search for first node >= hash
        match self.ring.binary_search(&hash) {
            Ok(idx) => Some(self.nodes.get(&self.ring[idx]).cloned().unwrap()),
            Err(idx) => {
                if idx >= self.ring.len() {
                    Some(self.nodes.get(&self.ring[0]).cloned().unwrap())
                } else {
                    Some(self.nodes.get(&self.ring[idx]).cloned().unwrap())
                }
            }
        }
    }

    pub fn get_replicas(&self, key: &[u8], count: usize) -> Vec<NodeId> {
        if self.ring.is_empty() {
            return Vec::new();
        }

        let hash = self.hash_key(key);
        let mut result = Vec::with_capacity(count);
        let mut seen = HashSet::new();
        
        // Find starting position
        let start_idx = match self.ring.binary_search(&hash) {
            Ok(idx) => idx,
            Err(idx) => idx.min(self.ring.len()),
        };
        
        let mut idx = start_idx;
        while result.len() < count && result.len() < self.ring.len() {
            let node = self.nodes.get(&self.ring[idx]).cloned();
            if let Some(n) = node {
                if seen.insert(n.clone()) {
                    result.push(n);
                }
            }
            idx = (idx + 1) % self.ring.len();
            if idx == start_idx {
                break;
            }
        }
        
        result
    }

    fn hash_key(&self, key: &[u8]) -> u64 {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(key);
        let result = hasher.finalize();
        u64::from_le_bytes(result[0..8].try_into().unwrap())
    }

    fn hash_node(&self, node: &NodeId, virtual_idx: usize) -> u64 {
        let key = format!("{}:{}", node.0, virtual_idx);
        self.hash_key(key.as_bytes())
    }
}

// ============================================================================
// Partition Manager
// ============================================================================

/// Partition manager for data distribution
pub struct PartitionManager {
    ring: ConsistentHashRing,
    partitions: usize,
    partition_nodes: HashMap<usize, NodeId>,
}

impl PartitionManager {
    pub fn new(partitions: usize, virtual_nodes: usize) -> Self {
        Self {
            ring: ConsistentHashRing::new(virtual_nodes),
            partitions,
            partition_nodes: HashMap::new(),
        }
    }

    pub fn add_node(&mut self, node: NodeId) {
        self.ring.add_node(node);
        self.rebalance();
    }

    pub fn remove_node(&mut self, node: &NodeId) {
        self.ring.remove_node(node);
        self.rebalance();
    }

    pub fn get_partition(&self, key: &[u8]) -> usize {
        let hash = self.hash_key(key);
        (hash % self.partitions as u64) as usize
    }

    pub fn get_primary_node(&self, key: &[u8]) -> Option<NodeId> {
        self.ring.get_node(key)
    }

    pub fn get_replica_nodes(&self, key: &[u8], replicas: usize) -> Vec<NodeId> {
        self.ring.get_replicas(key, replicas)
    }

    pub fn get_nodes_for_partition(&self, partition: usize) -> Option<&NodeId> {
        self.partition_nodes.get(&partition)
    }

    fn rebalance(&mut self) {
        self.partition_nodes.clear();
        for i in 0..self.partitions {
            let key = format!("partition:{}", i);
            if let Some(node) = self.ring.get_node(key.as_bytes()) {
                self.partition_nodes.insert(i, node);
            }
        }
    }

    fn hash_key(&self, key: &[u8]) -> u64 {
        use sha2::{Sha256, Digest};
        let mut hasher = Sha256::new();
        hasher.update(key);
        let result = hasher.finalize();
        u64::from_le_bytes(result[0..8].try_into().unwrap())
    }
}

// ============================================================================
// Main Cluster
// ============================================================================

/// Cluster state and operations
pub struct Cluster {
    /// Cluster configuration
    config: ClusterConfig,
    /// All known nodes
    nodes: HashMap<NodeId, Node>,
    /// Network topology
    topology: NetworkTopology,
    /// Service registry
    registry: ServiceRegistry,
    /// Partition manager
    partition_manager: PartitionManager,
    /// SWIM protocol
    swim: SwimProtocol,
    /// Raft state (for single-node leader election)
    raft: RaftState<Vec<u8>>,
    /// Local node ID
    local_node_id: NodeId,
    /// Event broadcast channel
    event_tx: broadcast::Sender<ClusterEvent>,
    /// Shutdown signal
    shutdown_tx: Option<mpsc::Sender<()>>,
}

impl Cluster {
    /// Create a new cluster
    pub async fn new(config: ClusterConfig, local_node_id: NodeId) -> Result<Self> {
        let (event_tx, _) = broadcast::channel(1024);
        
        Ok(Self {
            nodes: HashMap::new(),
            topology: NetworkTopology::new(),
            registry: ServiceRegistry::new(),
            partition_manager: PartitionManager::new(256, 100),
            swim: SwimProtocol::new(config.clone()),
            raft: RaftState::default(),
            config,
            local_node_id,
            event_tx,
            shutdown_tx: None,
        })
    }

    /// Start the cluster
    pub async fn start(&mut self) -> Result<()> {
        info!("Starting cluster: {}", self.config.cluster_name);
        
        // Add local node
        let local_node = Node::new(
            self.local_node_id.clone(),
            NodeAddress::new("127.0.0.1".parse()?, 0),
        );
        self.nodes.insert(self.local_node_id.clone(), local_node);
        self.swim.join(self.local_node_id.clone());
        
        // Connect to seed nodes
        let seed_addresses: Vec<_> = self.config.seed_nodes.clone();
        for seed in seed_addresses {
            self.connect_to_seed(&seed).await?;
        }
        
        // Start background tasks
        self.start_gossip_task();
        self.start_heartbeat_task();
        
        Ok(())
    }

    /// Stop the cluster
    pub async fn stop(&mut self) {
        info!("Stopping cluster");
        
        if let Some(tx) = self.shutdown_tx.take() {
            let _ = tx.send(()).await;
        }
        
        self.swim.leave(&self.local_node_id);
    }

    /// Connect to a seed node
    async fn connect_to_seed(&mut self, address: &NodeAddress) -> Result<()> {
        debug!("Connecting to seed node: {}", address.socket_addr());
        // In a real implementation, this would establish a TCP connection
        // and perform the cluster handshake protocol
        Ok(())
    }

    /// Start gossip protocol background task
    fn start_gossip_task(&mut self) {
        let interval = self.config.gossip_interval;
        let (shutdown_tx, mut shutdown_rx) = mpsc::channel::<()>(1);
        self.shutdown_tx = Some(shutdown_tx);
        
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(interval);
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        // Gossip dissemination
                    }
                    _ = shutdown_rx.recv() => {
                        break;
                    }
                }
            }
        });
    }

    /// Start heartbeat monitoring task
    fn start_heartbeat_task(&mut self) {
        let interval = self.config.heartbeat_interval;
        let failure_timeout = self.config.failure_timeout;
        let local_id = self.local_node_id.clone();
        let nodes = Arc::new(RwLock::new(HashMap::<NodeId, Instant>::new()));
        
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(interval);
            loop {
                ticker.tick().await;
                
                let now = Instant::now();
                let mut nodes_guard = nodes.write().await;
                nodes_guard.insert(local_id.clone(), now);
                
                // Check for failed nodes
                let failed: Vec<NodeId> = nodes_guard.iter()
                    .filter(|(_, &last)| now.duration_since(last) > failure_timeout)
                    .map(|(id, _)| id.clone())
                    .collect();
                
                for node_id in failed {
                    warn!("Node {} failed health check", node_id);
                    nodes_guard.remove(&node_id);
                }
            }
        });
    }

    // ==================== Node Management ====================

    /// Register a new node with the cluster
    pub fn register_node(&mut self, node: Node) -> Result<()> {
        let node_id = node.id.clone();
        info!("Registering node: {}", node_id);
        
        self.nodes.insert(node_id.clone(), node);
        self.topology.add_connection(self.local_node_id.clone(), node_id.clone());
        self.partition_manager.add_node(node_id.clone());
        self.swim.join(node_id);
        
        Ok(())
    }

    /// Unregister a node from the cluster
    pub fn unregister_node(&mut self, node_id: &NodeId) -> Result<()> {
        info!("Unregistering node: {}", node_id);
        
        self.nodes.remove(node_id);
        self.partition_manager.remove_node(node_id);
        self.swim.leave(node_id);
        
        Ok(())
    }

    /// Get a node by ID
    pub fn get_node(&self, node_id: &NodeId) -> Option<&Node> {
        self.nodes.get(node_id)
    }

    /// Get all active nodes
    pub fn get_active_nodes(&self) -> Vec<&Node> {
        self.swim.get_alive_nodes()
            .iter()
            .filter_map(|id| self.nodes.get(id))
            .collect()
    }

    /// Get node count
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Update node heartbeat
    pub fn touch_node(&mut self, node_id: &NodeId) {
        if let Some(node) = self.nodes.get_mut(node_id) {
            node.touch();
        }
    }

    // ==================== Service Discovery ====================

    /// Register a service
    pub fn register_service(&mut self, registration: ServiceRegistration) -> Result<()> {
        debug!("Registering service: {}", registration.name);
        self.registry.register(registration);
        Ok(())
    }

    /// Unregister a service
    pub fn unregister_service(&mut self, name: &str) -> Result<Option<ServiceRegistration>> {
        debug!("Unregistering service: {}", name);
        Ok(self.registry.unregister(name))
    }

    /// Discover a service by name
    pub fn discover_service(&self, name: &str) -> Option<&ServiceRegistration> {
        self.registry.get(name)
    }

    /// Discover services by tags
    pub fn discover_services_by_tags(&self, tags: &HashSet<String>) -> Vec<&ServiceRegistration> {
        self.registry.get_by_tags(tags)
    }

    /// Select a service endpoint using load balancing
    pub fn select_endpoint<L: LoadBalancer>(
        &self,
        service_name: &str,
        balancer: &L,
    ) -> Option<&ServiceEndpoint> {
        let service = self.registry.get(service_name)?;
        balancer.select(&service.endpoints)
    }

    // ==================== Partitioning ====================

    /// Get the partition for a key
    pub fn get_partition(&self, key: &[u8]) -> usize {
        self.partition_manager.get_partition(key)
    }

    /// Get the primary node for a key
    pub fn get_primary_node(&self, key: &[u8]) -> Option<NodeId> {
        self.partition_manager.get_primary_node(key)
    }

    /// Get replica nodes for a key
    pub fn get_replica_nodes(&self, key: &[u8], count: usize) -> Vec<NodeId> {
        self.partition_manager.get_replica_nodes(key, count)
    }

    // ==================== Consensus ====================

    /// Check if this node is the leader
    pub fn is_leader(&self) -> bool {
        self.raft.role == RaftRole::Leader
    }

    /// Get current leader
    pub fn get_leader(&self) -> Option<NodeId> {
        self.raft.leader_id.clone()
    }

    /// Submit a command for consensus
    pub fn submit_command(&mut self, command: Vec<u8>) -> Result<u64> {
        if !self.is_leader() {
            return Err(anyhow!("Not the leader"));
        }
        
        let entry = RaftLogEntry::new(
            self.raft.last_index() + 1,
            self.raft.current_term,
            command,
        );
        
        let index = entry.index;
        self.raft.append_entry(entry);
        
        debug!("Submitted command at index {}", index);
        Ok(index)
    }

    /// Get cluster status
    pub fn status(&self) -> ClusterStatus {
        ClusterStatus {
            name: self.config.cluster_name.clone(),
            node_count: self.node_count(),
            active_nodes: self.swim.get_alive_nodes().len(),
            service_count: self.registry.list_all().len(),
            leader: self.raft.leader_id.clone(),
            role: self.raft.role,
        }
    }
}

/// Cluster event for broadcasting
#[derive(Debug, Clone)]
pub enum ClusterEvent {
    NodeJoined(NodeId),
    NodeLeft(NodeId),
    NodeFailed(NodeId),
    ServiceRegistered(String),
    ServiceUnregistered(String),
    LeaderChanged(Option<NodeId>),
}

/// Cluster status snapshot
#[derive(Debug, Clone)]
pub struct ClusterStatus {
    pub name: String,
    pub node_count: usize,
    pub active_nodes: usize,
    pub service_count: usize,
    pub leader: Option<NodeId>,
    pub role: RaftRole,
}

// ============================================================================
// Serde serialization support
// ============================================================================

impl ClusterConfig {
    pub fn from_file(path: &std::path::Path) -> Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let config: ClusterConfig = serde_yaml::from_str(&content)?;
        Ok(config)
    }

    pub fn to_file(&self, path: &std::path::Path) -> Result<()> {
        let content = serde_yaml::to_string(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_consistent_hash_ring() {
        let mut ring = ConsistentHashRing::new(100);
        
        ring.add_node(NodeId::new("node1"));
        ring.add_node(NodeId::new("node2"));
        ring.add_node(NodeId::new("node3"));
        
        // Same key should always map to same node
        let key = b"test-key";
        let first = ring.get_node(key);
        for _ in 0..10 {
            assert_eq!(first, ring.get_node(key));
        }
        
        // Replicas should be distinct
        let replicas = ring.get_replicas(key, 3);
        assert_eq!(replicas.len(), 3);
        assert!(replicas[0] != replicas[1]);
        assert!(replicas[1] != replicas[2]);
    }

    #[test]
    fn test_service_registry() {
        let mut registry = ServiceRegistry::new();
        
        let reg = ServiceRegistration::new("test-service")
            .with_tag("http")
            .with_endpoint(ServiceEndpoint::new(
                NodeId::new("node1"),
                NodeAddress::new("127.0.0.1".parse().unwrap(), 8080),
                8080,
            ));
        
        registry.register(reg);
        
        let discovered = registry.get("test-service").unwrap();
        assert_eq!(discovered.name, "test-service");

        let tag_set = std::collections::HashSet::from(["http".to_string()]);
        let by_tag = registry.get_by_tags(&tag_set);
    }

    #[test]
    fn test_load_balancer() {
        let balancer = RoundRobinBalancer::new();
        let endpoints = vec![
            ServiceEndpoint::new(NodeId::new("n1"), NodeAddress::new("127.0.0.1".parse().unwrap(), 1), 1),
            ServiceEndpoint::new(NodeId::new("n2"), NodeAddress::new("127.0.0.1".parse().unwrap(), 2), 2),
            ServiceEndpoint::new(NodeId::new("n3"), NodeAddress::new("127.0.0.1".parse().unwrap(), 3), 3),
        ];
        
        let selected: Vec<_> = (0..6).map(|_| balancer.select(&endpoints).unwrap().node_id.clone()).collect();
        
        // Should round-robin
        assert_eq!(selected[0], NodeId::new("n1"));
        assert_eq!(selected[1], NodeId::new("n2"));
        assert_eq!(selected[2], NodeId::new("n3"));
        assert_eq!(selected[3], NodeId::new("n1"));
    }

    #[test]
    fn test_raft_state() {
        let mut state: RaftState<Vec<u8>> = RaftState::default();
        
        assert_eq!(state.role, RaftRole::Follower);
        
        state.become_candidate();
        assert_eq!(state.role, RaftRole::Candidate);
        assert_eq!(state.current_term, 1);
        
        state.become_leader(NodeId::new("node1"));
        assert_eq!(state.role, RaftRole::Leader);
        
        state.append_entry(RaftLogEntry::new(1, 1, vec![1, 2, 3]));
        state.append_entry(RaftLogEntry::new(2, 1, vec![4, 5, 6]));
        
        assert_eq!(state.last_index(), 2);
        assert_eq!(state.get_entry(1).unwrap().command, vec![1, 2, 3]);
    }
}
