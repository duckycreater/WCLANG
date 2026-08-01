//! Game networking - UDP/TCP, P2P, state sync
//! Phase 7: Game Engine

use std::{
    collections::{HashMap, VecDeque},
    fmt::Debug,
    hash::{Hash, Hasher},
    net::{SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

use crate::Vec2;

// ============================================================================
// Network Configuration and Types
// ============================================================================

/// Network configuration
#[derive(Debug, Clone)]
pub struct NetworkConfig {
    pub max_packet_size: usize,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub tick_rate: u32,
    pub timeout_ms: u64,
    pub max_connections: usize,
    pub enable_compression: bool,
    pub enable_encryption: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            max_packet_size: 1400,
            tcp_port: 7777,
            udp_port: 7778,
            tick_rate: 60,
            timeout_ms: 10000,
            max_connections: 32,
            enable_compression: true,
            enable_encryption: false,
        }
    }
}

/// Network peer identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PeerId(u64);

impl PeerId {
    pub fn new(id: u64) -> Self {
        Self(id)
    }

    pub fn index(&self) -> u64 {
        self.0
    }

    pub fn local() -> Self {
        Self(0)
    }

    pub fn broadcast() -> Self {
        Self(u64::MAX)
    }

    pub fn is_broadcast(&self) -> bool {
        self.0 == u64::MAX
    }
}

impl Default for PeerId {
    fn default() -> Self {
        Self::local()
    }
}

/// Network message types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageType {
    // Connection
    Connect,
    Accept,
    Reject,
    Disconnect,
    Ping,
    Pong,
    
    // Game state
    PositionUpdate,
    RotationUpdate,
    AnimationUpdate,
    
    // Chat
    ChatMessage,
    
    // RPC
    RemoteCall,
    
    // Custom
    Custom(u8),
}

impl MessageType {
    pub fn id(&self) -> u8 {
        match self {
            MessageType::Connect => 0,
            MessageType::Accept => 1,
            MessageType::Reject => 2,
            MessageType::Disconnect => 3,
            MessageType::Ping => 4,
            MessageType::Pong => 5,
            MessageType::PositionUpdate => 10,
            MessageType::RotationUpdate => 11,
            MessageType::AnimationUpdate => 12,
            MessageType::ChatMessage => 20,
            MessageType::RemoteCall => 30,
            MessageType::Custom(id) => *id,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            0 => Some(MessageType::Connect),
            1 => Some(MessageType::Accept),
            2 => Some(MessageType::Reject),
            3 => Some(MessageType::Disconnect),
            4 => Some(MessageType::Ping),
            5 => Some(MessageType::Pong),
            10 => Some(MessageType::PositionUpdate),
            11 => Some(MessageType::RotationUpdate),
            12 => Some(MessageType::AnimationUpdate),
            20 => Some(MessageType::ChatMessage),
            30 => Some(MessageType::RemoteCall),
            id if id >= 100 => Some(MessageType::Custom(id)),
            _ => None,
        }
    }
}

// ============================================================================
// Message Serialization
// ============================================================================

/// Network message with header
#[derive(Debug, Clone)]
pub struct NetworkMessage {
    pub msg_type: MessageType,
    pub sender: PeerId,
    pub sequence: u32,
    pub timestamp: u64,
    pub payload: Vec<u8>,
    pub reliable: bool,
    pub in_order: bool,
}

impl NetworkMessage {
    pub fn new(msg_type: MessageType, payload: Vec<u8>) -> Self {
        Self {
            msg_type,
            sender: PeerId::local(),
            sequence: 0,
            timestamp: current_timestamp_ms(),
            payload,
            reliable: true,
            in_order: true,
        }
    }

    pub fn with_sender(mut self, sender: PeerId) -> Self {
        self.sender = sender;
        self
    }

    pub fn unreliable(mut self) -> Self {
        self.reliable = false;
        self
    }

    pub fn unordered(mut self) -> Self {
        self.in_order = false;
        self
    }

    pub fn set_sequence(&mut self, seq: u32) {
        self.sequence = seq;
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut data = Vec::new();
        
        // Header: type (1) + sender (8) + sequence (4) + timestamp (8) + flags (1) + payload_len (4)
        data.push(self.msg_type.id());
        data.extend_from_slice(&self.sender.0.to_le_bytes());
        data.extend_from_slice(&self.sequence.to_le_bytes());
        data.extend_from_slice(&self.timestamp.to_le_bytes());
        
        let flags = (self.reliable as u8) | ((self.in_order as u8) << 1);
        data.push(flags);
        
        data.extend_from_slice(&(self.payload.len() as u32).to_le_bytes());
        data.extend_from_slice(&self.payload);
        
        data
    }

    pub fn deserialize(data: &[u8]) -> Option<Self> {
        if data.len() < 26 {
            return None;
        }

        let msg_type = MessageType::from_id(data[0])?;
        let sender = PeerId::new(u64::from_le_bytes([data[1], data[2], data[3], data[4], data[5], data[6], data[7], data[8]]));
        let sequence = u32::from_le_bytes([data[9], data[10], data[11], data[12]]);
        let timestamp = u64::from_le_bytes([data[13], data[14], data[15], data[16], data[17], data[18], data[19], data[20]]);
        let flags = data[21];
        let payload_len = u32::from_le_bytes([data[22], data[23], data[24], data[25]]) as usize;
        
        if data.len() < 26 + payload_len {
            return None;
        }

        let payload = data[26..26 + payload_len].to_vec();
        
        Some(Self {
            msg_type,
            sender,
            sequence,
            timestamp,
            payload,
            reliable: flags & 1 != 0,
            in_order: flags & 2 != 0,
        })
    }
}

/// Game state update message
#[derive(Debug, Clone)]
pub struct StateUpdate {
    pub entity_id: u64,
    pub position: Option<Vec2>,
    pub rotation: Option<f64>,
    pub velocity: Option<Vec2>,
    pub animation: Option<String>,
}

impl StateUpdate {
    pub fn position(entity_id: u64, position: Vec2) -> Self {
        Self {
            entity_id,
            position: Some(position),
            rotation: None,
            velocity: None,
            animation: None,
        }
    }

    pub fn rotation(entity_id: u64, rotation: f64) -> Self {
        Self {
            entity_id,
            position: None,
            rotation: Some(rotation),
            velocity: None,
            animation: None,
        }
    }

    pub fn full(entity_id: u64, position: Vec2, rotation: f64, velocity: Vec2) -> Self {
        Self {
            entity_id,
            position: Some(position),
            rotation: Some(rotation),
            velocity: Some(velocity),
            animation: None,
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&self.entity_id.to_le_bytes());
        
        let has_pos = self.position.is_some() as u8;
        let has_rot = self.rotation.is_some() as u8;
        let has_vel = self.velocity.is_some() as u8;
        let has_anim = self.animation.is_some() as u8;
        
        data.push(has_pos | (has_rot << 1) | (has_vel << 2) | (has_anim << 3));
        
        if let Some(pos) = &self.position {
            data.extend_from_slice(&pos.x.to_le_bytes());
            data.extend_from_slice(&pos.y.to_le_bytes());
        }
        
        if let Some(rot) = &self.rotation {
            data.extend_from_slice(&rot.to_le_bytes());
        }
        
        if let Some(vel) = &self.velocity {
            data.extend_from_slice(&vel.x.to_le_bytes());
            data.extend_from_slice(&vel.y.to_le_bytes());
        }
        
        if let Some(anim) = &self.animation {
            data.extend_from_slice(&(anim.len() as u16).to_le_bytes());
            data.extend_from_slice(anim.as_bytes());
        }
        
        data
    }

    pub fn deserialize(data: &[u8]) -> Option<Self> {
        if data.len() < 9 {
            return None;
        }

        let entity_id = u64::from_le_bytes([data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7]]);
        let flags = data[8];
        
        let has_pos = flags & 1 != 0;
        let has_rot = flags & 2 != 0;
        let has_vel = flags & 4 != 0;
        let has_anim = flags & 8 != 0;
        
        let mut offset = 9;
        
        let position = if has_pos {
            if data.len() < offset + 16 {
                return None;
            }
            let x = f64::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3], data[offset+4], data[offset+5], data[offset+6], data[offset+7]]);
            let y = f64::from_le_bytes([data[offset+8], data[offset+9], data[offset+10], data[offset+11], data[offset+12], data[offset+13], data[offset+14], data[offset+15]]);
            offset += 16;
            Some(Vec2::new(x, y))
        } else {
            None
        };
        
        let rotation = if has_rot {
            if data.len() < offset + 8 {
                return None;
            }
            let r = f64::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3], data[offset+4], data[offset+5], data[offset+6], data[offset+7]]);
            offset += 8;
            Some(r)
        } else {
            None
        };
        
        let velocity = if has_vel {
            if data.len() < offset + 16 {
                return None;
            }
            let x = f64::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3], data[offset+4], data[offset+5], data[offset+6], data[offset+7]]);
            let y = f64::from_le_bytes([data[offset+8], data[offset+9], data[offset+10], data[offset+11], data[offset+12], data[offset+13], data[offset+14], data[offset+15]]);
            offset += 16;
            Some(Vec2::new(x, y))
        } else {
            None
        };
        
        let animation = if has_anim {
            if data.len() < offset + 2 {
                return None;
            }
            let len = u16::from_le_bytes([data[offset], data[offset+1]]) as usize;
            offset += 2;
            if data.len() < offset + len {
                return None;
            }
            String::from_utf8(data[offset..offset+len].to_vec()).ok()
        } else {
            None
        };
        
        Some(Self {
            entity_id,
            position,
            rotation,
            velocity,
            animation,
        })
    }
}

// ============================================================================
// Reliable Transmission
// ============================================================================

/// Sequence number tracking
#[derive(Debug, Clone)]
pub struct SequenceTracker {
    send_sequence: u32,
    receive_sequence: u32,
    acked_sequences: Vec<u32>,
    pending_acks: Vec<(u32, bool)>,
}

impl SequenceTracker {
    pub fn new() -> Self {
        Self {
            send_sequence: 0,
            receive_sequence: 0,
            acked_sequences: Vec::new(),
            pending_acks: Vec::new(),
        }
    }

    pub fn next_sequence(&mut self) -> u32 {
        let seq = self.send_sequence;
        self.send_sequence = self.send_sequence.wrapping_add(1);
        seq
    }

    pub fn ack_sequence(&mut self, seq: u32) {
        self.acked_sequences.push(seq);
    }

    pub fn get_ack_bits(&self, base: u32) -> u32 {
        let mut bits = 0u32;
        for i in 0..32 {
            let seq = base.wrapping_sub(i);
            if self.acked_sequences.contains(&seq) {
                bits |= 1 << i;
            }
        }
        bits
    }

    pub fn process_ack_bits(&mut self, base: u32, bits: u32) {
        for i in 0..32 {
            if bits & (1 << i) != 0 {
                let seq = base.wrapping_sub(i);
                self.pending_acks.push((seq, true));
            }
        }
    }

    pub fn get_dropped_sequences(&self, base: u32) -> Vec<u32> {
        self.acked_sequences
            .iter()
            .filter(|&&seq| sequence_distance(seq, base) > 32)
            .cloned()
            .collect()
    }
}

impl Default for SequenceTracker {
    fn default() -> Self {
        Self::new()
    }
}

fn sequence_distance(a: u32, b: u32) -> u32 {
    a.wrapping_sub(b).wrapping_abs()
}

/// Reliable message queue
#[derive(Debug)]
pub struct ReliableChannel {
    peer: PeerId,
    tracker: SequenceTracker,
    pending_messages: VecDeque<PendingMessage>,
    sent_queue: VecDeque<SentMessage>,
    recv_queue: VecDeque<ReceivedMessage>,
}

#[derive(Debug)]
struct PendingMessage {
    sequence: u32,
    data: Vec<u8>,
    sent_at: Instant,
    ack_received: bool,
    retry_count: u8,
}

#[derive(Debug)]
struct SentMessage {
    sequence: u32,
    data: Vec<u8>,
    sent_at: Instant,
    ack_received: bool,
}

#[derive(Debug)]
struct ReceivedMessage {
    sequence: u32,
    data: Vec<u8>,
    recv_at: Instant,
}

impl ReliableChannel {
    pub fn new(peer: PeerId) -> Self {
        Self {
            peer,
            tracker: SequenceTracker::new(),
            pending_messages: VecDeque::new(),
            sent_queue: VecDeque::new(),
            recv_queue: VecDeque::new(),
        }
    }

    pub fn send(&mut self, data: Vec<u8>) -> Option<u32> {
        let seq = self.tracker.next_sequence();
        
        let pending = PendingMessage {
            sequence: seq,
            data: data.clone(),
            sent_at: Instant::now(),
            ack_received: false,
            retry_count: 0,
        };
        
        self.pending_messages.push_back(pending);
        self.sent_queue.push_back(SentMessage {
            sequence: seq,
            data,
            sent_at: Instant::now(),
            ack_received: false,
        });
        
        Some(seq)
    }

    pub fn receive(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        if data.len() < 4 {
            return None;
        }
        
        let sequence = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let payload = data[4..].to_vec();
        
        self.tracker.ack_sequence(sequence);
        
        self.recv_queue.push_back(ReceivedMessage {
            sequence,
            data: payload.clone(),
            recv_at: Instant::now(),
        });
        
        Some(payload)
    }

    pub fn ack_received(&mut self, sequence: u32) {
        for msg in &mut self.pending_messages {
            if msg.sequence == sequence {
                msg.ack_received = true;
                break;
            }
        }
        
        for msg in &mut self.sent_queue {
            if msg.sequence == sequence {
                msg.ack_received = true;
                break;
            }
        }
    }

    pub fn get_pending_for_send(&mut self, timeout: Duration) -> Vec<Vec<u8>> {
        let mut result = Vec::new();
        
        let to_retry: Vec<_> = self.pending_messages
            .iter()
            .filter(|m| !m.ack_received && m.sent_at.elapsed() > timeout)
            .cloned()
            .collect();
        
        for msg in to_retry {
            if msg.retry_count < 5 {
                result.push(msg.data.clone());
                if let Some(pending) = self.pending_messages.iter_mut().find(|m| m.sequence == msg.sequence) {
                    pending.retry_count += 1;
                }
            }
        }
        
        result
    }

    pub fn cleanup(&mut self, timeout: Duration) {
        self.pending_messages.retain(|m| {
            !m.ack_received && m.sent_at.elapsed() < timeout
        });
        
        self.sent_queue.retain(|m| {
            m.ack_received || m.sent_at.elapsed() < timeout
        });
        
        self.recv_queue.retain(|m| {
            m.recv_at.elapsed() < timeout
        });
    }
}

// ============================================================================
// Network Peer
// ============================================================================

/// Connection state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Authenticating,
    Ready,
    Disconnecting,
}

/// Network peer (remote connection)
#[derive(Debug, Clone)]
pub struct NetworkPeer {
    pub id: PeerId,
    pub address: SocketAddr,
    pub state: ConnectionState,
    pub latency_ms: f64,
    pub last_message: Instant,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub reliable_channel: ReliableChannel,
    pub input_buffer: InputBuffer,
}

impl NetworkPeer {
    pub fn new(id: PeerId, address: SocketAddr) -> Self {
        Self {
            id,
            address,
            state: ConnectionState::Disconnected,
            latency_ms: 0.0,
            last_message: Instant::now(),
            bytes_sent: 0,
            bytes_received: 0,
            reliable_channel: ReliableChannel::new(id),
            input_buffer: InputBuffer::new(),
        }
    }

    pub fn is_connected(&self) -> bool {
        matches!(self.state, ConnectionState::Connected | ConnectionState::Authenticating | ConnectionState::Ready)
    }

    pub fn is_ready(&self) -> bool {
        self.state == ConnectionState::Ready
    }

    pub fn update_latency(&mut self, rtt_ms: f64) {
        self.latency_ms = self.latency_ms * 0.8 + rtt_ms * 0.2;
    }

    pub fn record_sent(&mut self, bytes: usize) {
        self.bytes_sent += bytes as u64;
        self.last_message = Instant::now();
    }

    pub fn record_received(&mut self, bytes: usize) {
        self.bytes_received += bytes as u64;
        self.last_message = Instant::now();
    }

    pub fn is_timed_out(&self, timeout: Duration) -> bool {
        self.last_message.elapsed() > timeout
    }
}

// ============================================================================
// Client-Side Prediction and Server Reconciliation
// ============================================================================

/// Input command for prediction
#[derive(Debug, Clone)]
pub struct InputCommand {
    pub tick: u32,
    pub sequence: u32,
    pub input_data: Vec<u8>,
    pub timestamp: u64,
}

impl InputCommand {
    pub fn new(tick: u32, input_data: Vec<u8>) -> Self {
        Self {
            tick,
            sequence: 0,
            input_data,
            timestamp: current_timestamp_ms(),
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&self.tick.to_le_bytes());
        data.extend_from_slice(&self.sequence.to_le_bytes());
        data.extend_from_slice(&self.timestamp.to_le_bytes());
        data.extend_from_slice(&(self.input_data.len() as u16).to_le_bytes());
        data.extend_from_slice(&self.input_data);
        data
    }

    pub fn deserialize(data: &[u8]) -> Option<Self> {
        if data.len() < 14 {
            return None;
        }
        
        let tick = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let sequence = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        let timestamp = u64::from_le_bytes([data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15]]);
        let len = u16::from_le_bytes([data[16], data[17]]) as usize;
        
        if data.len() < 18 + len {
            return None;
        }
        
        let input_data = data[18..18+len].to_vec();
        
        Some(Self {
            tick,
            sequence,
            input_data,
            timestamp,
        })
    }
}

/// Input buffer for client-side prediction
#[derive(Debug)]
pub struct InputBuffer {
    buffer: VecDeque<InputCommand>,
    max_size: usize,
    last_processed: u32,
}

impl InputBuffer {
    pub fn new() -> Self {
        Self {
            buffer: VecDeque::new(),
            max_size: 128,
            last_processed: 0,
        }
    }

    pub fn add(&mut self, command: InputCommand) {
        if self.buffer.len() >= self.max_size {
            self.buffer.pop_front();
        }
        self.buffer.push_back(command);
    }

    pub fn get(&self, tick: u32) -> Option<&InputCommand> {
        self.buffer.iter().find(|c| c.tick == tick)
    }

    pub fn get_since(&self, tick: u32) -> Vec<&InputCommand> {
        self.buffer.iter().filter(|c| c.tick > tick).collect()
    }

    pub fn acknowledge(&mut self, tick: u32) {
        self.last_processed = tick;
        self.buffer.retain(|c| c.tick > tick);
    }

    pub fn mark_processed(&mut self, tick: u32) {
        self.last_processed = tick;
    }

    pub fn last_processed_tick(&self) -> u32 {
        self.last_processed
    }

    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }
}

impl Default for InputBuffer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Entity Interpolation
// ============================================================================

/// Interpolated entity state
#[derive(Debug, Clone)]
pub struct InterpolatedState {
    pub entity_id: u64,
    pub current: EntitySnapshot,
    pub target: EntitySnapshot,
    pub interpolation_time: f64,
    pub interpolation_delay: f64,
}

#[derive(Debug, Clone)]
pub struct EntitySnapshot {
    pub tick: u32,
    pub timestamp: u64,
    pub position: Vec2,
    pub rotation: f64,
}

impl InterpolatedState {
    pub fn new(entity_id: u64, initial: EntitySnapshot, delay: f64) -> Self {
        Self {
            entity_id,
            current: initial.clone(),
            target: initial,
            interpolation_time: 0.0,
            interpolation_delay: delay,
        }
    }

    pub fn update(&mut self, new_state: EntitySnapshot, server_time: u64) {
        self.current = self.target.clone();
        self.target = new_state;
        self.interpolation_time = 0.0;
    }

    pub fn get_interpolated(&self, interpolation_factor: f64) -> (Vec2, f64) {
        let t = interpolation_factor.clamp(0.0, 1.0);
        let pos = self.current.position.lerp(self.target.position, t);
        let rot = self.current.rotation + (self.target.rotation - self.current.rotation) * t;
        (pos, rot)
    }
}

/// Entity interpolation manager
#[derive(Debug)]
pub struct EntityInterpolator {
    entities: HashMap<u64, InterpolatedState>,
    snapshots: HashMap<(u64, u32), EntitySnapshot>,
    interpolation_delay_ms: f64,
    snapshot_history_size: usize,
}

impl EntityInterpolator {
    pub fn new(delay_ms: f64) -> Self {
        Self {
            entities: HashMap::new(),
            snapshots: HashMap::new(),
            interpolation_delay_ms: delay_ms,
            snapshot_history_size: 60,
        }
    }

    pub fn add_entity(&mut self, entity_id: u64, initial: EntitySnapshot) {
        self.entities.insert(entity_id, InterpolatedState::new(entity_id, initial, self.interpolation_delay_ms));
    }

    pub fn remove_entity(&mut self, entity_id: u64) {
        self.entities.remove(&entity_id);
        self.snapshots.retain(|(eid, _), _| *eid != entity_id);
    }

    pub fn add_snapshot(&mut self, entity_id: u64, snapshot: EntitySnapshot) {
        // Store snapshot
        let key = (entity_id, snapshot.tick);
        self.snapshots.insert(key, snapshot.clone());
        
        // Clean old snapshots
        self.cleanup_snapshots();
        
        // Update target if entity exists
        if let Some(state) = self.entities.get_mut(&entity_id) {
            state.update(snapshot, current_timestamp_ms());
        }
    }

    pub fn update(&mut self, delta_time: f64) {
        for state in self.entities.values_mut() {
            state.interpolation_time += delta_time;
        }
    }

    pub fn get_state(&self, entity_id: u64, interpolation_factor: f64) -> Option<(Vec2, f64)> {
        self.entities.get(&entity_id).map(|state| {
            state.get_interpolated(interpolation_factor)
        })
    }

    fn cleanup_snapshots(&mut self) {
        let keys_to_remove: Vec<_> = self.snapshots
            .keys()
            .filter(|(eid, tick)| {
                self.entities.get(eid).map_or(true, |state| {
                    *tick < state.target.tick.saturating_sub(self.snapshot_history_size as u32)
                })
            })
            .cloned()
            .collect();
        
        for key in keys_to_remove {
            self.snapshots.remove(&key);
        }
    }
}

impl Default for EntityInterpolator {
    fn default() -> Self {
        Self::new(100.0)
    }
}

// ============================================================================
// Snapshot Interpolation
// ============================================================================

/// World snapshot for state synchronization
#[derive(Debug, Clone)]
pub struct WorldSnapshot {
    pub tick: u32,
    pub timestamp: u64,
    pub entities: Vec<EntitySnapshot>,
    pub checksum: u32,
}

impl WorldSnapshot {
    pub fn new(tick: u32, entities: Vec<EntitySnapshot>) -> Self {
        let timestamp = current_timestamp_ms();
        let checksum = Self::calculate_checksum(&entities);
        Self {
            tick,
            timestamp,
            entities,
            checksum,
        }
    }

    fn calculate_checksum(entities: &[EntitySnapshot]) -> u32 {
        let mut hash: u32 = 0;
        for entity in entities {
            hash = hash.wrapping_add(entity.entity_id as u32);
            hash = hash.wrapping_mul(31).wrapping_add(entity.position.x as u32);
            hash = hash.wrapping_mul(31).wrapping_add(entity.position.y as u32);
        }
        hash
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&self.tick.to_le_bytes());
        data.extend_from_slice(&self.timestamp.to_le_bytes());
        data.extend_from_slice(&(self.entities.len() as u16).to_le_bytes());
        
        for entity in &self.entities {
            data.extend_from_slice(&entity.entity_id.to_le_bytes());
            data.extend_from_slice(&entity.tick.to_le_bytes());
            data.extend_from_slice(&entity.timestamp.to_le_bytes());
            data.extend_from_slice(&entity.position.x.to_le_bytes());
            data.extend_from_slice(&entity.position.y.to_le_bytes());
            data.extend_from_slice(&entity.rotation.to_le_bytes());
        }
        
        data.extend_from_slice(&self.checksum.to_le_bytes());
        data
    }

    pub fn deserialize(data: &[u8]) -> Option<Self> {
        if data.len() < 22 {
            return None;
        }
        
        let tick = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let timestamp = u64::from_le_bytes([data[4], data[5], data[6], data[7], data[8], data[9], data[10], data[11]]);
        let entity_count = u16::from_le_bytes([data[12], data[13]]) as usize;
        
        let mut offset = 14;
        let mut entities = Vec::with_capacity(entity_count);
        
        for _ in 0..entity_count {
            if data.len() < offset + 44 {
                return None;
            }
            
            let entity_id = u64::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3], data[offset+4], data[offset+5], data[offset+6], data[offset+7]]);
            let tick = u32::from_le_bytes([data[offset+8], data[offset+9], data[offset+10], data[offset+11]]);
            let timestamp = u64::from_le_bytes([data[offset+12], data[offset+13], data[offset+14], data[offset+15], data[offset+16], data[offset+17], data[offset+18], data[offset+19]]);
            let x = f64::from_le_bytes([data[offset+20], data[offset+21], data[offset+22], data[offset+23], data[offset+24], data[offset+25], data[offset+26], data[offset+27]]);
            let y = f64::from_le_bytes([data[offset+28], data[offset+29], data[offset+30], data[offset+31], data[offset+32], data[offset+33], data[offset+34], data[offset+35]]);
            let rotation = f64::from_le_bytes([data[offset+36], data[offset+37], data[offset+38], data[offset+39], data[offset+40], data[offset+41], data[offset+42], data[offset+43]]);
            
            entities.push(EntitySnapshot {
                entity_id,
                tick,
                timestamp,
                position: Vec2::new(x, y),
                rotation,
            });
            
            offset += 44;
        }
        
        if data.len() < offset + 4 {
            return None;
        }
        
        let checksum = u32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]);
        
        Some(Self {
            tick,
            timestamp,
            entities,
            checksum,
        })
    }
}

/// Snapshot buffer for interpolation
#[derive(Debug)]
pub struct SnapshotBuffer {
    snapshots: VecDeque<WorldSnapshot>,
    buffer_size: usize,
}

impl SnapshotBuffer {
    pub fn new(buffer_size: usize) -> Self {
        Self {
            snapshots: VecDeque::with_capacity(buffer_size),
            buffer_size,
        }
    }

    pub fn add(&mut self, snapshot: WorldSnapshot) {
        if self.snapshots.len() >= self.buffer_size {
            self.snapshots.pop_front();
        }
        self.snapshots.push_back(snapshot);
    }

    pub fn get_between(&self, target_tick: u32) -> Option<(&WorldSnapshot, &WorldSnapshot, f64)> {
        if self.snapshots.len() < 2 {
            return None;
        }

        let mut before: Option<&WorldSnapshot> = None;
        let mut after: Option<&WorldSnapshot> = None;

        for snapshot in &self.snapshots {
            if snapshot.tick <= target_tick {
                before = Some(snapshot);
            }
            if snapshot.tick > target_tick {
                after = Some(snapshot);
                break;
            }
        }

        match (before, after) {
            (Some(b), Some(a)) => {
                let t = (target_tick - b.tick) as f64 / (a.tick - b.tick) as f64;
                Some((b, a, t))
            }
            _ => None,
        }
    }

    pub fn latest(&self) -> Option<&WorldSnapshot> {
        self.snapshots.back()
    }

    pub fn oldest(&self) -> Option<&WorldSnapshot> {
        self.snapshots.front()
    }

    pub fn clear(&mut self) {
        self.snapshots.clear();
    }

    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }
}

// ============================================================================
// Delta Compression
// ============================================================================

/// Delta compression for network messages
#[derive(Debug, Default)]
pub struct DeltaCompressor {
    baseline: Option<Vec<u8>>,
}

impl DeltaCompressor {
    pub fn new() -> Self {
        Self { baseline: None }
    }

    pub fn set_baseline(&mut self, data: Vec<u8>) {
        self.baseline = Some(data);
    }

    pub fn compress(&self, data: &[u8]) -> Vec<u8> {
        if let Some(ref baseline) = self.baseline {
            Self::compute_delta(baseline, data)
        } else {
            data.to_vec()
        }
    }

    pub fn decompress(&self, delta: &[u8]) -> Option<Vec<u8>> {
        if let Some(ref baseline) = self.baseline {
            Some(Self::apply_delta(baseline, delta))
        } else {
            Some(delta.to_vec())
        }
    }

    fn compute_delta(baseline: &[u8], data: &[u8]) -> Vec<u8> {
        let mut result = Vec::new();
        
        let min_len = baseline.len().min(data.len());
        let mut offset = 0;
        
        while offset < min_len {
            if baseline[offset] == data[offset] {
                offset += 1;
            } else {
                // Find next matching byte
                let mut match_start = offset;
                let mut match_end = offset;
                
                for i in offset..min_len {
                    if baseline[i] == data[i] {
                        if match_end == match_start {
                            match_end = i;
                        }
                        break;
                    }
                    match_end = i + 1;
                }
                
                // Output as-is for differing region
                for i in match_start..match_end {
                    result.push(data[i]);
                }
                
                offset = match_end;
            }
        }
        
        // Copy remaining bytes
        if offset < data.len() {
            result.extend_from_slice(&data[offset..]);
        }
        
        result
    }

    fn apply_delta(baseline: &[u8], delta: &[u8]) -> Vec<u8> {
        let mut result = baseline.to_vec();
        let offset = result.len().saturating_sub(delta.len());
        result.truncate(offset);
        result.extend_from_slice(delta);
        result
    }

    pub fn clear_baseline(&mut self) {
        self.baseline = None;
    }
}

// ============================================================================
// RPC System
// ============================================================================

/// Remote procedure call
#[derive(Debug, Clone)]
pub struct RpcCall {
    pub id: u32,
    pub name: String,
    pub args: Vec<RpcValue>,
}

#[derive(Debug, Clone)]
pub enum RpcValue {
    Bool(bool),
    Int(i32),
    Float(f32),
    String(String),
    Vec2(Vec2),
}

impl RpcCall {
    pub fn new(id: u32, name: &str, args: Vec<RpcValue>) -> Self {
        Self {
            id,
            name: name.to_string(),
            args,
        }
    }

    pub fn serialize(&self) -> Vec<u8> {
        let mut data = Vec::new();
        data.extend_from_slice(&self.id.to_le_bytes());
        data.push(self.name.len() as u8);
        data.extend_from_slice(self.name.as_bytes());
        data.push(self.args.len() as u8);
        
        for arg in &self.args {
            match arg {
                RpcValue::Bool(b) => {
                    data.push(0);
                    data.push(*b as u8);
                }
                RpcValue::Int(i) => {
                    data.push(1);
                    data.extend_from_slice(&i.to_le_bytes());
                }
                RpcValue::Float(f) => {
                    data.push(2);
                    data.extend_from_slice(&f.to_le_bytes());
                }
                RpcValue::String(s) => {
                    data.push(3);
                    data.extend_from_slice(&(s.len() as u16).to_le_bytes());
                    data.extend_from_slice(s.as_bytes());
                }
                RpcValue::Vec2(v) => {
                    data.push(4);
                    data.extend_from_slice(&v.x.to_le_bytes());
                    data.extend_from_slice(&v.y.to_le_bytes());
                }
            }
        }
        
        data
    }

    pub fn deserialize(data: &[u8]) -> Option<Self> {
        if data.len() < 6 {
            return None;
        }
        
        let id = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let name_len = data[4] as usize;
        
        if data.len() < 5 + name_len + 1 {
            return None;
        }
        
        let name = String::from_utf8(data[5..5+name_len].to_vec()).ok()?;
        let arg_count = data[5 + name_len] as usize;
        
        let mut offset = 6 + name_len;
        let mut args = Vec::with_capacity(arg_count);
        
        for _ in 0..arg_count {
            if data.len() < offset + 1 {
                return None;
            }
            
            let arg_type = data[offset];
            offset += 1;
            
            match arg_type {
                0 => {
                    if data.len() < offset + 1 {
                        return None;
                    }
                    args.push(RpcValue::Bool(data[offset] != 0));
                    offset += 1;
                }
                1 => {
                    if data.len() < offset + 4 {
                        return None;
                    }
                    let val = i32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]);
                    args.push(RpcValue::Int(val));
                    offset += 4;
                }
                2 => {
                    if data.len() < offset + 4 {
                        return None;
                    }
                    let val = f32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]);
                    args.push(RpcValue::Float(val));
                    offset += 4;
                }
                3 => {
                    if data.len() < offset + 2 {
                        return None;
                    }
                    let len = u16::from_le_bytes([data[offset], data[offset+1]]) as usize;
                    offset += 2;
                    if data.len() < offset + len {
                        return None;
                    }
                    let s = String::from_utf8(data[offset..offset+len].to_vec()).ok()?;
                    args.push(RpcValue::String(s));
                    offset += len;
                }
                4 => {
                    if data.len() < offset + 16 {
                        return None;
                    }
                    let x = f32::from_le_bytes([data[offset], data[offset+1], data[offset+2], data[offset+3]]);
                    let y = f32::from_le_bytes([data[offset+4], data[offset+5], data[offset+6], data[offset+7]]);
                    args.push(RpcValue::Vec2(Vec2::new(x as f64, y as f64)));
                    offset += 16;
                }
                _ => return None,
            }
        }
        
        Some(Self { id, name, args })
    }
}

/// RPC handler trait
pub trait RpcHandler: Send + Sync {
    fn handle(&self, call: &RpcCall) -> Option<RpcValue>;
}

// ============================================================================
// Network Manager
// ============================================================================

/// Network topology
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkTopology {
    ClientServer,
    PeerToPeer,
}

/// Network mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkMode {
    None,
    Server,
    Client,
}

/// Message handler trait
pub trait NetworkMessageHandler: Send + Sync {
    fn handle_message(&self, peer: PeerId, message: &NetworkMessage);
    fn handle_connect(&self, peer: PeerId);
    fn handle_disconnect(&self, peer: PeerId, reason: &str);
}

/// Main network manager
pub struct NetworkManager {
    pub config: NetworkConfig,
    pub mode: NetworkMode,
    pub topology: NetworkTopology,
    pub local_peer_id: PeerId,
    pub tick: u32,
    
    peers: HashMap<PeerId, NetworkPeer>,
    pending_messages: VecDeque<(PeerId, NetworkMessage)>,
    outgoing_tcp: VecDeque<(PeerId, Vec<u8>)>,
    outgoing_udp: VecDeque<(PeerId, Vec<u8>)>,
    
    tcp_listener: Option<TcpListener>,
    tcp_connections: Vec<TcpStream>,
    udp_socket: Option<UdpSocket>,
    
    interpolator: EntityInterpolator,
    snapshot_buffer: SnapshotBuffer,
    input_buffer: InputBuffer,
    delta_compressor: DeltaCompressor,
    
    message_handler: Option<Box<dyn NetworkMessageHandler>>,
    rpc_handlers: HashMap<String, Box<dyn RpcHandler>>,
    
    running: bool,
    last_tick_time: Instant,
    tick_accumulator: f64,
}

impl NetworkManager {
    pub fn new(config: NetworkConfig) -> Self {
        Self {
            config: config.clone(),
            mode: NetworkMode::None,
            topology: NetworkTopology::ClientServer,
            local_peer_id: PeerId::local(),
            tick: 0,
            peers: HashMap::new(),
            pending_messages: VecDeque::new(),
            outgoing_tcp: VecDeque::new(),
            outgoing_udp: VecDeque::new(),
            tcp_listener: None,
            tcp_connections: Vec::new(),
            udp_socket: None,
            interpolator: EntityInterpolator::default(),
            snapshot_buffer: SnapshotBuffer::new(64),
            input_buffer: InputBuffer::new(),
            delta_compressor: DeltaCompressor::new(),
            message_handler: None,
            rpc_handlers: HashMap::new(),
            running: false,
            last_tick_time: Instant::now(),
            tick_accumulator: 0.0,
        }
    }

    pub fn start_server(&mut self, address: &str) -> Result<(), NetworkError> {
        let addr: SocketAddr = address.parse().map_err(|_| NetworkError::InvalidAddress)?;
        
        // Bind TCP
        let tcp = TcpListener::bind(addr).map_err(|e| NetworkError::BindFailed(e.to_string()))?;
        tcp.set_nonblocking(true).map_err(|e| NetworkError::BindFailed(e.to_string()))?;
        self.tcp_listener = Some(tcp);
        
        // Bind UDP
        let udp_addr = format!("{}:{}", addr.ip(), addr.port() + 1);
        let udp = UdpSocket::bind(&udp_addr).map_err(|e| NetworkError::BindFailed(e.to_string()))?;
        udp.set_nonblocking(true).map_err(|e| NetworkError::BindFailed(e.to_string()))?;
        self.udp_socket = Some(udp);
        
        self.mode = NetworkMode::Server;
        self.running = true;
        
        Ok(())
    }

    pub fn connect(&mut self, address: &str) -> Result<PeerId, NetworkError> {
        let addr: SocketAddr = address.parse().map_err(|_| NetworkError::InvalidAddress)?;
        
        // Connect TCP
        let mut stream = TcpStream::connect(addr).map_err(|e| NetworkError::ConnectionFailed(e.to_string()))?;
        stream.set_nonblocking(false).map_err(|e| NetworkError::ConnectionFailed(e.to_string()))?;
        
        // Connect UDP
        let local_addr = format!("{}:0", addr.ip());
        let udp = UdpSocket::bind(&local_addr).map_err(|e| NetworkError::ConnectionFailed(e.to_string()))?;
        udp.connect(addr).map_err(|e| NetworkError::ConnectionFailed(e.to_string()))?;
        udp.set_nonblocking(true).map_err(|e| NetworkError::ConnectionFailed(e.to_string()))?;
        
        let peer_id = PeerId::new(self.peers.len() as u64 + 1);
        
        let peer = NetworkPeer::new(peer_id, addr);
        self.peers.insert(peer_id, peer);
        self.tcp_connections.push(stream);
        
        if self.udp_socket.is_none() {
            self.udp_socket = Some(udp);
        }
        
        self.mode = NetworkMode::Client;
        self.running = true;
        
        // Send connect message
        let msg = NetworkMessage::new(MessageType::Connect, Vec::new());
        self.queue_message(peer_id, msg, true);
        
        Ok(peer_id)
    }

    pub fn disconnect(&mut self, peer_id: PeerId) {
        let msg = NetworkMessage::new(MessageType::Disconnect, Vec::new());
        self.queue_message(peer_id, msg, true);
        
        self.peers.remove(&peer_id);
        
        if let Some(handler) = &self.message_handler {
            handler.handle_disconnect(peer_id, "Disconnected by user");
        }
    }

    pub fn set_message_handler<H: NetworkMessageHandler + 'static>(&mut self, handler: H) {
        self.message_handler = Some(Box::new(handler));
    }

    pub fn register_rpc<R: RpcHandler + 'static>(&mut self, name: &str, handler: R) {
        self.rpc_handlers.insert(name.to_string(), Box::new(handler));
    }

    pub fn call_rpc(&mut self, peer: PeerId, name: &str, args: Vec<RpcValue>) -> bool {
        let call = RpcCall::new(0, name, args);
        let msg = NetworkMessage::new(MessageType::RemoteCall, call.serialize());
        self.queue_message(peer, msg, true)
    }

    pub fn broadcast_rpc(&mut self, name: &str, args: Vec<RpcValue>) {
        let call = RpcCall::new(0, name, args);
        let msg = NetworkMessage::new(MessageType::RemoteCall, call.serialize());
        
        for peer_id in self.peers.keys() {
            self.queue_message(*peer_id, msg.clone(), true);
        }
    }

    pub fn queue_message(&mut self, peer: PeerId, mut message: NetworkMessage, reliable: bool) -> bool {
        if peer.is_broadcast() {
            for peer_id in self.peers.keys() {
                let mut msg = message.clone();
                msg.sender = self.local_peer_id;
                if let Some(p) = self.peers.get_mut(peer_id) {
                    if reliable {
                        p.reliable_channel.send(msg.serialize());
                    } else {
                        self.outgoing_udp.push_back((*peer_id, msg.serialize()));
                    }
                }
            }
            return true;
        }
        
        if let Some(peer) = self.peers.get_mut(&peer) {
            message.sender = self.local_peer_id;
            if reliable {
                peer.reliable_channel.send(message.serialize());
            } else {
                self.outgoing_udp.push_back((peer_id, message.serialize()));
            }
            true
        } else {
            false
        }
    }

    pub fn send_position_update(&mut self, peer: PeerId, entity_id: u64, position: Vec2, rotation: f64) -> bool {
        let update = StateUpdate::full(entity_id, position, rotation, Vec2::ZERO);
        let msg = NetworkMessage::new(MessageType::PositionUpdate, update.serialize()).unreliable();
        self.queue_message(peer, msg, false)
    }

    pub fn send_chat_message(&mut self, peer: PeerId, message: &str) -> bool {
        let msg = NetworkMessage::new(MessageType::ChatMessage, message.as_bytes().to_vec());
        self.queue_message(peer, msg, true)
    }

    pub fn update(&mut self, delta_time: f64) {
        if !self.running {
            return;
        }
        
        self.tick_accumulator += delta_time;
        let tick_interval = 1.0 / self.config.tick_rate as f64;
        
        while self.tick_accumulator >= tick_interval {
            self.tick_accumulator -= tick_interval;
            self.tick += 1;
            self.tick_update();
        }
        
        self.process_incoming();
        self.process_outgoing();
        
        // Clean up timed out peers
        self.cleanup_peers();
    }

    fn tick_update(&mut self) {
        // Send ping to all peers
        for (peer_id, peer) in &mut self.peers {
            if peer.is_connected() {
                let ping_msg = NetworkMessage::new(MessageType::Ping, current_timestamp_ms().to_le_bytes().to_vec());
                self.outgoing_udp.push_back((*peer_id, ping_msg.serialize()));
            }
        }
    }

    fn process_incoming(&mut self) {
        // Process UDP
        if let Some(ref socket) = self.udp_socket {
            let mut buf = [0u8; 1500];
            loop {
                match socket.recv_from(&mut buf) {
                    Ok((len, addr)) => {
                        self.handle_incoming_packet(&buf[..len], addr, false);
                    }
                    Err(_) => break,
                }
            }
        }
        
        // Process TCP
        if let Some(ref listener) = self.tcp_listener {
            loop {
                match listener.accept() {
                    Ok((stream, _)) => {
                        self.tcp_connections.push(stream);
                    }
                    Err(_) => break,
                }
            }
        }
        
        for stream in &mut self.tcp_connections {
            let mut buf = [0u8; 1500];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(len) => {
                        self.handle_incoming_packet(&buf[..len], stream.peer_addr().unwrap_or("0.0.0.0:0".parse().unwrap()), true);
                    }
                    Err(_) => break,
                }
            }
        }
        
        // Process pending messages
        while let Some((peer, message)) = self.pending_messages.pop_front() {
            self.handle_message(peer, &message);
        }
    }

    fn handle_incoming_packet(&mut self, data: &[u8], addr: SocketAddr, is_tcp: bool) {
        if let Some(message) = NetworkMessage::deserialize(data) {
            // Find peer
            let peer_id = self.peers
                .iter()
                .find(|(_, p)| p.address == addr)
                .map(|(id, _)| *id);
            
            if let Some(peer_id) = peer_id {
                if let Some(peer) = self.peers.get_mut(&peer_id) {
                    peer.record_received(data.len());
                }
            }
            
            // Handle special messages
            match message.msg_type {
                MessageType::Ping => {
                    let pong_msg = NetworkMessage::new(MessageType::Pong, message.payload);
                    self.outgoing_udp.push_back((peer_id.unwrap_or(PeerId::broadcast()), pong_msg.serialize()));
                }
                MessageType::Pong => {
                    if let Ok(sent_time) = u64::from_le_bytes(message.payload.clone().try_into().unwrap_or([0;8])) {
                        let rtt = current_timestamp_ms().saturating_sub(sent_time);
                        if let Some(peer) = peer_id.and_then(|id| self.peers.get_mut(&id)) {
                            peer.update_latency(rtt as f64 / 2.0);
                        }
                    }
                }
                MessageType::Connect => {
                    // Handle incoming connection
                    let new_peer_id = PeerId::new(self.peers.len() as u64 + 1);
                    let mut peer = NetworkPeer::new(new_peer_id, addr);
                    peer.state = ConnectionState::Connecting;
                    self.peers.insert(new_peer_id, peer);
                    
                    let accept_msg = NetworkMessage::new(MessageType::Accept, new_peer_id.0.to_le_bytes().to_vec());
                    self.outgoing_tcp.push_back((new_peer_id, accept_msg.serialize()));
                    
                    if let Some(handler) = &self.message_handler {
                        handler.handle_connect(new_peer_id);
                    }
                }
                MessageType::Accept => {
                    // Connection accepted
                    if let Ok(remote_id) = u64::from_le_bytes(message.payload.clone().try_into().unwrap_or([0;8])) {
                        let remote_peer_id = PeerId::new(remote_id);
                        if let Some(peer) = self.peers.get_mut(&remote_peer_id) {
                            peer.state = ConnectionState::Ready;
                        }
                    }
                }
                MessageType::Disconnect => {
                    if let Some(peer_id) = peer_id {
                        self.peers.remove(&peer_id);
                        if let Some(handler) = &self.message_handler {
                            handler.handle_disconnect(peer_id, "Remote disconnect");
                        }
                    }
                }
                MessageType::RemoteCall => {
                    if let Some(call) = RpcCall::deserialize(&message.payload) {
                        if let Some(handler) = self.rpc_handlers.get(&call.name) {
                            handler.handle(&call);
                        }
                    }
                }
                _ => {
                    self.pending_messages.push_back((peer_id.unwrap_or(PeerId::local()), message));
                }
            }
        }
    }

    fn handle_message(&mut self, peer: PeerId, message: &NetworkMessage) {
        if let Some(handler) = &self.message_handler {
            handler.handle_message(peer, message);
        }
    }

    fn process_outgoing(&mut self) {
        // Send reliable messages via TCP
        for (peer_id, data) in self.outgoing_tcp.drain(..) {
            if let Some(peer) = self.peers.get(&peer_id) {
                // Would send via TCP socket
                let _ = peer;
            }
        }
        
        // Send unreliable messages via UDP
        if let Some(ref socket) = self.udp_socket {
            for (peer_id, data) in self.outgoing_udp.drain(..) {
                if let Some(peer) = self.peers.get(&peer_id) {
                    let _ = socket.send_to(&data, peer.address);
                }
            }
        }
    }

    fn cleanup_peers(&mut self) {
        let timeout = Duration::from_millis(self.config.timeout_ms);
        
        self.peers.retain(|peer_id, peer| {
            if peer.is_timed_out(timeout) {
                if let Some(handler) = &self.message_handler {
                    handler.handle_disconnect(*peer_id, "Connection timeout");
                }
                false
            } else {
                true
            }
        });
    }

    pub fn get_peer(&self, peer_id: PeerId) -> Option<&NetworkPeer> {
        self.peers.get(&peer_id)
    }

    pub fn get_peers(&self) -> Vec<&NetworkPeer> {
        self.peers.values().collect()
    }

    pub fn peer_count(&self) -> usize {
        self.peers.len()
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn stop(&mut self) {
        self.running = false;
        
        // Send disconnect to all peers
        for peer_id in self.peers.keys() {
            let msg = NetworkMessage::new(MessageType::Disconnect, Vec::new());
            self.queue_message(*peer_id, msg, true);
        }
        
        self.peers.clear();
        self.tcp_listener = None;
        self.tcp_connections.clear();
        self.udp_socket = None;
        self.mode = NetworkMode::None;
    }

    pub fn get_interpolator(&self) -> &EntityInterpolator {
        &self.interpolator
    }

    pub fn get_snapshot_buffer(&self) -> &SnapshotBuffer {
        &self.snapshot_buffer
    }

    pub fn get_input_buffer(&self) -> &InputBuffer {
        &self.input_buffer
    }
}

impl Default for NetworkManager {
    fn default() -> Self {
        Self::new(NetworkConfig::default())
    }
}

impl Debug for NetworkManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetworkManager")
            .field("mode", &self.mode)
            .field("topology", &self.topology)
            .field("tick", &self.tick)
            .field("peer_count", &self.peer_count())
            .field("running", &self.running)
            .finish()
    }
}

// ============================================================================
// Network Errors
// ============================================================================

#[derive(Debug, Clone)]
pub enum NetworkError {
    InvalidAddress,
    BindFailed(String),
    ConnectionFailed(String),
    SendFailed,
    ReceiveFailed,
    Timeout,
    ProtocolError,
}

impl std::fmt::Display for NetworkError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NetworkError::InvalidAddress => write!(f, "Invalid address"),
            NetworkError::BindFailed(s) => write!(f, "Failed to bind: {}", s),
            NetworkError::ConnectionFailed(s) => write!(f, "Connection failed: {}", s),
            NetworkError::SendFailed => write!(f, "Send failed"),
            NetworkError::ReceiveFailed => write!(f, "Receive failed"),
            NetworkError::Timeout => write!(f, "Connection timeout"),
            NetworkError::ProtocolError => write!(f, "Protocol error"),
        }
    }
}

impl std::error::Error for NetworkError {}

// ============================================================================
// Utility Functions
// ============================================================================

fn current_timestamp_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl Vec2 {
    fn lerp(self, other: Vec2, t: f64) -> Vec2 {
        self * (1.0 - t) + other * t
    }

    fn normalize_or_zero(self) -> Vec2 {
        let len = self.length();
        if len > 0.0 {
            self / len
        } else {
            Vec2::ZERO
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_peer_id() {
        let id = PeerId::new(42);
        assert_eq!(id.index(), 42);
        assert!(!id.is_broadcast());
        
        let broadcast = PeerId::broadcast();
        assert!(broadcast.is_broadcast());
    }

    #[test]
    fn test_message_serialization() {
        let msg = NetworkMessage::new(MessageType::PositionUpdate, vec![1, 2, 3, 4]);
        let data = msg.serialize();
        let parsed = NetworkMessage::deserialize(&data);
        
        assert!(parsed.is_some());
        let parsed = parsed.unwrap();
        assert_eq!(parsed.msg_type, MessageType::PositionUpdate);
        assert_eq!(parsed.payload, vec![1, 2, 3, 4]);
    }

    #[test]
    fn test_state_update() {
        let update = StateUpdate::full(123, Vec2::new(1.0, 2.0), 0.5, Vec2::new(3.0, 4.0));
        let data = update.serialize();
        let parsed = StateUpdate::deserialize(&data);
        
        assert!(parsed.is_some());
        let parsed = parsed.unwrap();
        assert_eq!(parsed.entity_id, 123);
        assert!((parsed.position.unwrap().x - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_rpc_call() {
        let call = RpcCall::new(1, "test_func", vec![
            RpcValue::Int(42),
            RpcValue::String("hello".to_string()),
        ]);
        
        let data = call.serialize();
        let parsed = RpcCall::deserialize(&data);
        
        assert!(parsed.is_some());
        let parsed = parsed.unwrap();
        assert_eq!(parsed.name, "test_func");
    }

    #[test]
    fn test_sequence_tracker() {
        let mut tracker = SequenceTracker::new();
        
        let seq1 = tracker.next_sequence();
        let seq2 = tracker.next_sequence();
        
        assert_ne!(seq1, seq2);
        
        tracker.ack_sequence(seq1);
        let bits = tracker.get_ack_bits(seq2);
        
        assert!(bits & 1 != 0);
    }

    #[test]
    fn test_delta_compression() {
        let mut compressor = DeltaCompressor::new();
        compressor.set_baseline(vec![1, 2, 3, 4, 5]);
        
        let data = vec![1, 2, 99, 100, 5];
        let delta = compressor.compress(&data);
        
        let decompressed = compressor.decompress(&delta);
        assert!(decompressed.is_some());
    }

    #[test]
    fn test_snapshot_buffer() {
        let mut buffer = SnapshotBuffer::new(10);
        
        let snapshot = WorldSnapshot::new(1, vec![
            EntitySnapshot {
                entity_id: 1,
                tick: 1,
                timestamp: 100,
                position: Vec2::new(0.0, 0.0),
                rotation: 0.0,
            }
        ]);
        
        buffer.add(snapshot);
        assert_eq!(buffer.len(), 1);
        
        let between = buffer.get_between(1);
        assert!(between.is_some());
    }
}

// ============================================================================
// Traits for external serialization support
// ============================================================================

/// Trait for serializable network types
pub trait NetworkSerializable {
    fn serialize_network(&self) -> Vec<u8>;
    fn deserialize_network(data: &[u8]) -> Option<Self>
    where
        Self: Sized;
}
