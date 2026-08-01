// src/runtime/auth.rs
//! Authentication System for WClang
//! Provides JWT tokens, session management, password hashing, and middleware support.

use crate::backend::values::{RuntimeVal, ExecError};
use jsonwebtoken::{encode, decode, Header, Algorithm, EncodingKey, DecodingKey, Validation};
use serde::{Serialize, Deserialize};
use sha2::{Sha256, Digest};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use once_cell::sync::Lazy;
use chrono::{DateTime, Utc, Duration};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// Subject (user ID)
    pub sub: String,
    /// Expiration time (as UTC timestamp)
    pub exp: usize,
    /// Issued at (as UTC timestamp)
    pub iat: usize,
    /// Not before (as UTC timestamp)
    pub nbf: Option<usize>,
    /// JWT ID (unique identifier)
    pub jti: Option<String>,
    /// Custom claims
    #[serde(flatten)]
    pub extra: HashMap<String, serde_json::Value>,
}

impl Claims {
    pub fn new(user_id: &str, expires_in_secs: i64) -> Self {
        let now = Utc::now();
        let exp = (now + Duration::seconds(expires_in_secs)).timestamp() as usize;
        let iat = now.timestamp() as usize;
        
        Self {
            sub: user_id.to_string(),
            exp,
            iat,
            nbf: None,
            jti: Some(uuid::Uuid::new_v4().to_string()),
            extra: HashMap::new(),
        }
    }

    pub fn with_claim(mut self, key: &str, value: serde_json::Value) -> Self {
        self.extra.insert(key.to_string(), value);
        self
    }

    pub fn get_claim(&self, key: &str) -> Option<&serde_json::Value> {
        self.extra.get(key)
    }

    pub fn is_expired(&self) -> bool {
        let now = Utc::now().timestamp() as usize;
        self.exp < now
    }
}

/// Authentication configuration
#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub jwt_algorithm: Algorithm,
    pub token_expiry_secs: i64,
    pub refresh_token_expiry_secs: i64,
    pub issuer: Option<String>,
    pub audience: Option<String>,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            jwt_secret: std::env::var("WCLANG_JWT_SECRET")
                .unwrap_or_else(|_| "default-secret-change-in-production".to_string()),
            jwt_algorithm: Algorithm::HS256,
            token_expiry_secs: 3600, // 1 hour
            refresh_token_expiry_secs: 604800, // 7 days
            issuer: Some("wclang".to_string()),
            audience: Some("wclang-app".to_string()),
        }
    }
}

/// Authentication manager
pub struct AuthManager {
    config: AuthConfig,
    sessions: Arc<RwLock<HashMap<String, Session>>>,
    refresh_tokens: Arc<RwLock<HashMap<String, RefreshToken>>>,
}

#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub user_id: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub ip_address: Option<String>,
    pub user_agent: Option<String>,
    pub data: HashMap<String, RuntimeVal>,
}

#[derive(Debug, Clone)]
pub struct RefreshToken {
    pub token: String,
    pub user_id: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub session_id: String,
}

impl AuthManager {
    pub fn new(config: AuthConfig) -> Self {
        Self {
            config,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            refresh_tokens: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(AuthConfig::default())
    }

    /// Create a new JWT token
    pub fn create_token(&self, user_id: &str) -> Result<String, AuthError> {
        self.create_token_with_claims(user_id, HashMap::new())
    }

    /// Create a JWT token with custom claims
    pub fn create_token_with_claims(
        &self, 
        user_id: &str, 
        claims: HashMap<String, serde_json::Value>
    ) -> Result<String, AuthError> {
        let mut jwt_claims = Claims::new(user_id, self.config.token_expiry_secs);
        
        if let Some(issuer) = &self.config.issuer {
            jwt_claims = jwt_claims.with_claim("iss", serde_json::Value::String(issuer.clone()));
        }
        if let Some(audience) = &self.config.audience {
            jwt_claims = jwt_claims.with_claim("aud", serde_json::Value::String(audience.clone()));
        }
        
        for (key, value) in claims {
            jwt_claims = jwt_claims.with_claim(&key, value);
        }

        let mut validation = Validation::new(self.config.jwt_algorithm);
        validation.set_issuer(&[self.config.issuer.as_deref().unwrap_or("")]);
        validation.set_audience(&[self.config.audience.as_deref().unwrap_or("")]);

        let header = Header::new(self.config.jwt_algorithm);
        
        encode(
            &header,
            &jwt_claims,
            &EncodingKey::from_secret(self.config.jwt_secret.as_bytes()),
        ).map_err(|e| AuthError::TokenCreation(e.to_string()))
    }

    /// Verify and decode a JWT token
    pub fn verify_token(&self, token: &str) -> Result<Claims, AuthError> {
        let mut validation = Validation::new(self.config.jwt_algorithm);
        
        if let Some(issuer) = &self.config.issuer {
            validation.set_issuer(&[issuer.as_str()]);
        }
        if let Some(audience) = &self.config.audience {
            validation.set_audience(&[audience.as_str()]);
        }

        let token_data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(self.config.jwt_secret.as_bytes()),
            &validation,
        ).map_err(|e| AuthError::TokenVerification(e.to_string()))?;

        Ok(token_data.claims)
    }

    /// Extract token from Authorization header
    pub fn extract_token(&self, auth_header: &str) -> Option<String> {
        if auth_header.starts_with("Bearer ") {
            Some(auth_header[7..].to_string())
        } else {
            None
        }
    }

    /// Create a new session
    pub async fn create_session(
        &self,
        user_id: &str,
        ip_address: Option<String>,
        user_agent: Option<String>,
    ) -> Result<Session, AuthError> {
        let session_id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now();
        let expires_at = now + Duration::seconds(self.config.token_expiry_secs);

        let session = Session {
            id: session_id.clone(),
            user_id: user_id.to_string(),
            created_at: now,
            expires_at,
            ip_address,
            user_agent,
            data: HashMap::new(),
        };

        let mut sessions = self.sessions.write().await;
        sessions.insert(session_id, session.clone());

        Ok(session)
    }

    /// Get session by ID
    pub async fn get_session(&self, session_id: &str) -> Option<Session> {
        let sessions = self.sessions.read().await;
        sessions.get(session_id).cloned()
    }

    /// Delete session
    pub async fn delete_session(&self, session_id: &str) -> bool {
        let mut sessions = self.sessions.write().await;
        sessions.remove(session_id).is_some()
    }

    /// Clean up expired sessions
    pub async fn cleanup_expired_sessions(&self) -> usize {
        let now = Utc::now();
        let mut sessions = self.sessions.write().await;
        let expired: Vec<String> = sessions
            .iter()
            .filter(|(_, s)| s.expires_at < now)
            .map(|(id, _)| id.clone())
            .collect();
        
        for id in &expired {
            sessions.remove(id);
        }
        expired.len()
    }

    /// Create a refresh token
    pub async fn create_refresh_token(&self, user_id: &str, session_id: &str) -> Result<RefreshToken, AuthError> {
        let token = uuid::Uuid::new_v4().to_string();
        let now = Utc::now();
        let expires_at = now + Duration::seconds(self.config.refresh_token_expiry_secs);

        let refresh_token = RefreshToken {
            token: token.clone(),
            user_id: user_id.to_string(),
            created_at: now,
            expires_at,
            session_id: session_id.to_string(),
        };

        let mut tokens = self.refresh_tokens.write().await;
        tokens.insert(token.clone(), refresh_token.clone());

        Ok(refresh_token)
    }

    /// Verify refresh token
    pub async fn verify_refresh_token(&self, token: &str) -> Result<RefreshToken, AuthError> {
        let tokens = self.refresh_tokens.read().await;
        
        if let Some(rt) = tokens.get(token) {
            if rt.expires_at < Utc::now() {
                return Err(AuthError::TokenExpired("Refresh token expired".to_string()));
            }
            Ok(rt.clone())
        } else {
            Err(AuthError::TokenNotFound)
        }
    }

    /// Revoke refresh token
    pub async fn revoke_refresh_token(&self, token: &str) -> bool {
        let mut tokens = self.refresh_tokens.write().await;
        tokens.remove(token).is_some()
    }

    /// Get current user ID from token
    pub fn get_user_id(&self, token: &str) -> Result<String, AuthError> {
        let claims = self.verify_token(token)?;
        Ok(claims.sub)
    }
}

/// Authentication errors
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("Token creation failed: {0}")]
    TokenCreation(String),
    
    #[error("Token verification failed: {0}")]
    TokenVerification(String),
    
    #[error("Token expired: {0}")]
    TokenExpired(String),
    
    #[error("Token not found")]
    TokenNotFound,
    
    #[error("Invalid token format: {0}")]
    InvalidFormat(String),
    
    #[error("Password hashing failed: {0}")]
    PasswordHashing(String),
    
    #[error("Password verification failed")]
    PasswordVerification,
    
    #[error("Session not found")]
    SessionNotFound,
    
    #[error("Authorization failed: {0}")]
    Authorization(String),
}

// ============================================================================
// Password Hashing
// ============================================================================

pub mod password {
    use super::*;
    use argon2::{
        password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
        Argon2, 
    };
    use rand::rngs::OsRng;

    /// Hash a password using Argon2
    pub fn hash(password: &str) -> Result<String, AuthError> {
        let salt = SaltString::generate(&mut OsRng);
        let argon2 = Argon2::default();
        
        argon2.hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|e| AuthError::PasswordHashing(e.to_string()))
    }

    /// Verify a password against a hash
    pub fn verify(password: &str, hash: &str) -> Result<bool, AuthError> {
        let parsed_hash = PasswordHash::new(hash)
            .map_err(|e| AuthError::PasswordHashing(e.to_string()))?;
        
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok())
    }

    /// Hash password using SHA256 (simpler, for development)
    pub fn hash_simple(password: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(password.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Verify password using SHA256
    pub fn verify_simple(password: &str, hash: &str) -> bool {
        hash_simple(password) == hash
    }
}

// ============================================================================
// Authorization Middleware
// ============================================================================

pub mod middleware {
    use super::*;

    /// Role-based access control
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub enum Role {
        Admin,
        Moderator,
        User,
        Guest,
    }

    impl Role {
        pub fn from_str(s: &str) -> Self {
            match s.to_lowercase().as_str() {
                "admin" => Role::Admin,
                "moderator" => Role::Moderator,
                "user" => Role::User,
                _ => Role::Guest,
            }
        }

        pub fn as_str(&self) -> &'static str {
            match self {
                Role::Admin => "admin",
                Role::Moderator => "moderator",
                Role::User => "user",
                Role::Guest => "guest",
            }
        }

        pub fn hierarchy_level(&self) -> u8 {
            match self {
                Role::Admin => 100,
                Role::Moderator => 50,
                Role::User => 10,
                Role::Guest => 0,
            }
        }
    }

    /// Permission check result
    #[derive(Debug, Clone)]
    pub enum PermissionResult {
        Allowed,
        Denied(String),
    }

    /// Check if role has permission
    pub fn check_permission(role: &Role, required_role: &Role) -> PermissionResult {
        if role.hierarchy_level() >= required_role.hierarchy_level() {
            PermissionResult::Allowed
        } else {
            PermissionResult::Denied(format!(
                "Role '{}' does not have permission. Required: '{}'",
                role.as_str(),
                required_role.as_str()
            ))
        }
    }

    /// Extract role from claims
    pub fn extract_role(claims: &Claims) -> Role {
        if let Some(role_val) = claims.get_claim("role") {
            if let Some(role_str) = role_val.as_str() {
                return Role::from_str(role_str);
            }
        }
        Role::Guest
    }
}

// ============================================================================
// Global Auth Instance
// ============================================================================

static AUTH_MANAGER: Lazy<AuthManager> = Lazy::new(|| AuthManager::with_defaults());

/// Get the global auth manager
pub fn auth() -> &'static AuthManager {
    &AUTH_MANAGER
}

/// Initialize auth with custom config
pub fn init_auth(config: AuthConfig) {
    *Lazy::force(&AUTH_MANAGER) = AuthManager::new(config);
}

// ============================================================================
// WClang Built-in Functions
// ============================================================================

/// Built-in auth functions for WClang
pub fn call_auth_builtin(name: &str, args: &[RuntimeVal]) -> Result<RuntimeVal, AuthError> {
    match name {
        "createToken" => {
            if args.is_empty() {
                return Err(AuthError::InvalidFormat("createToken requires user_id".to_string()));
            }
            let user_id = format!("{}", &args[0]);
            auth().create_token(&user_id)
                .map(|t| RuntimeVal::String(t))
        }
        "verifyToken" => {
            if args.is_empty() {
                return Err(AuthError::InvalidFormat("verifyToken requires token".to_string()));
            }
            let token = format!("{}", &args[0]);
            match auth().verify_token(&token) {
                Ok(claims) => {
                    let mut map = std::collections::HashMap::new();
                    map.insert("user_id".to_string(), RuntimeVal::String(claims.sub));
                    map.insert("expired".to_string(), RuntimeVal::Bool(claims.is_expired()));
                    Ok(RuntimeVal::Map(map))
                }
                Err(e) => Err(e),
            }
        }
        "hashPassword" => {
            if args.is_empty() {
                return Err(AuthError::InvalidFormat("hashPassword requires password".to_string()));
            }
            let password = format!("{}", &args[0]);
            password::hash(&password)
                .map(|h| RuntimeVal::String(h))
        }
        "verifyPassword" => {
            if args.len() < 2 {
                return Err(AuthError::InvalidFormat("verifyPassword requires password and hash".to_string()));
            }
            let password = format!("{}", &args[0]);
            let hash = format!("{}", &args[1]);
            match password::verify(&password, &hash) {
                Ok(valid) => Ok(RuntimeVal::Bool(valid)),
                Err(_) => Ok(RuntimeVal::Bool(false)),
            }
        }
        _ => Err(AuthError::InvalidFormat(format!("Unknown auth function: {}", name))),
    }
}
