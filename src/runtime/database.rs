// src/runtime/database.rs
//! Database ORM for WClang - Built on SQLx
//! Provides async database operations with SQLite and PostgreSQL support.

use crate::backend::values::{RuntimeVal, ExecError};
use sqlx::{
    sqlite::{SqlitePool, SqlitePoolOptions, Sqlite, SqliteRow},
    postgres::{PgPool, PgPoolOptions, PgRow},
    mysql::{MySqlPool, MySqlPoolOptions, MySqlRow},
    Row, Column, TypeInfo,
    any::{AnyPool, AnyPoolOptions, AnyRow},
};
use sqlx::pool::PoolOptions;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use once_cell::sync::Lazy;
use chrono::{DateTime, Utc};
use serde::{Serialize, de::DeserializeOwned};
use std::any::Any;

#[derive(Debug, Clone)]
pub enum DatabasePool {
    Sqlite(Arc<SqlitePool>),
    Postgres(Arc<PgPool>),
    MySql(Arc<MySqlPool>),
    Any(Arc<AnyPool>),
}

/// Database connection configuration
#[derive(Debug, Clone)]
pub struct DatabaseConfig {
    pub url: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub connect_timeout: u64,
    pub idle_timeout: u64,
}

impl Default for DatabaseConfig {
    fn default() -> Self {
        Self {
            url: "sqlite:./wclang.db".to_string(),
            max_connections: 10,
            min_connections: 1,
            connect_timeout: 30,
            idle_timeout: 600,
        }
    }
}

impl DatabaseConfig {
    pub fn new(url: &str) -> Self {
        Self {
            url: url.to_string(),
            ..Default::default()
        }
    }

    pub fn with_pool_size(mut self, max: u32, min: u32) -> Self {
        self.max_connections = max;
        self.min_connections = min;
        self
    }

    pub fn with_timeout(mut self, connect: u64, idle: u64) -> Self {
        self.connect_timeout = connect;
        self.idle_timeout = idle;
        self
    }
}

/// Database connection wrapper
pub struct Database {
    pool: DatabasePool,
    config: DatabaseConfig,
}

impl Database {
    /// Connect to database
    pub async fn connect(config: DatabaseConfig) -> Result<Self, String> {
        let pool = if config.url.starts_with("sqlite:") {
            let pool = SqlitePoolOptions::new()
                .max_connections(config.max_connections)
                .min_connections(config.min_connections)
                .acquire_timeout(std::time::Duration::from_secs(config.connect_timeout))
                .idle_timeout(std::time::Duration::from_secs(config.idle_timeout))
                .connect(&config.url)
                .await
                .map_err(|e| format!("SQLite connection failed: {}", e))?;
            DatabasePool::Sqlite(Arc::new(pool))
        } else if config.url.starts_with("postgres://") || config.url.starts_with("postgresql://") {
            let pool = PgPoolOptions::new()
                .max_connections(config.max_connections)
                .min_connections(config.min_connections)
                .acquire_timeout(std::time::Duration::from_secs(config.connect_timeout))
                .idle_timeout(std::time::Duration::from_secs(config.idle_timeout))
                .connect(&config.url)
                .await
                .map_err(|e| format!("PostgreSQL connection failed: {}", e))?;
            DatabasePool::Postgres(Arc::new(pool))
        } else if config.url.starts_with("mysql://") {
            let pool = MySqlPoolOptions::new()
                .max_connections(config.max_connections)
                .min_connections(config.min_connections)
                .acquire_timeout(std::time::Duration::from_secs(config.connect_timeout))
                .idle_timeout(std::time::Duration::from_secs(config.idle_timeout))
                .connect(&config.url)
                .await
                .map_err(|e| format!("MySQL connection failed: {}", e))?;
            DatabasePool::MySql(Arc::new(pool))
        } else {
            let pool = AnyPoolOptions::new()
                .max_connections(config.max_connections)
                .connect(&config.url)
                .await
                .map_err(|e| format!("Database connection failed: {}", e))?;
            DatabasePool::Any(Arc::new(pool))
        };

        Ok(Self { pool, config })
    }

    /// Connect using connection string
    pub async fn open(url: &str) -> Result<Self, String> {
        Self::connect(DatabaseConfig::new(url)).await
    }

    /// Execute a query (INSERT, UPDATE, DELETE)
    pub async fn execute(&self, query: &str) -> Result<ExecutionResult, String> {
        match &self.pool {
            DatabasePool::Sqlite(pool) => {
                let result = sqlx::query(query)
                    .execute(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(ExecutionResult {
                    rows_affected: result.rows_affected(),
                    last_insert_id: result.last_insert_rowid() as i64,
                })
            }
            DatabasePool::Postgres(pool) => {
                let result = sqlx::query(query)
                    .execute(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(ExecutionResult {
                    rows_affected: result.rows_affected(),
                    last_insert_id: 0,
                })
            }
            DatabasePool::MySql(pool) => {
                let result = sqlx::query(query)
                    .execute(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(ExecutionResult {
                    rows_affected: result.rows_affected(),
                    last_insert_id: result.last_insert_id() as i64,
                })
            }
            DatabasePool::Any(pool) => {
                let result = sqlx::query(query)
                    .execute(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(ExecutionResult {
                    rows_affected: result.rows_affected(),
                    last_insert_id: 0,
                })
            }
        }
    }

    /// Query and fetch all rows
    pub async fn query(&self, query: &str) -> Result<Vec<RowData>, String> {
        match &self.pool {
            DatabasePool::Sqlite(pool) => {
                let rows = sqlx::query(query)
                    .fetch_all(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(rows.into_iter().map(|row| RowData::from_sqlite_row(&row)).collect())
            }
            DatabasePool::Postgres(pool) => {
                let rows = sqlx::query(query)
                    .fetch_all(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(rows.into_iter().map(|row| RowData::from_pg_row(&row)).collect())
            }
            DatabasePool::MySql(pool) => {
                let rows = sqlx::query(query)
                    .fetch_all(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(rows.into_iter().map(|row| RowData::from_mysql_row(&row)).collect())
            }
            DatabasePool::Any(pool) => {
                let rows = sqlx::query(query)
                    .fetch_all(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(rows.into_iter().map(|row| RowData::from_any_row(&row)).collect())
            }
        }
    }

    /// Query and fetch one row
    pub async fn query_one(&self, query: &str) -> Result<Option<RowData>, String> {
        match &self.pool {
            DatabasePool::Sqlite(pool) => {
                let row = sqlx::query(query)
                    .fetch_optional(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(row.map(|r| RowData::from_sqlite_row(&r)))
            }
            DatabasePool::Postgres(pool) => {
                let row = sqlx::query(query)
                    .fetch_optional(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(row.map(|r| RowData::from_pg_row(&r)))
            }
            DatabasePool::MySql(pool) => {
                let row = sqlx::query(query)
                    .fetch_optional(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(row.map(|r| RowData::from_mysql_row(&r)))
            }
            DatabasePool::Any(pool) => {
                let row = sqlx::query(query)
                    .fetch_optional(pool.as_ref())
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(row.map(|r| RowData::from_any_row(&r)))
            }
        }
    }

    /// Begin transaction
    pub async fn begin_transaction(&self) -> Result<Transaction, String> {
        match &self.pool {
            DatabasePool::Sqlite(pool) => {
                let tx = pool.begin().await.map_err(|e| e.to_string())?;
                Ok(Transaction::Sqlite(tx))
            }
            DatabasePool::Postgres(pool) => {
                let tx = pool.begin().await.map_err(|e| e.to_string())?;
                Ok(Transaction::Postgres(tx))
            }
            DatabasePool::MySql(pool) => {
                let tx = pool.begin().await.map_err(|e| e.to_string())?;
                Ok(Transaction::MySql(tx))
            }
            DatabasePool::Any(pool) => {
                let tx = pool.begin().await.map_err(|e| e.to_string())?;
                Ok(Transaction::Any(tx))
            }
        }
    }

    /// Check if table exists
    pub async fn table_exists(&self, table_name: &str) -> Result<bool, String> {
        let query = match &self.pool {
            DatabasePool::Sqlite(_) => {
                format!("SELECT name FROM sqlite_master WHERE type='table' AND name='{}'", table_name)
            }
            DatabasePool::Postgres(_) => {
                format!("SELECT table_name FROM information_schema.tables WHERE table_name = '{}'", table_name)
            }
            DatabasePool::MySql(_) => {
                format!("SHOW TABLES LIKE '{}'", table_name)
            }
            DatabasePool::Any(_) => {
                format!("SELECT 1 FROM {} LIMIT 1", table_name)
            }
        };

        let result = self.query_one(&query).await?;
        Ok(result.is_some())
    }

    /// Get table schema
    pub async fn get_schema(&self, table_name: &str) -> Result<Vec<ColumnInfo>, String> {
        let query = match &self.pool {
            DatabasePool::Sqlite(_) => {
                format!("PRAGMA table_info({})", table_name)
            }
            DatabasePool::Postgres(_) => {
                format!(
                    "SELECT column_name, data_type, is_nullable, column_default \
                     FROM information_schema.columns \
                     WHERE table_name = '{}' ORDER BY ordinal_position",
                    table_name
                )
            }
            DatabasePool::MySql(_) => {
                format!(
                    "SELECT COLUMN_NAME, DATA_TYPE, IS_NULLABLE, COLUMN_DEFAULT \
                     FROM INFORMATION_SCHEMA.COLUMNS \
                     WHERE TABLE_NAME = '{}'",
                    table_name
                )
            }
            DatabasePool::Any(_) => {
                return Err("Schema query not supported for this database".to_string());
            }
        };

        let rows = self.query(&query).await?;
        Ok(rows.into_iter().map(|r| ColumnInfo::from_row(&r)).collect())
    }

    /// Close the database connection
    pub async fn close(&self) -> Result<(), String> {
        match &self.pool {
            DatabasePool::Sqlite(pool) => { pool.close().await; }
            DatabasePool::Postgres(pool) => { pool.close().await; }
            DatabasePool::MySql(pool) => { pool.close().await; }
            DatabasePool::Any(pool) => { pool.close().await; }
        }
        Ok(())
    }
}

/// Transaction wrapper
pub enum Transaction {
    Sqlite(sqlx::Transaction<'static, Sqlite>),
    Postgres(sqlx::Transaction<'static, sqlx::Postgres>),
    MySql(sqlx::Transaction<'static, sqlx::MySql>),
    Any(sqlx::Transaction<'static, sqlx::Any>),
}

impl Transaction {
    pub async fn commit(self) -> Result<(), String> {
        match self {
            Transaction::Sqlite(tx) => tx.commit().await.map_err(|e| e.to_string()),
            Transaction::Postgres(tx) => tx.commit().await.map_err(|e| e.to_string()),
            Transaction::MySql(tx) => tx.commit().await.map_err(|e| e.to_string()),
            Transaction::Any(tx) => tx.commit().await.map_err(|e| e.to_string()),
        }
    }

    pub async fn rollback(self) -> Result<(), String> {
        match self {
            Transaction::Sqlite(tx) => tx.rollback().await.map_err(|e| e.to_string()),
            Transaction::Postgres(tx) => tx.rollback().await.map_err(|e| e.to_string()),
            Transaction::MySql(tx) => tx.rollback().await.map_err(|e| e.to_string()),
            Transaction::Any(tx) => tx.rollback().await.map_err(|e| e.to_string()),
        }
    }
}

/// Result of executing a query
#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub rows_affected: u64,
    pub last_insert_id: i64,
}

/// Row data as a map
#[derive(Debug, Clone)]
pub struct RowData {
    pub columns: Vec<String>,
    pub values: HashMap<String, RuntimeVal>,
}

impl RowData {
    fn from_sqlite_row(row: &SqliteRow) -> Self {
        let columns: Vec<String> = row.columns().iter().map(|c| c.name().to_string()).collect();
        let mut values = HashMap::new();
        
        for (i, col) in columns.iter().enumerate() {
            let value = if let Ok(v) = row.try_get::<i64, _>(i) {
                RuntimeVal::Int(v)
            } else if let Ok(v) = row.try_get::<f64, _>(i) {
                RuntimeVal::Float(v)
            } else if let Ok(v) = row.try_get::<String, _>(i) {
                RuntimeVal::String(v)
            } else if let Ok(v) = row.try_get::<bool, _>(i) {
                RuntimeVal::Bool(v)
            } else {
                RuntimeVal::Null
            };
            values.insert(col.clone(), value);
        }
        
        Self { columns, values }
    }

    fn from_pg_row(row: &PgRow) -> Self {
        let columns: Vec<String> = row.columns().iter().map(|c| c.name().to_string()).collect();
        let mut values = HashMap::new();
        
        for (i, col) in columns.iter().enumerate() {
            let value = if let Ok(v) = row.try_get::<i64, _>(i) {
                RuntimeVal::Int(v)
            } else if let Ok(v) = row.try_get::<f64, _>(i) {
                RuntimeVal::Float(v)
            } else if let Ok(v) = row.try_get::<String, _>(i) {
                RuntimeVal::String(v)
            } else if let Ok(v) = row.try_get::<bool, _>(i) {
                RuntimeVal::Bool(v)
            } else {
                RuntimeVal::Null
            };
            values.insert(col.clone(), value);
        }
        
        Self { columns, values }
    }

    fn from_mysql_row(row: &MySqlRow) -> Self {
        let columns: Vec<String> = row.columns().iter().map(|c| c.name().to_string()).collect();
        let mut values = HashMap::new();
        
        for (i, col) in columns.iter().enumerate() {
            let value = if let Ok(v) = row.try_get::<i64, _>(i) {
                RuntimeVal::Int(v)
            } else if let Ok(v) = row.try_get::<f64, _>(i) {
                RuntimeVal::Float(v)
            } else if let Ok(v) = row.try_get::<String, _>(i) {
                RuntimeVal::String(v)
            } else if let Ok(v) = row.try_get::<bool, _>(i) {
                RuntimeVal::Bool(v)
            } else {
                RuntimeVal::Null
            };
            values.insert(col.clone(), value);
        }
        
        Self { columns, values }
    }

    fn from_any_row(row: &AnyRow) -> Self {
        let columns: Vec<String> = row.columns().iter().map(|c| c.name().to_string()).collect();
        let mut values = HashMap::new();
        
        for (i, col) in columns.iter().enumerate() {
            let value = if let Ok(v) = row.try_get::<i64, _>(i) {
                RuntimeVal::Int(v)
            } else if let Ok(v) = row.try_get::<f64, _>(i) {
                RuntimeVal::Float(v)
            } else if let Ok(v) = row.try_get::<String, _>(i) {
                RuntimeVal::String(v)
            } else if let Ok(v) = row.try_get::<bool, _>(i) {
                RuntimeVal::Bool(v)
            } else {
                RuntimeVal::Null
            };
            values.insert(col.clone(), value);
        }
        
        Self { columns, values }
    }

    /// Get value by column name
    pub fn get(&self, col: &str) -> Option<&RuntimeVal> {
        self.values.get(col)
    }

    /// Convert to JSON
    pub fn to_json(&self) -> String {
        let mut map = serde_json::Map::new();
        for (k, v) in &self.values {
            map.insert(k.clone(), runtime_val_to_json(v));
        }
        serde_json::to_string(&map).unwrap_or_else(|_| "{}".to_string())
    }
}

fn runtime_val_to_json(val: &RuntimeVal) -> serde_json::Value {
    match val {
        RuntimeVal::Int(i) => serde_json::Value::Number((*i).into()),
        RuntimeVal::Float(f) => serde_json::Number::from_f64(*f)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        RuntimeVal::String(s) => serde_json::Value::String(s.clone()),
        RuntimeVal::Bool(b) => serde_json::Value::Bool(*b),
        RuntimeVal::Null => serde_json::Value::Null,
        RuntimeVal::Array(arr) => {
            serde_json::Value::Array(arr.iter().map(runtime_val_to_json).collect())
        }
        RuntimeVal::Map(m) => {
            let map: serde_json::Map<String, serde_json::Value> = m
                .iter()
                .map(|(k, v)| (k.clone(), runtime_val_to_json(v)))
                .collect();
            serde_json::Value::Object(map)
        }
        _ => serde_json::Value::Null,
    }
}

/// Column information
#[derive(Debug, Clone)]
pub struct ColumnInfo {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub default_value: Option<String>,
}

impl ColumnInfo {
    fn from_row(row: &RowData) -> Self {
        Self {
            name: row.get("name").or_else(|| row.get("column_name"))
                .map(|v| format!("{}", v))
                .unwrap_or_default(),
            data_type: row.get("type").or_else(|| row.get("data_type"))
                .map(|v| format!("{}", v))
                .unwrap_or_default(),
            nullable: row.get("notnull")
                .map(|v| match v {
                    RuntimeVal::Int(i) => i == 0,
                    _ => true,
                })
                .unwrap_or(true),
            default_value: row.get("dflt_value").or_else(|| row.get("column_default"))
                .map(|v| format!("{}", v)),
        }
    }
}

// ============================================================================
// Query Builder
// ============================================================================

pub struct QueryBuilder {
    table: String,
    select_cols: Option<Vec<String>>,
    where_clause: Option<String>,
    order_by: Option<(String, bool)>,
    limit_val: Option<u64>,
    offset_val: Option<u64>,
}

impl QueryBuilder {
    pub fn new(table: &str) -> Self {
        Self {
            table: table.to_string(),
            select_cols: None,
            where_clause: None,
            order_by: None,
            limit_val: None,
            offset_val: None,
        }
    }

    pub fn select(mut self, cols: Vec<&str>) -> Self {
        self.select_cols = Some(cols.into_iter().map(|s| s.to_string()).collect());
        self
    }

    pub fn where_clause(mut self, clause: &str) -> Self {
        self.where_clause = Some(clause.to_string());
        self
    }

    pub fn order_by(mut self, col: &str, asc: bool) -> Self {
        self.order_by = Some((col.to_string(), asc));
        self
    }

    pub fn limit(mut self, n: u64) -> Self {
        self.limit_val = Some(n);
        self
    }

    pub fn offset(mut self, n: u64) -> Self {
        self.offset_val = Some(n);
        self
    }

    pub fn build_select(&self) -> String {
        let cols = self.select_cols.as_ref()
            .map(|c| c.join(", "))
            .unwrap_or_else(|| "*".to_string());
        
        let mut query = format!("SELECT {} FROM {}", cols, self.table);
        
        if let Some(where_clause) = &self.where_clause {
            query.push_str(&format!(" WHERE {}", where_clause));
        }
        
        if let Some((col, asc)) = &self.order_by {
            query.push_str(&format!(" ORDER BY {} {}", col, if *asc { "ASC" } else { "DESC" }));
        }
        
        if let Some(limit) = self.limit_val {
            query.push_str(&format!(" LIMIT {}", limit));
        }
        
        if let Some(offset) = self.offset_val {
            query.push_str(&format!(" OFFSET {}", offset));
        }
        
        query
    }

    pub fn build_count(&self) -> String {
        let mut query = format!("SELECT COUNT(*) as count FROM {}", self.table);
        
        if let Some(where_clause) = &self.where_clause {
            query.push_str(&format!(" WHERE {}", where_clause));
        }
        
        query
    }
}

// ============================================================================
// Global Database Registry
// ============================================================================

use std::collections::HashMap as StdHashMap;

static DB_REGISTRY: Lazy<RwLock<StdHashMap<String, Database>>> = 
    Lazy::new(|| RwLock::new(StdHashMap::new()));

/// Register a named database connection
pub async fn register_db(name: &str, db: Database) {
    let mut registry = DB_REGISTRY.write().await;
    registry.insert(name.to_string(), db);
}

/// Get a registered database connection
pub async fn get_db(name: &str) -> Option<Database> {
    let registry = DB_REGISTRY.read().await;
    registry.get(name).cloned()
}

/// List all registered databases
pub async fn list_dbs() -> Vec<String> {
    let registry = DB_REGISTRY.read().await;
    registry.keys().cloned().collect()
}
