// src/runtime/async_runtime.rs
//! Async Runtime for WClang - Built on Tokio
//! Provides async/await support, task scheduling, channels, and non-blocking I/O.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;
use tokio::sync::{mpsc, RwLock};
use tokio::task::{self, JoinHandle};
use crate::backend::values::{RuntimeVal, ExecError};

pub type WcFuture = Pin<Box<dyn std::future::Future<Output = Result<RuntimeVal, ExecError>> + Send>>;

/// Represents an async task in WClang
pub struct WcTask {
    pub id: u64,
    pub name: String,
    pub handle: JoinHandle<Result<RuntimeVal, ExecError>>,
}

/// Async Runtime Manager - manages all async tasks
pub struct AsyncRuntime {
    tasks: Arc<RwLock<HashMap<u64, WcTask>>>,
    task_counter: Arc<RwLock<u64>>,
    channels: Arc<RwLock<HashMap<String, Channel>>>,
}

struct Channel {
    sender: mpsc::Sender<RuntimeVal>,
    receiver: Arc<RwLock<Option<mpsc::Receiver<RuntimeVal>>>>
}

impl AsyncRuntime {
    pub fn new() -> Self {
        Self {
            tasks: Arc::new(RwLock::new(HashMap::new())),
            task_counter: Arc::new(RwLock::new(0)),
            channels: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Spawn a new async task
    pub async fn spawn<F>(&self, name: String, future: F) -> u64
    where
        F: std::future::Future<Output = Result<RuntimeVal, ExecError>> + Send + 'static,
    {
        let id = {
            let mut counter = self.task_counter.write().await;
            let id = *counter;
            *counter += 1;
            id
        };

        let tasks = self.tasks.clone();
        let handle = task::spawn(async move {
            let result = future.await;
            tasks.write().await.remove(&id);
            result
        });

        let task = WcTask { id, name, handle };
        self.tasks.write().await.insert(id, task);
        id
    }

    /// Spawn a blocking task
    pub async fn spawn_blocking<F>(&self, name: String, f: F) -> u64
    where
        F: FnOnce() + Send + 'static,
    {
        let id = {
            let mut counter = self.task_counter.write().await;
            let id = *counter;
            *counter += 1;
            id
        };

        let tasks = self.tasks.clone();
        let handle = task::spawn_blocking(move || {
            let _result = f();
            Ok::<RuntimeVal, ExecError>(RuntimeVal::Null)
        });

        let task = WcTask { id, name, handle };
        self.tasks.write().await.insert(id, task);
        id
    }

    /// Wait for a specific task to complete
    pub async fn wait(&self, id: u64) -> Option<Result<RuntimeVal, ExecError>> {
        let tasks = self.tasks.clone();
        // Remove the task and await its handle
        let handle = {
            let mut tasks_guard = tasks.write().await;
            tasks_guard.remove(&id).map(|t| t.handle)
        }?;
        handle.await.ok()
    }

    /// Wait for all tasks to complete
    pub async fn wait_all(&self) {
        let tasks: Vec<u64> = self.tasks.read().await.keys().copied().collect();
        for id in tasks {
            let _ = self.wait(id).await;
        }
    }

    /// Get number of active tasks
    pub async fn active_tasks(&self) -> usize {
        self.tasks.read().await.len()
    }

    /// Create a channel for inter-task communication
    pub async fn create_channel(&self, name: &str, capacity: usize) -> Result<(), String> {
        let (tx, rx) = mpsc::channel::<RuntimeVal>(capacity);
        let channel = Channel {
            sender: tx,
            receiver: Arc::new(RwLock::new(Some(rx))),
        };
        self.channels.write().await.insert(name.to_string(), channel);
        Ok(())
    }

    /// Send value to channel
    pub async fn channel_send(&self, name: &str, value: RuntimeVal) -> Result<(), String> {
        let channels = self.channels.read().await;
        if let Some(channel) = channels.get(name) {
            channel.sender.send(value).await.map_err(|e| e.to_string())
        } else {
            Err(format!("Channel '{}' not found", name))
        }
    }

    /// Receive value from channel
    pub async fn channel_recv(&self, name: &str) -> Result<Option<RuntimeVal>, String> {
        let channels = self.channels.read().await;
        if let Some(channel) = channels.get(name) {
            let mut receiver_guard = channel.receiver.write().await;
            if let Some(rx) = receiver_guard.as_mut() {
                Ok(rx.recv().await)
            } else {
                Err("Channel receiver already taken".to_string())
            }
        } else {
            Err(format!("Channel '{}' not found", name))
        }
    }

    /// Try to receive from channel without blocking
    pub async fn channel_try_recv(&self, name: &str) -> Result<Option<RuntimeVal>, String> {
        let channels = self.channels.read().await;
        if let Some(channel) = channels.get(name) {
            let mut receiver_guard = channel.receiver.write().await;
            if let Some(rx) = receiver_guard.as_mut() {
                Ok(rx.try_recv().ok())
            } else {
                Err("Channel receiver already taken".to_string())
            }
        } else {
            Err(format!("Channel '{}' not found", name))
        }
    }
}

impl Default for AsyncRuntime {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Async I/O Operations
// ============================================================================

use std::path::PathBuf;

/// Async file operations
pub mod fs {
    use super::*;
    use tokio::fs;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Read entire file asynchronously
    pub async fn read_file(path: &str) -> Result<String, String> {
        fs::read_to_string(path).await.map_err(|e| e.to_string())
    }

    /// Write file asynchronously
    pub async fn write_file(path: &str, contents: &str) -> Result<(), String> {
        let mut file = fs::File::create(path).await.map_err(|e| e.to_string())?;
        file.write_all(contents.as_bytes()).await.map_err(|e| e.to_string())
    }

    /// Read file in chunks (for large files)
    pub async fn read_file_chunked(path: &str, chunk_size: usize) -> Result<Vec<String>, String> {
        let mut file = fs::File::open(path).await.map_err(|e| e.to_string())?;
        let mut buffer = vec![0u8; chunk_size];
        let mut chunks = Vec::new();
        
        loop {
            let bytes_read = file.read(&mut buffer).await.map_err(|e| e.to_string())?;
            if bytes_read == 0 {
                break;
            }
            chunks.push(String::from_utf8_lossy(&buffer[..bytes_read]).to_string());
        }
        
        Ok(chunks)
    }

    /// Check if file exists
    pub async fn exists(path: &str) -> bool {
        fs::metadata(path).await.is_ok()
    }

    /// Get file metadata
    pub async fn metadata(path: &str) -> Result<FileMetadata, String> {
        let meta = fs::metadata(path).await.map_err(|e| e.to_string())?;
        Ok(FileMetadata {
            size: meta.len(),
            is_file: meta.is_file(),
            is_dir: meta.is_dir(),
            modified: meta.modified().ok().map(|t| t.into()),
        })
    }

    /// Create directory
    pub async fn create_dir(path: &str) -> Result<(), String> {
        fs::create_dir_all(path).await.map_err(|e| e.to_string())
    }

    /// Remove file
    pub async fn remove_file(path: &str) -> Result<(), String> {
        fs::remove_file(path).await.map_err(|e| e.to_string())
    }

    /// Copy file
    pub async fn copy_file(from: &str, to: &str) -> Result<(), String> {
        fs::copy(from, to).await.map_err(|e| e.to_string())?;
        Ok(())
    }

    /// List directory contents
    pub async fn read_dir(path: &str) -> Result<Vec<String>, String> {
        let mut entries = Vec::new();
        let mut dir = fs::read_dir(path).await.map_err(|e| e.to_string())?;
        
        while let Some(entry) = dir.next_entry().await.map_err(|e| e.to_string())? {
            if let Some(name) = entry.file_name().to_str() {
                entries.push(name.to_string());
            }
        }
        
        Ok(entries)
    }
}

#[derive(Debug)]
pub struct FileMetadata {
    pub size: u64,
    pub is_file: bool,
    pub is_dir: bool,
    pub modified: Option<std::time::SystemTime>,
}

// ============================================================================
// Async HTTP Client
// ============================================================================

pub mod http {
    use super::*;
    use reqwest::Client;
    use std::time::Duration;

    /// Async HTTP client with connection pooling
    pub struct AsyncHttpClient {
        client: Client,
    }

    impl AsyncHttpClient {
        pub fn new() -> Self {
            let client = Client::builder()
                .pool_max_idle_per_host(5)
                .timeout(Duration::from_secs(30))
                .build()
                .expect("Failed to create HTTP client");
            
            Self { client }
        }

        pub async fn get(&self, url: &str) -> Result<HttpResponse, String> {
            let response = self.client
                .get(url)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            
            let status = response.status().as_u16();
            let headers: HashMap<String, String> = response
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = response.text().await.map_err(|e| e.to_string())?;
            
            Ok(HttpResponse { status, headers, body })
        }

        pub async fn post(&self, url: &str, body: &str) -> Result<HttpResponse, String> {
            let response = self.client
                .post(url)
                .body(body.to_string())
                .send()
                .await
                .map_err(|e| e.to_string())?;
            
            let status = response.status().as_u16();
            let headers: HashMap<String, String> = response
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = response.text().await.map_err(|e| e.to_string())?;
            
            Ok(HttpResponse { status, headers, body })
        }

        pub async fn put(&self, url: &str, body: &str) -> Result<HttpResponse, String> {
            let response = self.client
                .put(url)
                .body(body.to_string())
                .send()
                .await
                .map_err(|e| e.to_string())?;
            
            let status = response.status().as_u16();
            let headers: HashMap<String, String> = response
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = response.text().await.map_err(|e| e.to_string())?;
            
            Ok(HttpResponse { status, headers, body })
        }

        pub async fn delete(&self, url: &str) -> Result<HttpResponse, String> {
            let response = self.client
                .delete(url)
                .send()
                .await
                .map_err(|e| e.to_string())?;
            
            let status = response.status().as_u16();
            let headers: HashMap<String, String> = response
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = response.text().await.map_err(|e| e.to_string())?;
            
            Ok(HttpResponse { status, headers, body })
        }

        pub async fn request(
            &self, 
            method: &str, 
            url: &str, 
            headers: Option<HashMap<String, String>>,
            body: Option<&str>
        ) -> Result<HttpResponse, String> {
            let mut req = self.client.request(method.parse().unwrap(), url);
            
            if let Some(h) = headers {
                for (k, v) in h {
                    req = req.header(&k, &v);
                }
            }
            
            if let Some(b) = body {
                req = req.body(b.to_string());
            }
            
            let response = req.send().await.map_err(|e| e.to_string())?;
            
            let status = response.status().as_u16();
            let resp_headers: HashMap<String, String> = response
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let body = response.text().await.map_err(|e| e.to_string())?;
            
            Ok(HttpResponse { status, headers: resp_headers, body })
        }
    }

    impl Default for AsyncHttpClient {
        fn default() -> Self {
            Self::new()
        }
    }

    #[derive(Debug)]
    pub struct HttpResponse {
        pub status: u16,
        pub headers: HashMap<String, String>,
        pub body: String,
    }
}

// ============================================================================
// Async Timer/Delay
// ============================================================================

pub mod time {
    use tokio::time::{sleep, Duration, Instant};

    /// Sleep for specified duration (milliseconds)
    pub async fn sleep_ms(ms: u64) {
        sleep(Duration::from_millis(ms)).await;
    }

    /// Sleep for specified duration
    pub async fn sleep_secs(seconds: f64) {
        let ms = (seconds * 1000.0) as u64;
        sleep(Duration::from_millis(ms)).await;
    }

    /// Get current instant
    pub fn now() -> Instant {
        Instant::now()
    }

    /// Timeout wrapper for futures
    pub async fn with_timeout<F, T>(duration: Duration, future: F) -> Result<T, String>
    where
        F: std::future::Future<Output = T>,
    {
        tokio::time::timeout(duration, future)
            .await
            .map_err(|_| "Operation timed out".to_string())
    }
}

// ============================================================================
// Async Mutex (for shared state)
// ============================================================================

use tokio::sync::Mutex;

pub type AsyncMutex<T> = Arc<Mutex<T>>;

pub fn mutex<T: Send + 'static>(value: T) -> AsyncMutex<T> {
    Arc::new(Mutex::new(value))
}

// ============================================================================
// Async RwLock (for reader-writer shared state)
// ============================================================================

use tokio::sync::RwLock as AsyncRwLock;

pub type AsyncRwLockType<T> = Arc<AsyncRwLock<T>>;

pub fn rw_lock<T: Send + 'static>(value: T) -> AsyncRwLockType<T> {
    Arc::new(AsyncRwLock::new(value))
}

// ============================================================================
// One-shot Channel (for task completion notification)
// ============================================================================

pub mod oneshot {
    use tokio::sync::oneshot::{channel, Sender, Receiver};

    pub struct Oneshot<T> {
        sender: Option<Sender<T>>,
        receiver: Receiver<T>,
    }

    impl<T: Send> Oneshot<T> {
        pub fn new() -> (Self, Self) {
            let (tx1, rx1) = channel();
            let (tx2, rx2) = channel();
            (
                Self { sender: Some(tx1), receiver: rx2 },
                Self { sender: Some(tx2), receiver: rx1 },
            )
        }
    }

    pub async fn send<T: Send>(tx: &mut Option<Sender<T>>, value: T) -> Result<(), String> {
        if let Some(sender) = tx.take() {
            sender.send(value).map_err(|_| "Receiver dropped".to_string())
        } else {
            Err("Sender already used".to_string())
        }
    }

    pub async fn recv<T: Send>(rx: &mut Receiver<T>) -> Result<T, String> {
        match rx.try_recv() {
            Ok(v) => Ok(v),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty) => {
                rx.await.map_err(|_| "Sender dropped".to_string())
            }
            Err(tokio::sync::oneshot::error::TryRecvError::Closed) => {
                Err("Sender dropped".to_string())
            }
        }
    }
}

// ============================================================================
// Global Runtime Instance
// ============================================================================

use once_cell::sync::Lazy;

/// Initialize tokio runtime for blocking environments
pub fn init_runtime() {
    use tokio::runtime::Runtime;
    static RUNTIME: Lazy<Runtime> = Lazy::new(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(4)
            .thread_name("wclang-worker")
            .build()
            .expect("Failed to create Tokio runtime")
    });
    // Keep the runtime alive by accessing it
    std::mem::forget(&*RUNTIME);
}
