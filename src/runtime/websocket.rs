// src/runtime/websocket.rs
//! WebSocket Support for WClang
//! Provides full-duplex communication, real-time messaging, broadcast, rooms, and ping/pong heartbeat.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc, RwLock, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::{interval, Instant};
use tokio_tungstenite::{
    accept_async, 
    connect_async,
    tungstenite::{Message, Error as WsError},
    WebSocketStream,
};
use futures_util::{SinkExt, StreamExt};
use crate::backend::values::{RuntimeVal, ExecError};
use serde::{Serialize, Deserialize};
use chrono::Utc;

/// WebSocket message
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum WsMessage {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close,
}

impl WsMessage {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            WsMessage::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_binary(&self) -> Option<&[u8]> {
        match self {
            WsMessage::Binary(b) => Some(b),
            _ => None,
        }
    }

    pub fn is_text(&self) -> bool {
        matches!(self, WsMessage::Text(_))
    }

    pub fn is_binary(&self) -> bool {
        matches!(self, WsMessage::Binary(_))
    }

    pub fn into_text(self) -> Option<String> {
        match self {
            WsMessage::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn into_binary(self) -> Option<Vec<u8>> {
        match self {
            WsMessage::Binary(b) => Some(b),
            _ => None,
        }
    }

    pub fn to_tungstenite(&self) -> Message {
        match self {
            WsMessage::Text(s) => Message::Text(s.clone()),
            WsMessage::Binary(b) => Message::Binary(b.clone()),
            WsMessage::Ping(p) => Message::Ping(p.clone()),
            WsMessage::Pong(p) => Message::Pong(p.clone()),
            WsMessage::Close => Message::Close(None),
        }
    }

    pub fn from_tungstenite(msg: Message) -> Option<Self> {
        match msg {
            Message::Text(s) => Some(WsMessage::Text(s)),
            Message::Binary(b) => Some(WsMessage::Binary(b)),
            Message::Ping(p) => Some(WsMessage::Ping(p.to_vec())),
            Message::Pong(p) => Some(WsMessage::Pong(p.to_vec())),
            Message::Close(_) => Some(WsMessage::Close),
            _ => None,
        }
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

/// WebSocket connection state
#[derive(Debug, Clone)]
pub struct WsConnection {
    pub id: String,
    pub user_id: Option<String>,
    pub rooms: Vec<String>,
    pub connected_at: chrono::DateTime<Utc>,
    pub last_ping: Option<Instant>,
    pub metadata: HashMap<String, String>,
    pub is_connected: bool,
}

impl WsConnection {
    pub fn new() -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            user_id: None,
            rooms: Vec::new(),
            connected_at: Utc::now(),
            last_ping: None,
            metadata: HashMap::new(),
            is_connected: true,
        }
    }

    pub fn with_user(mut self, user_id: &str) -> Self {
        self.user_id = Some(user_id.to_string());
        self
    }

    pub fn with_metadata(mut self, key: &str, value: &str) -> Self {
        self.metadata.insert(key.to_string(), value.to_string());
        self
    }

    pub fn touch(&mut self) {
        self.last_ping = Some(Instant::now());
    }
}

impl Default for WsConnection {
    fn default() -> Self {
        Self::new()
    }
}

/// WebSocket room (for broadcasting)
pub struct WsRoom {
    pub name: String,
    tx: broadcast::Sender<RoomMessage>,
    connections: Arc<RwLock<HashMap<String, broadcast::Sender<RoomMessage>>>>,
    member_count: Arc<RwLock<usize>>,
}

#[derive(Debug, Clone)]
pub enum RoomMessage {
    Broadcast(WsMessage, Option<String>), // message, exclude_sender
    Direct(String, WsMessage), // target_id, message
}

impl WsRoom {
    pub fn new(name: &str) -> Self {
        let (tx, _) = broadcast::channel(1000);
        Self {
            name: name.to_string(),
            tx,
            connections: Arc::new(RwLock::new(HashMap::new())),
            member_count: Arc::new(RwLock::new(0)),
        }
    }

    pub async fn join(&self, conn_id: &str) -> broadcast::Receiver<RoomMessage> {
        let rx = self.tx.subscribe();
        let mut connections = self.connections.write().await;
        connections.insert(conn_id.to_string(), self.tx.clone());
        
        let mut count = self.member_count.write().await;
        *count += 1;
        
        rx
    }

    pub async fn leave(&self, conn_id: &str) {
        let mut connections = self.connections.write().await;
        if connections.remove(conn_id).is_some() {
            let mut count = self.member_count.write().await;
            *count = count.saturating_sub(1);
        }
    }

    pub async fn broadcast(&self, message: &WsMessage) {
        let _ = self.tx.send(RoomMessage::Broadcast(message.clone(), None));
    }

    pub async fn broadcast_exclude(&self, message: &WsMessage, exclude_id: &str) {
        let _ = self.tx.send(RoomMessage::Broadcast(message.clone(), Some(exclude_id.to_string())));
    }

    pub async fn send_to(&self, target_id: &str, message: &WsMessage) {
        let _ = self.tx.send(RoomMessage::Direct(target_id.to_string(), message.clone()));
    }

    pub async fn connection_count(&self) -> usize {
        *self.member_count.read().await
    }

    pub async fn is_member(&self, conn_id: &str) -> bool {
        self.connections.read().await.contains_key(conn_id)
    }
}

/// WebSocket client for connecting to servers
pub struct WsClient {
    id: String,
    url: String,
    stream: Option<WebSocketStream<TcpStream>>,
    message_tx: mpsc::Sender<WsMessage>,
    message_rx: Arc<Mutex<Option<mpsc::Receiver<WsMessage>>>>,
    event_handlers: Arc<RwLock<HashMap<String, Vec<Box<dyn Fn(WsMessage) + Send + Sync>>>>>,
    is_connected: Arc<Mutex<bool>>,
}

impl WsClient {
    pub async fn connect(url: &str) -> Result<Self, WsError> {
        let (ws_stream, _) = connect_async(url).await?;
        let (mut write, mut read) = ws_stream.split();
        
        let (tx, rx) = mpsc::channel::<WsMessage>(100);
        let (message_tx, message_rx) = mpsc::channel::<WsMessage>(100);
        
        let client = Self {
            id: uuid::Uuid::new_v4().to_string(),
            url: url.to_string(),
            stream: None,
            message_tx,
            message_rx: Arc::new(Mutex::new(Some(rx))),
            event_handlers: Arc::new(RwLock::new(HashMap::new())),
            is_connected: Arc::new(Mutex::new(true)),
        };

        // Start message processing task
        let tx_clone = client.message_tx.clone();
        let is_connected = client.is_connected.clone();
        let mut read = read;
        tokio::spawn(async move {
            while let Some(msg) = read.next().await {
                match msg {
                    Ok(Message::Text(t)) => {
                        let _ = tx_clone.send(WsMessage::Text(t)).await;
                    }
                    Ok(Message::Binary(b)) => {
                        let _ = tx_clone.send(WsMessage::Binary(b)).await;
                    }
                    Ok(Message::Ping(p)) => {
                        let _ = tx_clone.send(WsMessage::Ping(p)).await;
                    }
                    Ok(Message::Pong(p)) => {
                        let _ = tx_clone.send(WsMessage::Pong(p)).await;
                    }
                    Ok(Message::Close(_)) => {
                        let _ = tx_clone.send(WsMessage::Close).await;
                        *is_connected.lock().unwrap() = false;
                        break;
                    }
                    Err(e) => {
                        tracing::error!("WebSocket error: {}", e);
                        *is_connected.lock().unwrap() = false;
                        break;
                    }
                    _ => {}
                }
            }
        });

        // Start writer task
        let write_task = async {
            let mut write = write;
            let mut rx = message_rx;
            
            while let Some(msg) = rx.recv().await {
                let tungstenite_msg = msg.to_tungstenite();
                if write.send(tungstenite_msg).await.is_err() {
                    break;
                }
            }
        };
        
        tokio::spawn(write_task);

        Ok(client)
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn is_connected(&self) -> bool {
        *self.is_connected.lock().unwrap()
    }

    pub async fn send(&self, message: &str) -> Result<(), WsError> {
        self.message_tx.send(WsMessage::Text(message.to_string())).await
            .map_err(|_| WsError::ConnectionClosed)?;
        Ok(())
    }

    pub async fn send_json<T: Serialize>(&self, data: &T) -> Result<(), WsError> {
        let json = serde_json::to_string(data).map_err(|_| WsError::Protocol("JSON serialization failed".to_string()))?;
        self.send(&json).await
    }

    pub async fn send_binary(&self, data: &[u8]) -> Result<(), WsError> {
        self.message_tx.send(WsMessage::Binary(data.to_vec())).await
            .map_err(|_| WsError::ConnectionClosed)?;
        Ok(())
    }

    pub async fn receive(&self) -> Option<WsMessage> {
        if let Some(mut rx) = self.message_rx.lock().await.take() {
            rx.recv().await
        } else {
            None
        }
    }

    pub async fn receive_json<T: for<'de> Deserialize<'de>>(&self) -> Option<Result<T, serde_json::Error>> {
        self.receive().await.and_then(|msg| {
            if let WsMessage::Text(s) = msg {
                Some(serde_json::from_str(&s))
            } else {
                None
            }
        })
    }

    pub async fn on(&self, event: &str, handler: impl Fn(WsMessage) + Send + Sync + 'static) {
        let mut handlers = self.event_handlers.write().await;
        handlers.entry(event.to_string()).or_insert_with(Vec::new)
            .push(Box::new(handler));
    }

    pub async fn close(mut self) -> Result<(), WsError> {
        *self.is_connected.lock().unwrap() = false;
        self.message_tx.send(WsMessage::Close).await
            .map_err(|_| WsError::ConnectionClosed)?;
        Ok(())
    }
}

/// Ping/pong heartbeat configuration
#[derive(Debug, Clone)]
pub struct HeartbeatConfig {
    pub ping_interval_secs: u64,
    pub pong_timeout_secs: u64,
    pub max_ping_failures: usize,
}

impl Default for HeartbeatConfig {
    fn default() -> Self {
        Self {
            ping_interval_secs: 30,
            pong_timeout_secs: 10,
            max_ping_failures: 3,
        }
    }
}

impl HeartbeatConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_interval(mut self, secs: u64) -> Self {
        self.ping_interval_secs = secs;
        self
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.pong_timeout_secs = secs;
        self
    }

    pub fn with_max_failures(mut self, n: usize) -> Self {
        self.max_ping_failures = n;
        self
    }
}

/// WebSocket server with heartbeat support
pub struct WsServer {
    rooms: Arc<RwLock<HashMap<String, Arc<WsRoom>>>>,
    connections: Arc<RwLock<HashMap<String, ConnectionState>>>>,
    broadcast_tx: broadcast::Sender<ServerEvent>,
    heartbeat_config: HeartbeatConfig,
}

#[derive(Clone)]
struct ConnectionState {
    info: WsConnection,
    tx: mpsc::Sender<WsMessage>,
    ping_failures: usize,
}

#[derive(Debug, Clone)]
pub enum ServerEvent {
    Connected(String),
    Disconnected(String, String), // id, reason
    Message(String, WsMessage),
    RoomJoined(String, String),
    RoomLeft(String, String),
    PingSent(String),
    PongReceived(String),
    PingFailed(String),
}

impl WsServer {
    pub fn new() -> Self {
        Self::with_config(HeartbeatConfig::default())
    }

    pub fn with_config(config: HeartbeatConfig) -> Self {
        let (tx, _) = broadcast::channel(1000);
        Self {
            rooms: Arc::new(RwLock::new(HashMap::new())),
            connections: Arc::new(RwLock::new(HashMap::new())),
            broadcast_tx: tx,
            heartbeat_config: config,
        }
    }

    /// Start the WebSocket server
    pub async fn start(&self, addr: &str) -> Result<(), String> {
        let listener = TcpListener::bind(addr).await
            .map_err(|e| format!("Failed to bind to {}: {}", addr, e))?;
        
        tracing::info!("WebSocket server listening on {}", addr);
        
        let rooms = self.rooms.clone();
        let connections = self.connections.clone();
        let broadcast_tx = self.broadcast_tx.clone();
        let heartbeat_config = self.heartbeat_config.clone();
        let server = self.clone();

        tokio::spawn(async move {
            // Heartbeat task
            let server_clone = server.clone();
            tokio::spawn(async move {
                server_clone.heartbeat_loop().await;
            });

            // Accept connections
            while let Ok((stream, addr)) = listener.accept().await {
                let rooms = rooms.clone();
                let connections = connections.clone();
                let broadcast_tx = broadcast_tx.clone();
                let heartbeat_config = heartbeat_config.clone();
                
                tokio::spawn(async move {
                    if let Err(e) = handle_connection(
                        stream, 
                        addr, 
                        rooms, 
                        connections, 
                        broadcast_tx,
                        heartbeat_config,
                    ).await {
                        tracing::error!("Connection error: {}", e);
                    }
                });
            }
        });

        Ok(())
    }

    /// Heartbeat loop for ping/pong
    async fn heartbeat_loop(&self) {
        let mut interval = tokio::time::interval(Duration::from_secs(self.heartbeat_config.ping_interval_secs));
        
        loop {
            interval.tick().await;
            
            let connections = self.connections.read().await;
            let mut disconnected = Vec::new();
            
            for (conn_id, state) in connections.iter() {
                // Send ping
                let ping_data = uuid::Uuid::new_v4().as_bytes().to_vec();
                let msg = WsMessage::Ping(ping_data);
                
                if state.tx.send(msg).await.is_err() {
                    disconnected.push(conn_id.clone());
                    continue;
                }
                
                let _ = self.broadcast_tx.send(ServerEvent::PingSent(conn_id.clone()));
            }
            
            drop(connections);
            
            // Handle disconnected
            for conn_id in disconnected {
                self.handle_disconnect(&conn_id, "Ping timeout").await;
            }
        }
    }

    fn handle_disconnect(&self, conn_id: &str, reason: &str) {
        // This would be called when a connection is detected as dead
        tracing::info!("Connection {} disconnected: {}", conn_id, reason);
    }

    /// Create a room
    pub async fn create_room(&self, name: &str) -> Arc<WsRoom> {
        let room = Arc::new(WsRoom::new(name));
        let mut rooms = self.rooms.write().await;
        rooms.insert(name.to_string(), room.clone());
        room
    }

    /// Get or create a room
    pub async fn get_or_create_room(&self, name: &str) -> Arc<WsRoom> {
        let rooms = self.rooms.read().await;
        if let Some(room) = rooms.get(name) {
            return room.clone();
        }
        drop(rooms);
        self.create_room(name).await
    }

    /// Delete a room
    pub async fn delete_room(&self, name: &str) -> bool {
        let mut rooms = self.rooms.write().await;
        rooms.remove(name).is_some()
    }

    /// List all rooms
    pub async fn list_rooms(&self) -> Vec<String> {
        let rooms = self.rooms.read().await;
        rooms.keys().cloned().collect()
    }

    /// Get room info
    pub async fn room_info(&self, name: &str) -> Option<RoomInfo> {
        let rooms = self.rooms.read().await;
        rooms.get(name).map(|room| RoomInfo {
            name: room.name.clone(),
            member_count: room.connection_count().await,
        })
    }

    /// Broadcast to all connections
    pub async fn broadcast(&self, message: &str) {
        self.broadcast_message(&WsMessage::Text(message.to_string())).await;
    }

    /// Broadcast a message to all connections
    pub async fn broadcast_message(&self, message: &WsMessage) {
        let connections = self.connections.read().await;
        for state in connections.values() {
            let _ = state.tx.send(message.clone()).await;
        }
    }

    /// Broadcast to a specific room
    pub async fn broadcast_to_room(&self, room_name: &str, message: &WsMessage) {
        if let Some(room) = self.rooms.read().await.get(room_name) {
            room.broadcast(message).await;
        }
    }

    /// Send to specific connection
    pub async fn send_to(&self, conn_id: &str, message: &str) -> Result<(), String> {
        let connections = self.connections.read().await;
        if let Some(state) = connections.get(conn_id) {
            state.tx.send(WsMessage::Text(message.to_string()))
                .await
                .map_err(|e| e.to_string())
        } else {
            Err("Connection not found".to_string())
        }
    }

    /// Send JSON to specific connection
    pub async fn send_json_to(&self, conn_id: &str, data: &impl Serialize) -> Result<(), String> {
        let json = serde_json::to_string(data).map_err(|e| e.to_string())?;
        self.send_to(conn_id, &json).await
    }

    /// Subscribe to server events
    pub fn subscribe(&self) -> broadcast::Receiver<ServerEvent> {
        self.broadcast_tx.subscribe()
    }

    /// Get connection count
    pub async fn connection_count(&self) -> usize {
        self.connections.read().await.len()
    }

    /// Get connection info
    pub async fn get_connection(&self, conn_id: &str) -> Option<WsConnection> {
        self.connections.read().await.get(conn_id).map(|s| s.info.clone())
    }

    /// Get all connections
    pub async fn get_all_connections(&self) -> Vec<WsConnection> {
        self.connections.read().await.values().map(|s| s.info.clone()).collect()
    }

    /// Get room statistics
    pub async fn room_stats(&self) -> HashMap<String, usize> {
        let rooms = self.rooms.read().await;
        let mut stats = HashMap::new();
        for (name, room) in rooms.iter() {
            stats.insert(name.clone(), room.connection_count().await);
        }
        stats
    }

    /// Handle pong response
    pub async fn handle_pong(&self, conn_id: &str) {
        let mut connections = self.connections.write().await;
        if let Some(state) = connections.get_mut(conn_id) {
            state.ping_failures = 0;
            let _ = self.broadcast_tx.send(ServerEvent::PongReceived(conn_id.to_string()));
        }
    }

    /// Increment ping failure count
    pub async fn handle_ping_failure(&self, conn_id: &str) {
        let mut connections = self.connections.write().await;
        if let Some(state) = connections.get_mut(conn_id) {
            state.ping_failures += 1;
            if state.ping_failures >= self.heartbeat_config.max_ping_failures {
                let _ = self.broadcast_tx.send(ServerEvent::PingFailed(conn_id.to_string()));
            }
        }
    }

    /// Set connection user ID
    pub async fn set_user_id(&self, conn_id: &str, user_id: &str) {
        let mut connections = self.connections.write().await;
        if let Some(state) = connections.get_mut(conn_id) {
            state.info.user_id = Some(user_id.to_string());
        }
    }

    /// Join a room
    pub async fn join_room(&self, conn_id: &str, room_name: &str) -> Result<(), String> {
        let room = self.get_or_create_room(room_name).await;
        
        // Join the room
        room.join(conn_id).await;
        
        // Update connection info
        let mut connections = self.connections.write().await;
        if let Some(state) = connections.get_mut(conn_id) {
            if !state.info.rooms.contains(&room_name.to_string()) {
                state.info.rooms.push(room_name.to_string());
            }
        }
        
        let _ = self.broadcast_tx.send(ServerEvent::RoomJoined(conn_id.to_string(), room_name.to_string()));
        Ok(())
    }

    /// Leave a room
    pub async fn leave_room(&self, conn_id: &str, room_name: &str) -> Result<(), String> {
        let rooms = self.rooms.read().await;
        if let Some(room) = rooms.get(room_name) {
            room.leave(conn_id).await;
            
            let mut connections = self.connections.write().await;
            if let Some(state) = connections.get_mut(conn_id) {
                state.info.rooms.retain(|r| r != room_name);
            }
            
            let _ = self.broadcast_tx.send(ServerEvent::RoomLeft(conn_id.to_string(), room_name.to_string()));
            Ok(())
        } else {
            Err("Room not found".to_string())
        }
    }
}

impl Default for WsServer {
    fn default() -> Self {
        Self::new()
    }
}

impl Clone for WsServer {
    fn clone(&self) -> Self {
        Self {
            rooms: self.rooms.clone(),
            connections: self.connections.clone(),
            broadcast_tx: self.broadcast_tx.clone(),
            heartbeat_config: self.heartbeat_config.clone(),
        }
    }
}

/// Room information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoomInfo {
    pub name: String,
    pub member_count: usize,
}

async fn handle_connection(
    stream: TcpStream,
    addr: std::net::SocketAddr,
    rooms: Arc<RwLock<HashMap<String, Arc<WsRoom>>>>,
    connections: Arc<RwLock<HashMap<String, ConnectionState>>>>,
    broadcast_tx: broadcast::Sender<ServerEvent>,
    heartbeat_config: HeartbeatConfig,
) -> Result<(), WsError> {
    let ws_stream = accept_async(stream).await?;
    let (mut write, mut read) = ws_stream.split();
    
    let conn_id = uuid::Uuid::new_v4().to_string();
    let (tx, mut rx) = mpsc::channel::<WsMessage>(100);
    
    // Create connection info
    let mut conn_info = WsConnection::new();
    conn_info.id = conn_id.clone();
    
    // Register connection
    let state = ConnectionState {
        info: conn_info,
        tx: tx.clone(),
        ping_failures: 0,
    };
    connections.write().await.insert(conn_id.clone(), state);
    let _ = broadcast_tx.send(ServerEvent::Connected(conn_id.clone()));
    
    tracing::info!("WebSocket connection from {}: {}", addr, conn_id);
    
    // Heartbeat tracking
    let mut ping_interval = interval(Duration::from_secs(heartbeat_config.ping_interval_secs));
    let mut pong_timeout = Duration::from_secs(heartbeat_config.pong_timeout_secs);
    
    // Message forwarding loop
    loop {
        tokio::select! {
            // Send messages to client
            Some(msg) = rx.recv() => {
                match msg {
                    WsMessage::Text(s) => {
                        if write.send(Message::Text(s.into())).await.is_err() {
                            break;
                        }
                    }
                    WsMessage::Binary(b) => {
                        if write.send(Message::Binary(b.into())).is_err() {
                            break;
                        }
                    }
                    WsMessage::Ping(p) => {
                        if write.send(Message::Ping(p)).await.is_err() {
                            break;
                        }
                        // Set pong timeout
                        pong_timeout = Duration::from_secs(heartbeat_config.pong_timeout_secs);
                    }
                    WsMessage::Pong(p) => {
                        if write.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    WsMessage::Close => {
                        let _ = write.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            // Receive messages from client
            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(t))) => {
                        let _ = broadcast_tx.send(ServerEvent::Message(conn_id.clone(), WsMessage::Text(t)));
                    }
                    Some(Ok(Message::Binary(b))) => {
                        let _ = broadcast_tx.send(ServerEvent::Message(conn_id.clone(), WsMessage::Binary(b)));
                    }
                    Some(Ok(Message::Ping(p))) => {
                        // Respond with pong
                        if write.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Pong(_))) => {
                        // Pong received, reset failure count
                        if let Some(state) = connections.write().await.get_mut(&conn_id) {
                            state.ping_failures = 0;
                        }
                        let _ = broadcast_tx.send(ServerEvent::PongReceived(conn_id.clone()));
                    }
                    Some(Ok(Message::Close(_))) | None => {
                        break;
                    }
                    Some(Err(e)) => {
                        tracing::error!("WebSocket error: {}", e);
                        break;
                    }
                    _ => {}
                }
            }
            // Heartbeat tick
            _ = ping_interval.tick() => {
                // Send periodic ping for keepalive
                let ping_data = chrono::Utc::now().timestamp().to_le_bytes().to_vec();
                if tx.send(WsMessage::Ping(ping_data)).await.is_err() {
                    break;
                }
            }
        }
    }
    
    // Cleanup
    connections.write().await.remove(&conn_id);
    
    // Leave all rooms
    {
        let conn_info = connections.read().await.get(&conn_id)
            .map(|s| s.info.rooms.clone())
            .unwrap_or_default();
        
        for room_name in conn_info {
            if let Some(room) = rooms.read().await.get(&room_name) {
                room.leave(&conn_id).await;
            }
        }
    }
    
    let _ = broadcast_tx.send(ServerEvent::Disconnected(conn_id.clone(), "Connection closed".to_string()));
    
    tracing::info!("WebSocket connection closed: {}", conn_id);
    
    Ok(())
}

// ============================================================================
// Global WebSocket Server Instance
// ============================================================================

use once_cell::sync::Lazy;

static WS_SERVER: Lazy<WsServer> = Lazy::new(|| WsServer::new());

/// Get the global WebSocket server
pub fn server() -> &'static WsServer {
    &WS_SERVER
}

/// Create a new WebSocket server instance
pub fn create_server() -> WsServer {
    WsServer::new()
}

/// Create a WebSocket server with custom heartbeat config
pub fn create_server_with_config(config: HeartbeatConfig) -> WsServer {
    WsServer::with_config(config)
}

// ============================================================================
// WClang Built-in WebSocket Functions
// ============================================================================

/// Built-in WebSocket functions for WClang
pub fn call_ws_builtin(name: &str, args: &[RuntimeVal]) -> Result<RuntimeVal, ExecError> {
    match name {
        "ws_start" => {
            if args.is_empty() {
                return Err(ExecError::Error("ws_start requires port".to_string()));
            }
            let port = if let RuntimeVal::Int(p) = &args[0] { *p as u16 } else { 8080 };
            let addr = format!("0.0.0.0:{}", port);
            
            let server = WsServer::new();
            match futures::executor::block_on(server.start(&addr)) {
                Ok(_) => Ok(RuntimeVal::String(format!("WebSocket server started on {}", addr))),
                Err(e) => Err(ExecError::Error(e)),
            }
        }
        "ws_rooms" => {
            let rooms = futures::executor::block_on(WS_SERVER.list_rooms());
            Ok(RuntimeVal::Array(rooms.into_iter().map(|r| RuntimeVal::String(r)).collect()))
        }
        "ws_broadcast" => {
            if args.is_empty() {
                return Err(ExecError::Error("ws_broadcast requires message".to_string()));
            }
            let msg = format!("{}", &args[0]);
            futures::executor::block_on(WS_SERVER.broadcast(&msg));
            Ok(RuntimeVal::Null)
        }
        "ws_room_broadcast" => {
            if args.len() < 2 {
                return Err(ExecError::Error("ws_room_broadcast requires room and message".to_string()));
            }
            let room = format!("{}", &args[0]);
            let msg = format!("{}", &args[1]);
            futures::executor::block_on(WS_SERVER.broadcast_to_room(&room, &WsMessage::Text(msg)));
            Ok(RuntimeVal::Null)
        }
        "ws_connection_count" => {
            let count = futures::executor::block_on(WS_SERVER.connection_count());
            Ok(RuntimeVal::Int(count as i64))
        }
        _ => Err(ExecError::Error(format!("Unknown ws function: {}", name))),
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ws_message_text() {
        let msg = WsMessage::Text("Hello".to_string());
        assert!(msg.is_text());
        assert_eq!(msg.as_text(), Some("Hello"));
    }

    #[test]
    fn test_ws_message_binary() {
        let data = vec![1, 2, 3, 4];
        let msg = WsMessage::Binary(data.clone());
        assert!(msg.is_binary());
        assert_eq!(msg.as_binary(), Some(data.as_slice()));
    }

    #[test]
    fn test_ws_message_json() {
        let msg = WsMessage::Text("test".to_string());
        let json = msg.to_json().unwrap();
        let parsed = WsMessage::from_json(&json).unwrap();
        assert_eq!(parsed.as_text(), Some("test"));
    }

    #[test]
    fn test_connection() {
        let conn = WsConnection::new();
        assert!(conn.is_connected);
        assert!(conn.user_id.is_none());
        assert!(conn.rooms.is_empty());
    }

    #[test]
    fn test_connection_with_user() {
        let conn = WsConnection::new().with_user("user123");
        assert_eq!(conn.user_id, Some("user123".to_string()));
    }

    #[test]
    fn test_room_info() {
        let info = RoomInfo {
            name: "test_room".to_string(),
            member_count: 5,
        };
        
        let json = serde_json::to_string(&info).unwrap();
        let parsed: RoomInfo = serde_json::from_str(&json).unwrap();
        
        assert_eq!(parsed.name, "test_room");
        assert_eq!(parsed.member_count, 5);
    }

    #[test]
    fn test_heartbeat_config() {
        let config = HeartbeatConfig::new()
            .with_interval(60)
            .with_timeout(15)
            .with_max_failures(5);
        
        assert_eq!(config.ping_interval_secs, 60);
        assert_eq!(config.pong_timeout_secs, 15);
        assert_eq!(config.max_ping_failures, 5);
    }

    #[tokio::test]
    async fn test_server_room_creation() {
        let server = WsServer::new();
        
        server.create_room("test_room").await;
        let rooms = server.list_rooms().await;
        
        assert!(rooms.contains(&"test_room".to_string()));
    }

    #[tokio::test]
    async fn test_server_room_info() {
        let server = WsServer::new();
        
        server.create_room("test_room").await;
        let info = server.room_info("test_room").await;
        
        assert!(info.is_some());
        let info = info.unwrap();
        assert_eq!(info.name, "test_room");
        assert_eq!(info.member_count, 0);
    }
}
