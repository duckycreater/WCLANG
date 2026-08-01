// src/runtime/net.rs
//! Network Module for WClang
//! 
//! Provides comprehensive networking functionality:
//! - HTTP Server and Client
//! - Database ORM (SQLite, PostgreSQL)
//! - Authentication (JWT, OAuth2)
//! - API Framework

pub mod http;
pub mod database;
pub mod auth;

pub use http::*;
pub use database::*;
pub use auth::*;
