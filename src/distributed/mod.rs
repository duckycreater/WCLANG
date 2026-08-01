//! Distributed computing module for WClang
//!
//! This module provides distributed computing primitives including:
//! - Cluster management and service discovery
//! - Actor model for distributed message passing
//! - Distributed data structures (sharding, CRDTs, caching)
//!
//! # Architecture
//!
//! - [`cluster`] - Cluster management, node discovery, fault tolerance, and consensus
//! - [`actors`] - Actor model implementation with supervision and message passing
//! - [`data`] - Distributed data structures including sharding, CRDTs, and caching

pub mod actors;
pub mod cluster;
pub mod data;

// Re-export commonly used types
pub use cluster::{
    Cluster, ClusterConfig, NetworkTopology, Node, NodeId, ServiceRegistry, LoadBalancer,
    ReplicationFactor, ConsistencyLevel, PartitionStrategy, ServiceEndpoint,
};
pub use actors::{
    ActorSystem, ActorTrait, ActorRef, ActorId, ActorMailbox, Message, Tell, Ask,
    SupervisionStrategy, ActorPath,
};
pub use data::{
    ShardedData, ReplicatedData, CRDT, GCounter, PNCounter, GSet, TwoPSet, LWWRegister,
    ORSet, DistributedCache, DistributedMutex, DistributedQueue, DistributedRwLock,
    DistributedRwLockReadGuard, DistributedRwLockWriteGuard,
};
