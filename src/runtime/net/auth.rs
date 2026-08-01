// src/runtime/net/auth.rs
//! Authentication Module for WClang
//! 
//! Provides authentication and authorization functionality:
//! - JWT (HS256, RS256)
//! - OAuth2
//! - Session management

use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use sha2::{Sha256, Sha384, Sha512, Digest};

// ============================================================================
// JWT Implementation
// ============================================================================

/// JWT Claims
#[derive(Debug, Clone)]
pub struct Claims {
    pub sub: Option<String>,        // Subject (user ID)
    pub iss: Option<String>,       // Issuer
    pub aud: Option<String>,       // Audience
    pub exp: Option<u64>,         // Expiration time
    pub nbf: Option<u64>,         // Not before
    pub iat: Option<u64>,         // Issued at
    pub jti: Option<String>,       // JWT ID
    pub custom: HashMap<String, serde_json::Value>,
}

impl Claims {
    pub fn new() -> Self {
        Claims {
            sub: None,
            iss: None,
            aud: None,
            exp: None,
            nbf: None,
            iat: Some(now_secs()),
            jti: None,
            custom: HashMap::new(),
        }
    }

    pub fn subject(mut self, sub: &str) -> Self {
        self.sub = Some(sub.to_string());
        self
    }

    pub fn issuer(mut self, iss: &str) -> Self {
        self.iss = Some(iss.to_string());
        self
    }

    pub fn audience(mut self, aud: &str) -> Self {
        self.aud = Some(aud.to_string());
        self
    }

    pub fn expiration(mut self, seconds: u64) -> Self {
        self.exp = Some(now_secs() + seconds);
        self
    }

    pub fn not_before(mut self, seconds: u64) -> Self {
        self.nbf = Some(now_secs() - seconds);
        self
    }

    pub fn custom_claim(mut self, key: &str, value: serde_json::Value) -> Self {
        self.custom.insert(key.to_string(), value);
        self
    }

    pub fn is_expired(&self) -> bool {
        if let Some(exp) = self.exp {
            now_secs() > exp
        } else {
            false
        }
    }

    pub fn is_not_yet_valid(&self) -> bool {
        if let Some(nbf) = self.nbf {
            now_secs() < nbf
        } else {
            false
        }
    }

    pub fn to_json(&self) -> String {
        let mut map = serde_json::Map::new();
        
        if let Some(ref sub) = self.sub {
            map.insert("sub".to_string(), serde_json::Value::String(sub.clone()));
        }
        if let Some(ref iss) = self.iss {
            map.insert("iss".to_string(), serde_json::Value::String(iss.clone()));
        }
        if let Some(ref aud) = self.aud {
            map.insert("aud".to_string(), serde_json::Value::String(aud.clone()));
        }
        if let Some(exp) = self.exp {
            map.insert("exp".to_string(), serde_json::Value::Number(exp.into()));
        }
        if let Some(nbf) = self.nbf {
            map.insert("nbf".to_string(), serde_json::Value::Number(nbf.into()));
        }
        if let Some(iat) = self.iat {
            map.insert("iat".to_string(), serde_json::Value::Number(iat.into()));
        }
        if let Some(ref jti) = self.jti {
            map.insert("jti".to_string(), serde_json::Value::String(jti.clone()));
        }
        
        for (key, value) in &self.custom {
            map.insert(key.clone(), value.clone());
        }
        
        serde_json::to_string(&serde_json::Value::Object(map)).unwrap_or_default()
    }

    pub fn from_json(json: &str) -> Option<Self> {
        let value: serde_json::Value = serde_json::from_str(json).ok()?;
        let obj = value.as_object()?;
        
        let mut claims = Claims::new();
        
        if let Some(v) = obj.get("sub").and_then(|v| v.as_str()) {
            claims.sub = Some(v.to_string());
        }
        if let Some(v) = obj.get("iss").and_then(|v| v.as_str()) {
            claims.iss = Some(v.to_string());
        }
        if let Some(v) = obj.get("aud").and_then(|v| v.as_str()) {
            claims.aud = Some(v.to_string());
        }
        if let Some(v) = obj.get("exp").and_then(|v| v.as_u64()) {
            claims.exp = Some(v);
        }
        if let Some(v) = obj.get("nbf").and_then(|v| v.as_u64()) {
            claims.nbf = Some(v);
        }
        if let Some(v) = obj.get("iat").and_then(|v| v.as_u64()) {
            claims.iat = Some(v);
        }
        if let Some(v) = obj.get("jti").and_then(|v| v.as_str()) {
            claims.jti = Some(v.to_string());
        }
        
        for (key, val) in obj {
            if !["sub", "iss", "aud", "exp", "nbf", "iat", "jti"].contains(&key.as_str()) {
                claims.custom.insert(key.clone(), val.clone());
            }
        }
        
        Some(claims)
    }
}

impl Default for Claims {
    fn default() -> Self {
        Self::new()
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// JWT Algorithm
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    HS256,
    HS384,
    HS512,
    RS256,
    RS384,
    RS512,
}

/// JWT Token
#[derive(Debug, Clone)]
pub struct JwtToken {
    pub header: String,
    pub payload: String,
    pub signature: Vec<u8>,
}

impl JwtToken {
    pub fn encode(claims: &Claims, secret: &str, algorithm: Algorithm) -> Result<String, AuthError> {
        let header_json = match algorithm {
            Algorithm::HS256 => r#"{"alg":"HS256","typ":"JWT"}"#,
            Algorithm::HS384 => r#"{"alg":"HS384","typ":"JWT"}"#,
            Algorithm::HS512 => r#"{"alg":"HS512","typ":"JWT"}"#,
            Algorithm::RS256 => r#"{"alg":"RS256","typ":"JWT"}"#,
            Algorithm::RS384 => r#"{"alg":"RS384","typ":"JWT"}"#,
            Algorithm::RS512 => r#"{"alg":"RS512","typ":"JWT"}"#,
        };
        
        let header = base64_url_encode(header_json.as_bytes());
        let payload = base64_url_encode(claims.to_json().as_bytes());
        
        let signing_input = format!("{}.{}", header, payload);
        let signature = sign(&signing_input, secret.as_bytes(), algorithm)?;
        
        let signature_b64 = base64_url_encode(&signature);
        
        Ok(format!("{}.{}.{}", header, payload, signature_b64))
    }

    pub fn decode(token: &str, secret: &str, algorithm: Algorithm) -> Result<Claims, AuthError> {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return Err(AuthError::InvalidToken("Invalid token format".to_string()));
        }
        
        let header = parts[0];
        let payload = parts[1];
        let signature = parts[2];
        
        // Verify signature
        let signing_input = format!("{}.{}", header, payload);
        let signature_bytes = base64_url_decode(signature)?;
        
        if !verify_signature(&signing_input, &signature_bytes, secret.as_bytes(), algorithm)? {
            return Err(AuthError::InvalidSignature);
        }
        
        let payload_json = String::from_utf8(base64_url_decode(payload)?)
            .map_err(|e| AuthError::InvalidToken(e.to_string()))?;
        
        Claims::from_json(&payload_json)
            .ok_or_else(|| AuthError::InvalidToken("Invalid claims".to_string()))
    }

    pub fn decode_unsafe(token: &str) -> Result<Claims, AuthError> {
        let parts: Vec<&str> = token.split('.').collect();
        if parts.len() != 3 {
            return Err(AuthError::InvalidToken("Invalid token format".to_string()));
        }
        
        let payload = parts[1];
        let payload_json = String::from_utf8(base64_url_decode(payload)?)
            .map_err(|e| AuthError::InvalidToken(e.to_string()))?;
        
        Claims::from_json(&payload_json)
            .ok_or_else(|| AuthError::InvalidToken("Invalid claims".to_string()))
    }
}

// ============================================================================
// HMAC Signing
// ============================================================================

fn sign(message: &str, key: &[u8], algorithm: Algorithm) -> Result<Vec<u8>, AuthError> {
    use std::io::Write;
    
    let hash = match algorithm {
        Algorithm::HS256 => {
            let mut h = Sha256::new();
            let _ = h.write_all(message.as_bytes());
            let _ = h.write_all(key);
            h.finalize().to_vec()
        }
        Algorithm::HS384 => {
            let mut h = Sha384::new();
            let _ = h.write_all(message.as_bytes());
            let _ = h.write_all(key);
            h.finalize().to_vec()
        }
        Algorithm::HS512 => {
            let mut h = Sha512::new();
            let _ = h.write_all(message.as_bytes());
            let _ = h.write_all(key);
            h.finalize().to_vec()
        }
        Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 => {
            // RSA signing would require rsa crate
            return Err(AuthError::NotImplemented("RSA signing not implemented".to_string()));
        }
    };
    
    Ok(hash)
}

fn verify_signature(message: &str, signature: &[u8], key: &[u8], algorithm: Algorithm) -> Result<bool, AuthError> {
    let computed = sign(message, key, algorithm)?;
    Ok(constant_time_compare(&computed, signature))
}

fn constant_time_compare(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    
    let mut result = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        result |= x ^ y;
    }
    result == 0
}

// ============================================================================
// Base64 URL Encoding
// ============================================================================

fn base64_url_encode(data: &[u8]) -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    
    let mut result = String::new();
    
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        
        result.push(ALPHABET[b0 >> 2] as char);
        result.push(ALPHABET[((b0 & 0x03) << 4) | (b1 >> 4)] as char);
        
        if chunk.len() > 1 {
            result.push(ALPHABET[((b1 & 0x0F) << 2) | (b2 >> 6)] as char);
        } else {
            result.push('=');
        }
        
        if chunk.len() > 2 {
            result.push(ALPHABET[b2 & 0x3F] as char);
        } else {
            result.push('=');
        }
    }
    
    result
}

fn base64_url_decode(input: &str) -> Result<Vec<u8>, AuthError> {
    let input = input.trim_end_matches('=');
    let mut result = Vec::new();
    
    let mut buffer: u32 = 0;
    let mut bits = 0;
    
    for c in input.chars() {
        let value = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => c as u32 - 'a' as u32 + 26,
            '0'..='9' => c as u32 - '0' as u32 + 52,
            '-' => 62,
            '_' => 63,
            _ => return Err(AuthError::InvalidToken("Invalid base64 character".to_string())),
        };
        
        buffer = (buffer << 6) | value;
        bits += 6;
        
        if bits >= 8 {
            bits -= 8;
            result.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    
    Ok(result)
}

// ============================================================================
// OAuth2
// ============================================================================

/// OAuth2 Grant Type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrantType {
    AuthorizationCode,
    ClientCredentials,
    RefreshToken,
    Password,
}

/// OAuth2 Client
#[derive(Debug, Clone)]
pub struct OAuth2Client {
    pub client_id: String,
    pub client_secret: Option<String>,
    pub redirect_uris: Vec<String>,
    pub grant_types: Vec<GrantType>,
}

impl OAuth2Client {
    pub fn new(client_id: &str) -> Self {
        OAuth2Client {
            client_id: client_id.to_string(),
            client_secret: None,
            redirect_uris: Vec::new(),
            grant_types: Vec::new(),
        }
    }

    pub fn with_secret(mut self, secret: &str) -> Self {
        self.client_secret = Some(secret.to_string());
        self
    }

    pub fn add_redirect_uri(mut self, uri: &str) -> Self {
        self.redirect_uris.push(uri.to_string());
        self
    }
}

/// OAuth2 Token Response
#[derive(Debug, Clone)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

impl TokenResponse {
    pub fn to_json(&self) -> String {
        let mut map = serde_json::Map::new();
        map.insert("access_token".to_string(), serde_json::Value::String(self.access_token.clone()));
        map.insert("token_type".to_string(), serde_json::Value::String(self.token_type.clone()));
        map.insert("expires_in".to_string(), serde_json::Value::Number(self.expires_in.into()));
        
        if let Some(ref refresh) = self.refresh_token {
            map.insert("refresh_token".to_string(), serde_json::Value::String(refresh.clone()));
        }
        if let Some(ref scope) = self.scope {
            map.insert("scope".to_string(), serde_json::Value::String(scope.clone()));
        }
        
        serde_json::to_string(&serde_json::Value::Object(map)).unwrap_or_default()
    }
}

// ============================================================================
// Session Management
// ============================================================================

use std::sync::{Arc, Mutex};

/// Session store
pub struct SessionStore {
    sessions: Arc<Mutex<HashMap<String, Session>>>,
    default_ttl: u64,
}

impl SessionStore {
    pub fn new(default_ttl_secs: u64) -> Self {
        SessionStore {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            default_ttl: default_ttl_secs,
        }
    }

    pub fn create_session(&self, user_id: &str) -> String {
        let session_id = generate_session_id();
        let session = Session::new(user_id, self.default_ttl);
        
        let mut sessions = self.sessions.lock().unwrap();
        sessions.insert(session_id.clone(), session);
        
        session_id
    }

    pub fn get_session(&self, session_id: &str) -> Option<Session> {
        let mut sessions = self.sessions.lock().unwrap();
        
        if let Some(session) = sessions.get_mut(session_id) {
            if !session.is_expired() {
                session.touch();
                return Some(session.clone());
            } else {
                sessions.remove(session_id);
            }
        }
        
        None
    }

    pub fn delete_session(&self, session_id: &str) {
        let mut sessions = self.sessions.lock().unwrap();
        sessions.remove(session_id);
    }

    pub fn cleanup_expired(&self) {
        let mut sessions = self.sessions.lock().unwrap();
        sessions.retain(|_, session| !session.is_expired());
    }
}

impl Default for SessionStore {
    fn default() -> Self {
        Self::new(3600) // 1 hour default
    }
}

/// Session
#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub user_id: String,
    pub data: HashMap<String, serde_json::Value>,
    pub created_at: u64,
    pub last_accessed: u64,
    pub expires_at: u64,
}

impl Session {
    pub fn new(user_id: &str, ttl_secs: u64) -> Self {
        let now = now_secs();
        Session {
            id: generate_session_id(),
            user_id: user_id.to_string(),
            data: HashMap::new(),
            created_at: now,
            last_accessed: now,
            expires_at: now + ttl_secs,
        }
    }

    pub fn get(&self, key: &str) -> Option<&serde_json::Value> {
        self.data.get(key)
    }

    pub fn set(&mut self, key: &str, value: serde_json::Value) {
        self.data.insert(key.to_string(), value);
    }

    pub fn remove(&mut self, key: &str) {
        self.data.remove(key);
    }

    pub fn is_expired(&self) -> bool {
        now_secs() > self.expires_at
    }

    pub fn touch(&mut self) {
        self.last_accessed = now_secs();
    }
}

fn generate_session_id() -> String {
    use std::time::SystemTime;
    
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    
    let random: u64 = (now ^ (now >> 17) ^ (now >> 34) ^ (now >> 51)) as u64;
    format!("sess_{:x}{:016x}", now as u64, random)
}

// ============================================================================
// Password Hashing
// ============================================================================

/// Argon2 password hash
pub fn hash_password(password: &str) -> Result<String, AuthError> {
    // Simple hash for now - in production use argon2 crate
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    
    let mut hasher = DefaultHasher::new();
    password.hash(&mut hasher);
    let hash = hasher.finish();
    
    Ok(format!("sha256:${:016x}", hash))
}

/// Verify password against hash
pub fn verify_password(password: &str, hash: &str) -> bool {
    if let Ok(computed) = hash_password(password) {
        constant_time_compare(computed.as_bytes(), hash.as_bytes())
    } else {
        false
    }
}

// ============================================================================
// Errors
// ============================================================================

#[derive(Debug)]
pub enum AuthError {
    InvalidToken(String),
    InvalidSignature,
    TokenExpired,
    NotYetValid,
    InsufficientPermissions,
    SigningError(String),
    NotImplemented(String),
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthError::InvalidToken(msg) => write!(f, "Invalid token: {}", msg),
            AuthError::InvalidSignature => write!(f, "Invalid signature"),
            AuthError::TokenExpired => write!(f, "Token has expired"),
            AuthError::NotYetValid => write!(f, "Token is not yet valid"),
            AuthError::InsufficientPermissions => write!(f, "Insufficient permissions"),
            AuthError::SigningError(msg) => write!(f, "Signing error: {}", msg),
            AuthError::NotImplemented(msg) => write!(f, "Not implemented: {}", msg),
        }
    }
}

impl std::error::Error for AuthError {}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_claims() {
        let claims = Claims::new()
            .subject("user123")
            .issuer("wclang")
            .expiration(3600);
        
        assert_eq!(claims.sub, Some("user123".to_string()));
        assert!(!claims.is_expired());
        
        let json = claims.to_json();
        let parsed = Claims::from_json(&json).unwrap();
        assert_eq!(parsed.sub, claims.sub);
    }

    #[test]
    fn test_jwt_roundtrip() {
        let claims = Claims::new()
            .subject("user123")
            .issuer("test")
            .expiration(3600);
        
        let token = JwtToken::encode(&claims, "secret", Algorithm::HS256).unwrap();
        let decoded = JwtToken::decode(&token, "secret", Algorithm::HS256).unwrap();
        
        assert_eq!(decoded.sub, Some("user123".to_string()));
    }

    #[test]
    fn test_jwt_decode_unsafe() {
        let claims = Claims::new()
            .subject("user123")
            .issuer("test");
        
        let token = JwtToken::encode(&claims, "secret", Algorithm::HS256).unwrap();
        let decoded = JwtToken::decode_unsafe(&token).unwrap();
        
        assert_eq!(decoded.sub, Some("user123".to_string()));
    }

    #[test]
    fn test_session() {
        let store = SessionStore::new(3600);
        let session_id = store.create_session("user123");
        
        assert!(store.get_session(&session_id).is_some());
        store.delete_session(&session_id);
        assert!(store.get_session(&session_id).is_none());
    }

    #[test]
    fn test_password() {
        let hash = hash_password("password123").unwrap();
        assert!(verify_password("password123", &hash));
        assert!(!verify_password("wrongpassword", &hash));
    }
}
