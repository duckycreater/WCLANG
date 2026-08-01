// src/runtime/cache.rs
//! Redis Client for WClang
//! Provides caching, pub/sub, Lua scripting, and distributed locks.

use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use tokio::time::{sleep, Duration};
use futures_util::StreamExt;
use redis::{
    AsyncCommands, Client, aio::Connection, 
    Script, ToRedisArgs, FromRedisValue,
    Value as RedisValue, RedisError, 
    streams::{StreamRangeReply, StreamId},
};
use crate::backend::values::{RuntimeVal, ExecError};
use serde::{Serialize, de::DeserializeOwned};

/// Redis client wrapper with full feature support
pub struct RedisClient {
    connection: Arc<RwLock<Option<Connection>>>,
    url: String,
    pool: Option<Client>,
}

impl RedisClient {
    // =========================================================================
    // Connection Management
    // =========================================================================

    /// Connect to Redis server
    pub async fn connect(url: &str) -> Result<Self, String> {
        let client = Client::open(url)
            .map_err(|e| format!("Failed to create Redis client: {}", e))?;
        
        let connection = client.get_tokio_connection()
            .await
            .map_err(|e| format!("Failed to connect to Redis: {}", e))?;
        
        Ok(Self {
            connection: Arc::new(RwLock::new(Some(connection))),
            url: url.to_string(),
            pool: Some(client),
        })
    }

    /// Connect with connection pooling
    pub async fn connect_pooled(url: &str, pool_size: usize) -> Result<Self, String> {
        // For connection pooling, we use multiple connections
        let client = Client::open(url)
            .map_err(|e| format!("Failed to create Redis client: {}", e))?;
        
        // Pre-warm the pool
        let mut connections = Vec::new();
        for _ in 0..pool_size {
            match client.get_tokio_connection().await {
                Ok(conn) => connections.push(conn),
                Err(_) => break,
            }
        }
        
        Ok(Self {
            connection: Arc::new(RwLock::new(connections.pop())),
            url: url.to_string(),
            pool: Some(client),
        })
    }

    /// Reconnect to Redis
    pub async fn reconnect(&self) -> Result<(), String> {
        if let Some(ref client) = self.pool {
            let connection = client.get_tokio_connection()
                .await
                .map_err(|e| format!("Failed to connect to Redis: {}", e))?;
            
            *self.connection.write().await = Some(connection);
            Ok(())
        } else {
            Err("Client not initialized with pool".to_string())
        }
    }

    /// Get connection from pool
    async fn get_conn(&self) -> Result<impl redis::AsyncCommands, String> {
        let conn_guard = self.connection.write().await;
        if let Some(ref mut conn) = *conn_guard {
            Ok(conn.clone())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // String Operations
    // =========================================================================

    /// Get a value
    pub async fn get(&self, key: &str) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.get(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set a value with optional expiration
    pub async fn set(&self, key: &str, value: &str) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.set(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set a value with expiration (in seconds)
    pub async fn set_ex(&self, key: &str, value: &str, expire_secs: u64) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.set_ex(key, value, expire_secs).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set a value only if it doesn't exist
    pub async fn set_nx(&self, key: &str, value: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.set_nx(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get and set (get old value and set new atomically)
    pub async fn getset(&self, key: &str, value: &str) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.getset(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Append to string
    pub async fn append(&self, key: &str, value: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.append(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get string length
    pub async fn strlen(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.strlen(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get substring
    pub async fn getrange(&self, key: &str, start: i64, end: i64) -> Result<String, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.getrange(key, start, end).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set substring
    pub async fn setrange(&self, key: &str, offset: i64, value: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.setrange(key, offset, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // Key Operations
    // =========================================================================

    /// Delete a key
    pub async fn delete(&self, key: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            let deleted: i64 = c.del(key).await.map_err(|e| e.to_string())?;
            Ok(deleted > 0)
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Delete multiple keys
    pub async fn delete_many(&self, keys: &[&str]) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.del(keys).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Check if key exists
    pub async fn exists(&self, key: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            let exists: i64 = c.exists(key).await.map_err(|e| e.to_string())?;
            Ok(exists > 0)
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Check if multiple keys exist
    pub async fn exists_many(&self, keys: &[&str]) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.exists(keys).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set key expiration
    pub async fn expire(&self, key: &str, seconds: u64) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.expire(key, seconds as i64).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set key expiration with milliseconds
    pub async fn pexpire(&self, key: &str, milliseconds: u64) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.pexpire(key, milliseconds as i64).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get remaining TTL
    pub async fn ttl(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.ttl(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get remaining TTL in milliseconds
    pub async fn pttl(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.pttl(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Remove expiration
    pub async fn persist(&self, key: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.persist(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Rename a key
    pub async fn rename(&self, key: &str, new_key: &str) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.rename(key, new_key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get key type
    pub async fn key_type(&self, key: &str) -> Result<String, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.r#type(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // Counter Operations
    // =========================================================================

    /// Increment value
    pub async fn incr(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.incr(key, 1).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Increment by value
    pub async fn incr_by(&self, key: &str, value: i64) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.incr(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Decrement value
    pub async fn decr(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.decr(key, 1).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Decrement by value
    pub async fn decr_by(&self, key: &str, value: i64) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.decr(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Increment by float
    pub async fn incr_by_float(&self, key: &str, value: f64) -> Result<f64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.incr_by(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // List Operations
    // =========================================================================

    /// Push to list (left)
    pub async fn lpush(&self, key: &str, value: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.lpush(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Push to list (right)
    pub async fn rpush(&self, key: &str, value: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.rpush(key, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Pop from list (left)
    pub async fn lpop(&self, key: &str) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.lpop(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Pop from list (right)
    pub async fn rpop(&self, key: &str) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.rpop(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get list length
    pub async fn llen(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.llen(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get range from list
    pub async fn lrange(&self, key: &str, start: i64, stop: i64) -> Result<Vec<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.lrange(key, start, stop).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get element by index
    pub async fn lindex(&self, key: &str, index: i64) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.lindex(key, index).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set element by index
    pub async fn lset(&self, key: &str, index: i64, value: &str) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.lset(key, index, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Trim list
    pub async fn ltrim(&self, key: &str, start: i64, stop: i64) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.ltrim(key, start, stop).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // Set Operations
    // =========================================================================

    /// Add to set
    pub async fn sadd(&self, key: &str, members: &[&str]) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.sadd(key, members).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Remove from set
    pub async fn srem(&self, key: &str, members: &[&str]) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.srem(key, members).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get all set members
    pub async fn smembers(&self, key: &str) -> Result<Vec<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.smembers(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Check if value is in set
    pub async fn sismember(&self, key: &str, member: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.sismember(key, member).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get set cardinality
    pub async fn scard(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.scard(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get random member from set
    pub async fn srandmember(&self, key: &str) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.srandmember(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // Hash Operations
    // =========================================================================

    /// Set hash field
    pub async fn hset(&self, key: &str, field: &str, value: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hset(key, field, value).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Set multiple hash fields
    pub async fn hset_many(&self, key: &str, fields: &[(impl AsRef<str>, impl AsRef<str>)]) -> Result<(), String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            let map: Vec<(&str, &str)> = fields.iter()
                .map(|(f, v)| (f.as_ref(), v.as_ref()))
                .collect();
            c.hset_multiple(key, &map).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get hash field
    pub async fn hget(&self, key: &str, field: &str) -> Result<Option<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hget(key, field).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get all hash fields
    pub async fn hgetall(&self, key: &str) -> Result<HashMap<String, String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hgetall(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Delete hash fields
    pub async fn hdel(&self, key: &str, fields: &[&str]) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hdel(key, fields).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Check if hash field exists
    pub async fn hexists(&self, key: &str, field: &str) -> Result<bool, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hexists(key, field).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get hash length
    pub async fn hlen(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hlen(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get hash keys
    pub async fn hkeys(&self, key: &str) -> Result<Vec<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hkeys(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get hash values
    pub async fn hvals(&self, key: &str) -> Result<Vec<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.hvals(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // Sorted Set Operations
    // =========================================================================

    /// Add to sorted set
    pub async fn zadd(&self, key: &str, score: f64, member: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.zadd(key, member, score).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get score from sorted set
    pub async fn zscore(&self, key: &str, member: &str) -> Result<Option<f64>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.zscore(key, member).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get range by score
    pub async fn zrangebyscore(&self, key: &str, min: &str, max: &str) -> Result<Vec<String>, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.zrangebyscore(key, min, max).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Get sorted set cardinality
    pub async fn zcard(&self, key: &str) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.zcard(key).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Remove from sorted set
    pub async fn zrem(&self, key: &str, members: &[&str]) -> Result<i64, String> {
        let mut conn = self.connection.write().await;
        if let Some(ref mut c) = *conn {
            c.zrem(key, members).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    // =========================================================================
    // Cache Helpers
    // =========================================================================

    /// Cache a value with JSON serialization
    pub async fn cache_set<T: Serialize>(&self, key: &str, value: &T, expire_secs: u64) -> Result<(), String> {
        let json = serde_json::to_string(value)
            .map_err(|e| format!("Serialization error: {}", e))?;
        self.set_ex(key, &json, expire_secs).await
    }

    /// Get and deserialize cached value
    pub async fn cache_get<T: for<'de> DeserializeOwned>(&self, key: &str) -> Result<Option<T>, String> {
        if let Some(json) = self.get(key).await? {
            let value = serde_json::from_str(&json)
                .map_err(|e| format!("Deserialization error: {}", e))?;
            Ok(Some(value))
        } else {
            Ok(None)
        }
    }

    /// Cache with sliding expiration (reset TTL on access)
    pub async fn cache_get_with_sliding<T: for<'de> DeserializeOwned>(&self, key: &str, expire_secs: u64) -> Result<Option<T>, String> {
        let result = self.cache_get(key).await?;
        
        if result.is_some() {
            // Reset expiration
            let _: () = self.expire(key, expire_secs).await?;
        }
        
        Ok(result)
    }
}

// ============================================================================
// Distributed Locks
// ============================================================================

pub struct DistributedLock {
    client: Arc<RedisClient>,
    key: String,
    value: String,
    ttl_secs: u64,
}

impl DistributedLock {
    /// Acquire a distributed lock with retry
    pub async fn acquire(
        client: &RedisClient,
        key: &str,
        ttl_secs: u64,
        retry_interval_ms: u64,
        retry_count: usize,
    ) -> Result<Option<Self>, String> {
        let lock_key = format!("lock:{}", key);
        let lock_value = uuid::Uuid::new_v4().to_string();
        
        for _ in 0..retry_count {
            // Try to set the lock with NX and EX (atomic)
            let mut conn = client.connection.write().await;
            if let Some(ref mut c) = *conn {
                let result: bool = redis::cmd("SET")
                    .arg(&lock_key)
                    .arg(&lock_value)
                    .arg("NX")
                    .arg("EX")
                    .arg(ttl_secs)
                    .query_async(c)
                    .await
                    .map_err(|e| e.to_string())?;
                
                if result {
                    return Ok(Some(Self {
                        client: Arc::new(client.clone()),
                        key: lock_key,
                        value: lock_value,
                        ttl_secs,
                    }));
                }
            }
            
            // Wait before retry
            sleep(Duration::from_millis(retry_interval_ms)).await;
        }
        
        Ok(None)
    }

    /// Acquire lock without retry
    pub async fn try_acquire(
        client: &RedisClient,
        key: &str,
        ttl_secs: u64,
    ) -> Result<Option<Self>, String> {
        Self::acquire(client, key, ttl_secs, 0, 1).await
    }

    /// Release the lock (only if we own it)
    pub async fn release(&self) -> Result<bool, String> {
        // Lua script to atomically check and delete
        let script = r#"
            if redis.call("get", KEYS[1]) == ARGV[1] then
                return redis.call("del", KEYS[1])
            else
                return 0
            end
        "#;
        
        let mut conn = self.client.connection.write().await;
        if let Some(ref mut c) = *conn {
            let result: i64 = redis::Script::new(script)
                .key(&self.key)
                .arg(&self.value)
                .invoke_async(c)
                .await
                .map_err(|e| e.to_string())?;
            Ok(result > 0)
        } else {
            Err("Not connected to Redis".to_string())
        }
    }

    /// Extend lock TTL
    pub async fn extend(&self, additional_secs: u64) -> Result<bool, String> {
        let script = r#"
            if redis.call("get", KEYS[1]) == ARGV[1] then
                return redis.call("expire", KEYS[1], ARGV[2])
            else
                return 0
            end
        "#;
        
        let mut conn = self.client.connection.write().await;
        if let Some(ref mut c) = *conn {
            let result: i64 = redis::Script::new(script)
                .key(&self.key)
                .arg(&self.value)
                .arg(additional_secs)
                .invoke_async(c)
                .await
                .map_err(|e| e.to_string())?;
            Ok(result > 0)
        } else {
            Err("Not connected to Redis".to_string())
        }
    }
}

impl Clone for RedisClient {
    fn clone(&self) -> Self {
        Self {
            connection: self.connection.clone(),
            url: self.url.clone(),
            pool: self.pool.clone(),
        }
    }
}

// ============================================================================
// Pub/Sub
// ============================================================================

/// Pub/Sub message receiver
pub struct PubSubReceiver {
    receiver: mpsc::Receiver<String>,
}

impl PubSubReceiver {
    /// Receive next message
    pub async fn recv(&mut self) -> Option<String> {
        self.receiver.recv().await
    }
}

/// Pub/Sub client
pub struct PubSubClient {
    client: Client,
}

impl PubSubClient {
    pub async fn connect(url: &str) -> Result<Self, String> {
        let client = Client::open(url)
            .map_err(|e| format!("Failed to create Redis client: {}", e))?;
        Ok(Self { client })
    }

    /// Subscribe to channels
    pub async fn subscribe(&self, channels: &[&str]) -> Result<PubSubReceiver, String> {
        let conn = self.client.get_tokio_connection()
            .await
            .map_err(|e| format!("Failed to connect: {}", e))?;
        
        let (tx, rx) = mpsc::channel::<String>(100);
        
        tokio::spawn(async move {
            let mut pubsub = conn.into_pubsub();
            
            for channel in channels {
                if let Err(e) = pubsub.subscribe(*channel).await {
                    tracing::error!("Failed to subscribe to {}: {}", channel, e);
                }
            }
            
            let mut stream = pubsub.on_message();
            
            while let Some(msg) = stream.next().await {
                let payload: String = msg.get_payload().unwrap_or_default();
                if tx.send(payload).await.is_err() {
                    break;
                }
            }
        });
        
        Ok(PubSubReceiver { receiver: rx })
    }

    /// Subscribe to patterns (e.g., "news:*")
    pub async fn psubscribe(&self, patterns: &[&str]) -> Result<PubSubReceiver, String> {
        let conn = self.client.get_tokio_connection()
            .await
            .map_err(|e| format!("Failed to connect: {}", e))?;
        
        let (tx, rx) = mpsc::channel::<String>(100);
        
        tokio::spawn(async move {
            let mut pubsub = conn.into_pubsub();
            
            for pattern in patterns {
                if let Err(e) = pubsub.psubscribe(*pattern).await {
                    tracing::error!("Failed to psubscribe to {}: {}", pattern, e);
                }
            }
            
            let mut stream = pubsub.on_message();
            
            while let Some(msg) = stream.next().await {
                let payload: String = msg.get_payload().unwrap_or_default();
                if tx.send(payload).await.is_err() {
                    break;
                }
            }
        });
        
        Ok(PubSubReceiver { receiver: rx })
    }

    /// Publish to a channel
    pub async fn publish(&self, channel: &str, message: &str) -> Result<i64, String> {
        let mut conn = self.client.get_tokio_connection()
            .await
            .map_err(|e| format!("Failed to connect: {}", e))?;
        
        conn.publish(channel, message).await.map_err(|e| e.to_string())
    }
}

// ============================================================================
// Lua Scripting
// ============================================================================

/// Lua script runner
pub struct ScriptRunner {
    script: String,
    keys: Vec<String>,
    args: Vec<String>,
}

impl ScriptRunner {
    pub fn new(script: &str) -> Self {
        Self {
            script: script.to_string(),
            keys: Vec::new(),
            args: Vec::new(),
        }
    }

    pub fn key(mut self, key: &str) -> Self {
        self.keys.push(key.to_string());
        self
    }

    pub fn keys(mut self, keys: Vec<&str>) -> Self {
        self.keys = keys.into_iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn arg<T: ToString>(mut self, arg: T) -> Self {
        self.args.push(arg.to_string());
        self
    }

    pub fn args<T: ToString>(mut self, args: Vec<T>) -> Self {
        self.args = args.into_iter().map(|s| s.to_string()).collect();
        self
    }

    pub async fn run(&self, client: &RedisClient) -> Result<String, String> {
        let mut conn = client.connection.write().await;
        if let Some(ref mut c) = *conn {
            let script = redis::Script::new(&self.script);
            let mut cmd = script;
            
            for key in &self.keys {
                cmd = cmd.key(key);
            }
            
            for arg in &self.args {
                cmd = cmd.arg(arg);
            }
            
            let result: String = cmd.invoke_async(c)
                .await
                .map_err(|e| e.to_string())?;
            Ok(result)
        } else {
            Err("Not connected to Redis".to_string())
        }
    }
}

// Common Lua scripts
pub mod scripts {
    /// Increment if exists
    pub const INCR_IF_EXISTS: &str = r#"
        if redis.call("exists", KEYS[1]) == 1 then
            return redis.call("incr", KEYS[1])
        else
            return nil
        end
    "#;

    /// Set if not exists with TTL
    pub const SETNX_EX: &str = r#"
        if redis.call("exists", KEYS[1]) == 0 then
            redis.call("set", KEYS[1], ARGV[1])
            redis.call("expire", KEYS[1], ARGV[2])
            return 1
        else
            return 0
        end
    "#;

    /// Remove all keys matching pattern
    pub const DEL_PATTERN: &str = r#"
        local keys = redis.call("keys", KEYS[1])
        local count = 0
        for _, key in ipairs(keys) do
            redis.call("del", key)
            count = count + 1
        end
        return count
    "#;

    /// Get multiple keys
    pub const MGET_EXISTING: &str = r#"
        local result = {}
        for _, key in ipairs(KEYS) do
            if redis.call("exists", key) == 1 then
                table.insert(result, redis.call("get", key))
            else
                table.insert(result, nil)
            end
        end
        return result
    "#;

    /// Atomic counter with limit
    pub const INCR_LIMITED: &str = r#"
        local current = redis.call("incr", KEYS[1])
        if tonumber(current) > tonumber(ARGV[1]) then
            redis.call("decr", KEYS[1])
            return -1
        end
        return current
    "#;

    /// HINCRBY with float
    pub const HINCRBYFLOAT: &str = r#"
        local current = redis.call("hget", KEYS[1], ARGV[1])
        if current == false then
            current = 0
        end
        local new = tonumber(current) + tonumber(ARGV[2])
        redis.call("hset", KEYS[1], ARGV[1], tostring(new))
        return tostring(new)
    "#;
}

// ============================================================================
// Pipeline
// ============================================================================

/// Redis pipeline for batch operations
pub struct RedisPipeline {
    commands: Vec<(String, Vec<String>)>,
}

impl RedisPipeline {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    pub fn get(&mut self, key: &str) -> &mut Self {
        self.commands.push(("GET".to_string(), vec![key.to_string()]));
        self
    }

    pub fn set(&mut self, key: &str, value: &str) -> &mut Self {
        self.commands.push(("SET".to_string(), vec![key.to_string(), value.to_string()]));
        self
    }

    pub fn hget(&mut self, key: &str, field: &str) -> &mut Self {
        self.commands.push(("HGET".to_string(), vec![key.to_string(), field.to_string()]));
        self
    }

    pub fn hset(&mut self, key: &str, field: &str, value: &str) -> &mut Self {
        self.commands.push(("HSET".to_string(), vec![key.to_string(), field.to_string(), value.to_string()]));
        self
    }

    pub async fn execute(&self, client: &RedisClient) -> Result<Vec<redis::Value>, String> {
        let mut conn = client.connection.write().await;
        if let Some(ref mut c) = *conn {
            let mut pipe = redis::pipe();
            
            for (cmd, args) in &self.commands {
                match cmd.as_str() {
                    "GET" => { pipe.get(&args[0]); }
                    "SET" => { pipe.set(&args[0], &args[1]); }
                    "HGET" => { pipe.hget(&args[0], &args[1]); }
                    "HSET" => { pipe.hset(&args[0], &args[1], &args[2]); }
                    _ => {}
                }
            }
            
            pipe.query_async(c).await.map_err(|e| e.to_string())
        } else {
            Err("Not connected to Redis".to_string())
        }
    }
}

impl Default for RedisPipeline {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Transaction Support
// ============================================================================

/// Redis transaction (MULTI/EXEC)
pub struct RedisTransaction {
    commands: Vec<(String, Vec<String>)>,
}

impl RedisTransaction {
    pub fn new() -> Self {
        Self {
            commands: Vec::new(),
        }
    }

    pub fn get(&mut self, key: &str) -> &mut Self {
        self.commands.push(("GET".to_string(), vec![key.to_string()]));
        self
    }

    pub fn set(&mut self, key: &str, value: &str) -> &mut Self {
        self.commands.push(("SET".to_string(), vec![key.to_string(), value.to_string()]));
        self
    }

    pub fn del(&mut self, key: &str) -> &mut Self {
        self.commands.push(("DEL".to_string(), vec![key.to_string()]));
        self
    }

    pub fn hget(&mut self, key: &str, field: &str) -> &mut Self {
        self.commands.push(("HGET".to_string(), vec![key.to_string(), field.to_string()]));
        self
    }

    pub async fn execute(&self, client: &RedisClient) -> Result<Vec<redis::Value>, String> {
        let mut conn = client.connection.write().await;
        if let Some(ref mut c) = *conn {
            let _: () = redis::cmd("MULTI").query_async(c).await.map_err(|e| e.to_string())?;
            
            for (cmd, args) in &self.commands {
                match cmd.as_str() {
                    "GET" => { let _: () = redis::cmd("GET").arg(&args[0]).query_async(c).await.map_err(|e| e.to_string())?; }
                    "SET" => { let _: () = redis::cmd("SET").arg(&args[0]).arg(&args[1]).query_async(c).await.map_err(|e| e.to_string())?; }
                    "DEL" => { let _: () = redis::cmd("DEL").arg(&args[0]).query_async(c).await.map_err(|e| e.to_string())?; }
                    "HGET" => { let _: () = redis::cmd("HGET").arg(&args[0]).arg(&args[1]).query_async(c).await.map_err(|e| e.to_string())?; }
                    _ => {}
                }
            }
            
            let result: Vec<redis::Value> = redis::cmd("EXEC").query_async(c).await.map_err(|e| e.to_string())?;
            Ok(result)
        } else {
            Err("Not connected to Redis".to_string())
        }
    }
}

impl Default for RedisTransaction {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Cluster Support (Stub)
// ============================================================================

/// Redis cluster client (simplified implementation)
pub struct RedisCluster {
    nodes: Vec<String>,
}

impl RedisCluster {
    /// Create cluster client from seed nodes
    pub fn new(seed_nodes: &[&str]) -> Self {
        Self {
            nodes: seed_nodes.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Get a client for a specific node
    pub async fn get_client(&self, node_index: usize) -> Result<RedisClient, String> {
        if node_index >= self.nodes.len() {
            return Err("Invalid node index".to_string());
        }
        RedisClient::connect(&self.nodes[node_index]).await
    }

    /// Get number of nodes
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Get node URLs
    pub fn nodes(&self) -> &[String] {
        &self.nodes
    }
}

// ============================================================================
// Global Redis Instance
// ============================================================================

use once_cell::sync::Lazy;

static REDIS_CLIENT: Lazy<RwLock<Option<RedisClient>>> = Lazy::new(|| RwLock::new(None));

/// Connect and set the global Redis client
pub async fn connect(url: &str) -> Result<(), String> {
    let client = RedisClient::connect(url).await?;
    *REDIS_CLIENT.write().await = Some(client);
    Ok(())
}

/// Get the global Redis client
pub async fn client() -> Option<RedisClient> {
    REDIS_CLIENT.read().await.clone()
}

/// Disconnect the global client
pub async fn disconnect() {
    *REDIS_CLIENT.write().await = None;
}

// ============================================================================
// WClang Built-in Redis Functions
// ============================================================================

/// Built-in Redis functions for WClang
pub fn call_redis_builtin(name: &str, args: &[RuntimeVal]) -> Result<RuntimeVal, ExecError> {
    match name {
        "redis_set" => {
            if args.len() < 2 {
                return Err(ExecError::Error("redis_set requires key and value".to_string()));
            }
            let key = format!("{}", &args[0]);
            let value = format!("{}", &args[1]);
            
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(async {
                if let Some(client) = client().await {
                    client.set(&key, &value).await
                } else {
                    Err("Redis not connected".to_string())
                }
            });
            
            match result {
                Ok(_) => Ok(RuntimeVal::Bool(true)),
                Err(e) => Err(ExecError::Error(e)),
            }
        }
        "redis_get" => {
            if args.is_empty() {
                return Err(ExecError::Error("redis_get requires key".to_string()));
            }
            let key = format!("{}", &args[0]);
            
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(async {
                if let Some(client) = client().await {
                    client.get(&key).await
                } else {
                    Err("Redis not connected".to_string())
                }
            });
            
            match result {
                Ok(opt) => Ok(opt.map(|s| RuntimeVal::String(s)).unwrap_or(RuntimeVal::Null)),
                Err(e) => Err(ExecError::Error(e)),
            }
        }
        "redis_delete" => {
            if args.is_empty() {
                return Err(ExecError::Error("redis_delete requires key".to_string()));
            }
            let key = format!("{}", &args[0]);
            
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(async {
                if let Some(client) = client().await {
                    client.delete(&key).await
                } else {
                    Err("Redis not connected".to_string())
                }
            });
            
            match result {
                Ok(_) => Ok(RuntimeVal::Bool(true)),
                Err(e) => Err(ExecError::Error(e)),
            }
        }
        "redis_exists" => {
            if args.is_empty() {
                return Err(ExecError::Error("redis_exists requires key".to_string()));
            }
            let key = format!("{}", &args[0]);
            
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(async {
                if let Some(client) = client().await {
                    client.exists(&key).await
                } else {
                    Err("Redis not connected".to_string())
                }
            });
            
            match result {
                Ok(exists) => Ok(RuntimeVal::Bool(exists)),
                Err(e) => Err(ExecError::Error(e)),
            }
        }
        "redis_connect" => {
            if args.is_empty() {
                return Err(ExecError::Error("redis_connect requires url".to_string()));
            }
            let url = format!("{}", &args[0]);
            
            let rt = tokio::runtime::Runtime::new().unwrap();
            let result = rt.block_on(connect(&url));
            
            match result {
                Ok(_) => Ok(RuntimeVal::Bool(true)),
                Err(e) => Err(ExecError::Error(e)),
            }
        }
        _ => Err(ExecError::Error(format!("Unknown redis function: {}", name))),
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pipeline() {
        let mut pipeline = RedisPipeline::new();
        pipeline.get("key1").set("key2", "value2");
        assert_eq!(pipeline.commands.len(), 2);
    }

    #[test]
    fn test_transaction() {
        let mut tx = RedisTransaction::new();
        tx.get("key1").set("key2", "value2");
        assert_eq!(tx.commands.len(), 2);
    }

    #[test]
    fn test_script_runner() {
        let runner = ScriptRunner::new(scripts::INCR_IF_EXISTS)
            .key("counter")
            .arg("10");
        
        assert_eq!(runner.keys.len(), 1);
        assert_eq!(runner.args.len(), 1);
    }

    #[test]
    fn test_cluster() {
        let cluster = RedisCluster::new(&["redis://localhost:7000", "redis://localhost:7001"]);
        assert_eq!(cluster.node_count(), 2);
    }
}
