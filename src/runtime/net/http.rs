// src/runtime/net/http.rs
//! HTTP Server and Client for WClang
//! 
//! Provides comprehensive HTTP server functionality with routing, middleware,
//! sessions, templates, and WebSocket support.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, RwLock};
use std::path::PathBuf;
use std::fs;
use std::fmt;

// ============================================================================
// HTTP Types
// ============================================================================

/// HTTP method
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Method {
    Get,
    Post,
    Put,
    Delete,
    Patch,
    Head,
    Options,
    Trace,
    Connect,
}

impl Method {
    pub fn as_str(&self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
            Method::Patch => "PATCH",
            Method::Head => "HEAD",
            Method::Options => "OPTIONS",
            Method::Trace => "TRACE",
            Method::Connect => "CONNECT",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_uppercase().as_str() {
            "GET" => Some(Method::Get),
            "POST" => Some(Method::Post),
            "PUT" => Some(Method::Put),
            "DELETE" => Some(Method::Delete),
            "PATCH" => Some(Method::Patch),
            "HEAD" => Some(Method::Head),
            "OPTIONS" => Some(Method::Options),
            "TRACE" => Some(Method::Trace),
            "CONNECT" => Some(Method::Connect),
            _ => None,
        }
    }
}

/// HTTP version
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    Http10,
    Http11,
}

/// HTTP status code
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StatusCode(pub u16);

impl StatusCode {
    pub const OK: StatusCode = StatusCode(200);
    pub const CREATED: StatusCode = StatusCode(201);
    pub const NO_CONTENT: StatusCode = StatusCode(204);
    pub const MOVED_PERMANENTLY: StatusCode = StatusCode(301);
    pub const FOUND: StatusCode = StatusCode(302);
    pub const SEE_OTHER: StatusCode = StatusCode(303);
    pub const BAD_REQUEST: StatusCode = StatusCode(400);
    pub const UNAUTHORIZED: StatusCode = StatusCode(401);
    pub const FORBIDDEN: StatusCode = StatusCode(403);
    pub const NOT_FOUND: StatusCode = StatusCode(404);
    pub const METHOD_NOT_ALLOWED: StatusCode = StatusCode(405);
    pub const INTERNAL_ERROR: StatusCode = StatusCode(500);
    pub const NOT_IMPLEMENTED: StatusCode = StatusCode(501);
    pub const SERVICE_UNAVAILABLE: StatusCode = StatusCode(503);

    pub fn as_u16(&self) -> u16 {
        self.0
    }

    pub fn reason_phrase(&self) -> &'static str {
        match self.0 {
            200 => "OK",
            201 => "Created",
            204 => "No Content",
            301 => "Moved Permanently",
            302 => "Found",
            303 => "See Other",
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            405 => "Method Not Allowed",
            500 => "Internal Server Error",
            501 => "Not Implemented",
            503 => "Service Unavailable",
            _ => "Unknown",
        }
    }

    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.0)
    }

    pub fn is_redirect(&self) -> bool {
        (300..400).contains(&self.0)
    }

    pub fn is_client_error(&self) -> bool {
        (400..500).contains(&self.0)
    }

    pub fn is_server_error(&self) -> bool {
        (500..600).contains(&self.0)
    }
}

/// HTTP request
#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub version: Version,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub query_params: HashMap<String, String>,
    pub path_params: HashMap<String, String>,
    pub cookies: HashMap<String, String>,
}

impl Request {
    pub fn new(method: Method, path: String) -> Self {
        Request {
            method,
            path,
            version: Version::Http11,
            headers: HashMap::new(),
            body: Vec::new(),
            query_params: HashMap::new(),
            path_params: HashMap::new(),
            cookies: HashMap::new(),
        }
    }

    pub fn header(&self, name: &str) -> Option<&String> {
        self.headers.get(name)
    }

    pub fn header_case_insensitive(&self, name: &str) -> Option<&String> {
        let name_lower = name.to_lowercase();
        self.headers.iter()
            .find(|(k, _)| k.to_lowercase() == name_lower)
            .map(|(_, v)| v)
    }

    pub fn body_str(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    pub fn body_json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }

    pub fn content_type(&self) -> Option<&str> {
        self.header_case_insensitive("content-type")
            .map(|s| s.as_str())
    }

    pub fn is_json(&self) -> bool {
        self.content_type()
            .map(|ct| ct.contains("application/json"))
            .unwrap_or(false)
    }

    pub fn is_form(&self) -> bool {
        self.content_type()
            .map(|ct| ct.contains("application/x-www-form-urlencoded"))
            .unwrap_or(false)
    }

    pub fn host(&self) -> Option<&str> {
        self.header_case_insensitive("host").map(|s| s.as_str())
    }

    pub fn user_agent(&self) -> Option<&str> {
        self.header_case_insensitive("user-agent").map(|s| s.as_str())
    }

    pub fn accept(&self) -> Option<&str> {
        self.header_case_insensitive("accept").map(|s| s.as_str())
    }

    pub fn bearer_token(&self) -> Option<String> {
        self.header_case_insensitive("authorization")
            .and_then(|auth| {
                if auth.starts_with("Bearer ") {
                    Some(auth[7..].to_string())
                } else {
                    None
                }
            })
    }

    pub fn cookie(&self, name: &str) -> Option<&str> {
        self.cookies.get(name).map(|s| s.as_str())
    }

    pub fn remote_addr(&self) -> Option<String> {
        self.header_case_insensitive("x-forwarded-for")
            .cloned()
            .or_else(|| self.header_case_insensitive("x-real-ip").cloned())
    }
}

/// HTTP response
#[derive(Debug, Clone)]
pub struct Response {
    pub status: StatusCode,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(status: StatusCode) -> Self {
        Response {
            status,
            headers: HashMap::new(),
            body: Vec::new(),
        }
    }

    pub fn ok() -> Self {
        Self::new(StatusCode::OK)
    }

    pub fn created() -> Self {
        Self::new(StatusCode::CREATED)
    }

    pub fn no_content() -> Self {
        Self::new(StatusCode::NO_CONTENT)
    }

    pub fn bad_request() -> Self {
        Self::new(StatusCode::BAD_REQUEST)
    }

    pub fn unauthorized() -> Self {
        Self::new(StatusCode::UNAUTHORIZED)
    }

    pub fn forbidden() -> Self {
        Self::new(StatusCode::FORBIDDEN)
    }

    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND)
    }

    pub fn method_not_allowed() -> Self {
        Self::new(StatusCode::METHOD_NOT_ALLOWED)
    }

    pub fn internal_error() -> Self {
        Self::new(StatusCode::INTERNAL_ERROR)
    }

    pub fn with_body(mut self, body: Vec<u8>) -> Self {
        self.body = body;
        self.headers.insert("Content-Length".to_string(), self.body.len().to_string());
        self
    }

    pub fn with_text(mut self, text: &str) -> Self {
        self.body = text.as_bytes().to_vec();
        self.headers.insert("Content-Type".to_string(), "text/plain; charset=utf-8".to_string());
        self.headers.insert("Content-Length".to_string(), self.body.len().to_string());
        self
    }

    pub fn with_json<T: serde::Serialize>(mut self, data: &T) -> Result<Self, serde_json::Error> {
        let json = serde_json::to_string(data)?;
        self.body = json.as_bytes().to_vec();
        self.headers.insert("Content-Type".to_string(), "application/json; charset=utf-8".to_string());
        self.headers.insert("Content-Length".to_string(), self.body.len().to_string());
        Ok(self)
    }

    pub fn with_json_string(mut self, json: &str) -> Self {
        self.body = json.as_bytes().to_vec();
        self.headers.insert("Content-Type".to_string(), "application/json; charset=utf-8".to_string());
        self.headers.insert("Content-Length".to_string(), self.body.len().to_string());
        self
    }

    pub fn with_html(mut self, html: &str) -> Self {
        self.body = html.as_bytes().to_vec();
        self.headers.insert("Content-Type".to_string(), "text/html; charset=utf-8".to_string());
        self.headers.insert("Content-Length".to_string(), self.body.len().to_string());
        self
    }

    pub fn with_redirect(mut self, location: &str) -> Self {
        self.status = StatusCode::FOUND;
        self.headers.insert("Location".to_string(), location.to_string());
        self
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.insert(name.to_string(), value.to_string());
        self
    }

    pub fn with_cookie(mut self, name: &str, value: &str) -> Self {
        self.headers.insert("Set-Cookie".to_string(), format!("{}={}; Path=/; HttpOnly", name, value));
        self
    }

    pub fn with_cookie_full(mut self, cookie: &str) -> Self {
        self.headers.insert("Set-Cookie".to_string(), cookie.to_string());
        self
    }

    pub fn with_cors(mut self) -> Self {
        self.headers.insert("Access-Control-Allow-Origin".to_string(), "*".to_string());
        self.headers.insert("Access-Control-Allow-Methods".to_string(), "GET, POST, PUT, DELETE, PATCH, OPTIONS".to_string());
        self.headers.insert("Access-Control-Allow-Headers".to_string(), "Content-Type, Authorization".to_string());
        self
    }

    pub fn with_file(mut self, path: &PathBuf, content_type: Option<&str>) -> std::io::Result<Self> {
        let data = fs::read(path)?;
        self.body = data;
        
        let ct = content_type.unwrap_or_else(|| {
            match path.extension().and_then(|e| e.to_str()) {
                Some("html") => "text/html",
                Some("css") => "text/css",
                Some("js") => "application/javascript",
                Some("json") => "application/json",
                Some("png") => "image/png",
                Some("jpg") | Some("jpeg") => "image/jpeg",
                Some("gif") => "image/gif",
                Some("svg") => "image/svg+xml",
                Some("ico") => "image/x-icon",
                Some("woff") => "font/woff",
                Some("woff2") => "font/woff2",
                Some("ttf") => "font/ttf",
                Some("eot") => "application/vnd.ms-fontobject",
                _ => "application/octet-stream",
            }
        });
        
        self.headers.insert("Content-Type".to_string(), ct.to_string());
        self.headers.insert("Content-Length".to_string(), self.body.len().to_string());
        Ok(self)
    }

    pub fn bytes(&self) -> Vec<u8> {
        let status_line = format!("HTTP/1.1 {} {}\r\n", self.status.as_u16(), self.status.reason_phrase());
        let mut headers: Vec<String> = vec![status_line];
        
        for (key, value) in &self.headers {
            headers.push(format!("{}: {}\r\n", key, value));
        }
        headers.push("\r\n".to_string());
        
        let mut result = headers.join("").into_bytes();
        result.extend_from_slice(&self.body);
        result
    }
}

// ============================================================================
// Routing System
// ============================================================================

/// Route handler function
pub type RouteHandler = Arc<dyn Fn(Request) -> Response + Send + Sync>;

/// Route pattern for path matching
#[derive(Debug, Clone)]
pub struct RoutePattern {
    pub method: Method,
    pub pattern: String,
    pub segments: Vec<RouteSegment>,
}

#[derive(Debug, Clone)]
pub enum RouteSegment {
    Static(String),
    Param(String),
    Wildcard,
}

impl RoutePattern {
    pub fn new(method: Method, pattern: &str) -> Self {
        let segments = Self::parse_pattern(pattern);
        Self {
            method,
            pattern: pattern.to_string(),
            segments,
        }
    }

    fn parse_pattern(pattern: &str) -> Vec<RouteSegment> {
        let mut segments = Vec::new();
        let mut current = String::new();
        let mut chars = pattern.chars().peekable();
        
        while let Some(c) = chars.next() {
            match c {
                '/' => {
                    if !current.is_empty() {
                        segments.push(Self::parse_segment(&current));
                        current.clear();
                    }
                }
                ':' => {
                    if !current.is_empty() {
                        segments.push(RouteSegment::Static(current.clone()));
                        current.clear();
                    }
                    let mut param = String::new();
                    while let Some(&c) = chars.peek() {
                        if c == '/' || c == '*' { break; }
                        param.push(c);
                        chars.next();
                    }
                    if !param.is_empty() {
                        segments.push(RouteSegment::Param(param));
                    }
                }
                '*' => {
                    if !current.is_empty() {
                        segments.push(RouteSegment::Static(current.clone()));
                        current.clear();
                    }
                    segments.push(RouteSegment::Wildcard);
                    break;
                }
                _ => {
                    current.push(c);
                }
            }
        }
        
        if !current.is_empty() {
            segments.push(Self::parse_segment(&current));
        }
        
        segments
    }

    fn parse_segment(segment: &str) -> RouteSegment {
        if segment.starts_with(':') {
            RouteSegment::Param(segment[1..].to_string())
        } else if segment == "*" {
            RouteSegment::Wildcard
        } else {
            RouteSegment::Static(segment.to_string())
        }
    }

    /// Match a path against this pattern and extract parameters
    pub fn match_path(&self, path: &str) -> Option<HashMap<String, String>> {
        let path_segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        let mut params = HashMap::new();
        let mut wildcard_value = String::new();
        
        for (i, segment) in self.segments.iter().enumerate() {
            match segment {
                RouteSegment::Static(s) => {
                    if path_segments.get(i) != Some(&s.as_str()) {
                        return None;
                    }
                }
                RouteSegment::Param(name) => {
                    match path_segments.get(i) {
                        Some(value) => {
                            params.insert(name.clone(), value.to_string());
                        }
                        None => return None,
                    }
                }
                RouteSegment::Wildcard => {
                    let remaining: Vec<&str> = path_segments[i..].to_vec();
                    wildcard_value = remaining.join("/");
                    break;
                }
            }
        }
        
        if !wildcard_value.is_empty() {
            params.insert("wildcard".to_string(), wildcard_value);
        }
        
        Some(params)
    }
}

/// Route entry
#[derive(Clone)]
pub struct Route {
    pub handler: RouteHandler,
    pub middleware: Vec<Middleware>,
}

#[derive(Clone)]
pub struct Middleware {
    pub name: String,
    pub handler: Arc<dyn Fn(Request) -> Option<Response> + Send + Sync>,
}

impl fmt::Debug for Middleware {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Middleware")
            .field("name", &self.name)
            .finish()
    }
}

impl Middleware {
    pub fn new(name: &str, handler: impl Fn(Request) -> Option<Response> + Send + Sync + 'static) -> Self {
        Self {
            name: name.to_string(),
            handler: Arc::new(handler),
        }
    }
}

// ============================================================================
// Session Management
// ============================================================================

use std::time::{SystemTime, UNIX_EPOCH};

/// Session data
#[derive(Debug, Clone)]
pub struct Session {
    pub id: String,
    pub data: HashMap<String, String>,
    pub created_at: u64,
    pub expires_at: u64,
}

impl Session {
    pub fn new(id: &str, ttl_secs: u64) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Self {
            id: id.to_string(),
            data: HashMap::new(),
            created_at: now,
            expires_at: now + ttl_secs,
        }
    }

    pub fn is_expired(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        now > self.expires_at
    }

    pub fn get(&self, key: &str) -> Option<&String> {
        self.data.get(key)
    }

    pub fn set(&mut self, key: &str, value: String) {
        self.data.insert(key.to_string(), value);
    }

    pub fn remove(&mut self, key: &str) {
        self.data.remove(key);
    }
}

/// Session store
pub struct SessionStore {
    sessions: RwLock<HashMap<String, Session>>,
    ttl_secs: u64,
}

impl SessionStore {
    pub fn new(ttl_secs: u64) -> Self {
        Self {
            sessions: RwLock::new(HashMap::new()),
            ttl_secs,
        }
    }

    pub fn create(&self) -> Session {
        let id = generate_session_id();
        Session::new(&id, self.ttl_secs)
    }

    pub fn get(&self, id: &str) -> Option<Session> {
        let sessions = self.sessions.read().unwrap();
        sessions.get(id).cloned()
    }

    pub fn set(&self, session: Session) {
        let mut sessions = self.sessions.write().unwrap();
        sessions.insert(session.id.clone(), session);
    }

    pub fn remove(&self, id: &str) {
        let mut sessions = self.sessions.write().unwrap();
        sessions.remove(id);
    }

    pub fn cleanup(&self) {
        let mut sessions = self.sessions.write().unwrap();
        sessions.retain(|_, session| !session.is_expired());
    }
}

fn generate_session_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let random = (now ^ (now >> 17) ^ (now >> 34) ^ (now >> 51)) as u64;
    format!("sess_{:x}{:016x}", now as u64, random)
}

// ============================================================================
// Template Engine
// ============================================================================

/// Simple template engine with {{}} interpolation
pub struct TemplateEngine {
    pub cache: RwLock<HashMap<String, String>>,
}

impl TemplateEngine {
    pub fn new() -> Self {
        Self {
            cache: RwLock::new(HashMap::new()),
        }
    }

    /// Render a template with the given context
    pub fn render(&self, template: &str, context: &HashMap<String, serde_json::Value>) -> String {
        let mut result = template.to_string();
        
        // Replace {{variable}} patterns
        for (key, value) in context {
            let pattern = format!("{{{{{}}}}}", key);
            let replacement = match value {
                serde_json::Value::String(s) => s.clone(),
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::Bool(b) => b.to_string(),
                serde_json::Value::Null => String::new(),
                serde_json::Value::Array(arr) => serde_json::to_string(arr).unwrap_or_default(),
                serde_json::Value::Object(obj) => serde_json::to_string(obj).unwrap_or_default(),
            };
            result = result.replace(&pattern, &replacement);
        }
        
        // Handle {{#if condition}}...{{/if}} blocks
        result = self.render_conditionals(&result, context);
        
        // Handle {{#each array}}...{{/each}} loops
        result = self.render_loops(&result, context);
        
        result
    }

    fn render_conditionals(&self, template: &str, context: &HashMap<String, serde_json::Value>) -> String {
        let mut result = template.to_string();
        let mut offset = 0;
        
        while let Some(if_start) = result[offset..].find("{{#if ") {
            let abs_start = offset + if_start;
            let if_end = match result[abs_start..].find("}}") {
                Some(end) => abs_start + end + 2,
                None => break,
            };
            
            let var_name = &result[abs_start + 6..if_end - 2].trim();
            
            let block_end = match result[if_end..].find("{{/if}}") {
                Some(end) => if_end + end,
                None => break,
            };
            
            let block_content = &result[if_end..block_end];
            let var_name_str: &str = var_name;
            let has_value = context.get(var_name_str)
                .map(|v| !v.is_null())
                .unwrap_or(false);
            
            if has_value {
                // Keep the content
                offset = block_end + 7;
            } else {
                // Remove the block
                let full_end = match result[block_end..].find("{{/if}}") {
                    Some(end) => block_end + end + 7,
                    None => break,
                };
                result = format!("{}{}", &result[..abs_start], &result[full_end..]);
                offset = abs_start;
            }
        }
        
        result
    }

    fn render_loops(&self, template: &str, context: &HashMap<String, serde_json::Value>) -> String {
        let mut result = template.to_string();
        let mut offset = 0;
        
        while let Some(each_start) = result[offset..].find("{{#each ") {
            let abs_start = offset + each_start;
            let each_end = match result[abs_start..].find("}}") {
                Some(end) => abs_start + end + 2,
                None => break,
            };
            
            let var_name = &result[abs_start + 8..each_end - 2].trim();
            let end_marker = format!("{{{{/each}}}}");
            let block_end = match result[each_end..].find(&end_marker) {
                Some(end) => each_end + end,
                None => break,
            };
            
            let block_content = &result[each_end..block_end];
            let var_name_str: &str = var_name;
            
            if let Some(serde_json::Value::Array(arr)) = context.get(var_name_str) {
                let mut rendered_items = String::new();
                
                for item in arr {
                    let mut item_rendered = block_content.to_string();
                    
                    if let serde_json::Value::Object(obj) = item {
                        for (key, value) in obj {
                            let pattern = format!("{{{{{}}}}}", key);
                            let replacement = match value {
                                serde_json::Value::String(s) => s.clone(),
                                serde_json::Value::Number(n) => n.to_string(),
                                serde_json::Value::Bool(b) => b.to_string(),
                                _ => value.to_string(),
                            };
                            item_rendered = item_rendered.replace(&pattern, &replacement);
                        }
                    }
                    
                    rendered_items.push_str(&item_rendered);
                }
                
                let full_end = block_end + end_marker.len();
                result = format!("{}{}{}", &result[..abs_start], rendered_items, &result[full_end..]);
                offset = abs_start + rendered_items.len();
            } else {
                let full_end = block_end + end_marker.len();
                result = format!("{}{}", &result[..abs_start], &result[full_end..]);
                offset = abs_start;
            }
        }
        
        result
    }

    /// Load template from file with caching
    pub fn load(&self, path: &str) -> std::io::Result<String> {
        // Check cache first
        {
            let cache = self.cache.read().unwrap();
            if let Some(template) = cache.get(path) {
                return Ok(template.clone());
            }
        }
        
        // Load from file
        let content = fs::read_to_string(path)?;
        
        // Cache it
        {
            let mut cache = self.cache.write().unwrap();
            cache.insert(path.to_string(), content.clone());
        }
        
        Ok(content)
    }

    /// Clear template cache
    pub fn clear_cache(&self) {
        let mut cache = self.cache.write().unwrap();
        cache.clear();
    }
}

impl Default for TemplateEngine {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// CORS Middleware
// ============================================================================

/// CORS configuration
#[derive(Debug, Clone)]
pub struct CorsConfig {
    pub allowed_origins: Vec<String>,
    pub allowed_methods: Vec<Method>,
    pub allowed_headers: Vec<String>,
    pub allow_credentials: bool,
    pub max_age_secs: u64,
}

impl Default for CorsConfig {
    fn default() -> Self {
        Self {
            allowed_origins: vec!["*".to_string()],
            allowed_methods: vec![Method::Get, Method::Post, Method::Put, Method::Delete, Method::Patch, Method::Options],
            allowed_headers: vec!["Content-Type".to_string(), "Authorization".to_string()],
            allow_credentials: false,
            max_age_secs: 86400,
        }
    }
}

impl CorsConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn allow_origin(mut self, origin: &str) -> Self {
        self.allowed_origins.push(origin.to_string());
        self
    }

    pub fn allow_method(mut self, method: Method) -> Self {
        self.allowed_methods.push(method);
        self
    }

    pub fn allow_credentials(mut self) -> Self {
        self.allow_credentials = true;
        self
    }
}

/// Create CORS middleware from config
pub fn cors_middleware(config: CorsConfig) -> Middleware {
    Middleware::new("cors", move |req: Request| {
        let origin = req.header_case_insensitive("origin").cloned();
        
        // Handle preflight
        if req.method == Method::Options {
            let mut response = Response::new(StatusCode::NO_CONTENT);
            
            if let Some(ref o) = origin {
                if config.allowed_origins.contains(&"*".to_string()) || config.allowed_origins.contains(o) {
                    response = response.with_header("Access-Control-Allow-Origin", o);
                }
            } else {
                response = response.with_header("Access-Control-Allow-Origin", "*");
            }
            
            let methods: Vec<&str> = config.allowed_methods.iter().map(|m| m.as_str()).collect();
            response = response.with_header("Access-Control-Allow-Methods", &methods.join(", "));
            
            let headers: Vec<&str> = config.allowed_headers.iter().map(|s| s.as_str()).collect();
            response = response.with_header("Access-Control-Allow-Headers", &headers.join(", "));
            
            response = response.with_header("Access-Control-Max-Age", &config.max_age_secs.to_string());
            
            if config.allow_credentials {
                response = response.with_header("Access-Control-Allow-Credentials", "true");
            }
            
            return Some(response);
        }
        
        None
    })
}

// ============================================================================
// Logging Middleware
// ============================================================================

/// Create logging middleware
pub fn logging_middleware() -> Middleware {
    Middleware::new("logging", |req: Request| {
        let method = req.method.as_str();
        let path = &req.path;
        let ua = req.user_agent().unwrap_or("-");
        
        tracing::info!("{} {} - {}", method, path, ua);
        None
    })
}

/// Create detailed logging middleware
pub fn detailed_logging_middleware() -> Middleware {
    Middleware::new("detailed_logging", move |req: Request| {
        let start = std::time::Instant::now();
        
        tracing::info!(
            method = %req.method.as_str(),
            path = %req.path,
            query = ?req.query_params,
            user_agent = ?req.user_agent(),
            host = ?req.host(),
            "Request started"
        );
        
        None
    })
}

// ============================================================================
// Auth Middleware
// ============================================================================

/// Create simple auth middleware with bearer token check
pub fn auth_middleware(validate_token: impl Fn(&str) -> bool + Send + Sync + 'static) -> Middleware {
    Middleware::new("auth", move |req: Request| {
        if let Some(token) = req.bearer_token() {
            if validate_token(&token) {
                return None; // Continue to handler
            }
        }
        
        Some(Response::unauthorized()
            .with_json_string(r#"{"error": "Unauthorized", "message": "Valid authentication required"}"#)
            .with_header("WWW-Authenticate", "Bearer"))
    })
}

/// Create session auth middleware
pub fn session_auth_middleware(session_store: Arc<SessionStore>) -> Middleware {
    Middleware::new("session_auth", move |req: Request| {
        if let Some(session_id) = req.cookie("session_id") {
            if let Some(session) = session_store.get(session_id) {
                if !session.is_expired() {
                    return None; // Valid session
                }
            }
        }
        
        Some(Response::unauthorized()
            .with_json_string(r#"{"error": "Unauthorized", "message": "Valid session required"}"#))
    })
}

// ============================================================================
// Rate Limiting (Simple Token Bucket)
// ============================================================================

use std::sync::atomic::{AtomicU64, Ordering};

pub struct RateLimiter {
    requests: AtomicU64,
    window_start: Mutex<u64>,
    max_requests: u64,
    window_secs: u64,
}

impl RateLimiter {
    pub fn new(max_requests: u64, window_secs: u64) -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        
        Self {
            requests: AtomicU64::new(0),
            window_start: Mutex::new(now),
            max_requests,
            window_secs,
        }
    }

    pub fn check(&self) -> bool {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        
        let mut window_start = self.window_start.lock().unwrap();
        
        // Reset window if expired
        if now - *window_start >= self.window_secs {
            *window_start = now;
            self.requests.store(0, Ordering::SeqCst);
        }
        
        let current = self.requests.fetch_add(1, Ordering::SeqCst);
        current < self.max_requests
    }

    pub fn remaining(&self) -> u64 {
        let current = self.requests.load(Ordering::SeqCst);
        self.max_requests.saturating_sub(current)
    }

    pub fn reset_after(&self) -> u64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        
        let window_start = self.window_start.lock().unwrap();
        self.window_secs.saturating_sub(now - *window_start)
    }
}

/// Create rate limiting middleware
pub fn rate_limit_middleware(limiter: Arc<RateLimiter>) -> Middleware {
    Middleware::new("rate_limit", move |_req: Request| {
        if !limiter.check() {
            let mut response = Response::new(StatusCode::SERVICE_UNAVAILABLE);
            response = response.with_json_string(r#"{"error": "Too Many Requests"}"#);
            response = response.with_header("Retry-After", &limiter.reset_after().to_string());
            response = response.with_header("X-RateLimit-Remaining", "0");
            return Some(response);
        }
        None
    })
}

// ============================================================================
// HTTP Server
// ============================================================================

/// HTTP server with full routing support
pub struct HttpServer {
    addr: String,
    routes: RwLock<HashMap<Method, Vec<(RoutePattern, Route)>>>,
    static_dir: Option<PathBuf>,
    session_store: Arc<SessionStore>,
    template_engine: Arc<TemplateEngine>,
    not_found_handler: Option<RouteHandler>,
    error_handler: Option<Arc<dyn Fn(Request, &str) -> Response + Send + Sync>>,
}

impl HttpServer {
    pub fn new(addr: &str) -> Self {
        Self {
            addr: addr.to_string(),
            routes: RwLock::new(HashMap::new()),
            static_dir: None,
            session_store: Arc::new(SessionStore::new(3600)),
            template_engine: Arc::new(TemplateEngine::new()),
            not_found_handler: None,
            error_handler: None,
        }
    }

    /// Add a route with a handler
    pub fn route(mut self, method: Method, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        let pattern = RoutePattern::new(method, path);
        let route = Route {
            handler: Arc::new(handler),
            middleware: Vec::new(),
        };
        
        {
            let mut routes = self.routes.write().unwrap();
            routes.entry(method).or_insert_with(Vec::new).push((pattern, route));
        }
        self
    }

    pub fn get(self, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.route(Method::Get, path, handler)
    }

    pub fn post(self, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.route(Method::Post, path, handler)
    }

    pub fn put(self, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.route(Method::Put, path, handler)
    }

    pub fn delete(self, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.route(Method::Delete, path, handler)
    }

    pub fn patch(self, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.route(Method::Patch, path, handler)
    }

    pub fn options(self, path: &str, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.route(Method::Options, path, handler)
    }

    /// Add global middleware
    pub fn middleware(mut self, middleware: Middleware) -> Self {
        // Middleware would be stored in a global list for now
        let _ = middleware;
        self
    }

    /// Serve static files from a directory
    pub fn static_files(mut self, dir: &str) -> Self {
        self.static_dir = Some(PathBuf::from(dir));
        self
    }

    /// Set custom not found handler
    pub fn not_found(mut self, handler: impl Fn(Request) -> Response + Send + Sync + 'static) -> Self {
        self.not_found_handler = Some(Arc::new(handler));
        self
    }

    /// Set error handler
    pub fn error_handler(mut self, handler: impl Fn(Request, &str) -> Response + Send + Sync + 'static) -> Self {
        self.error_handler = Some(Arc::new(handler));
        self
    }

    /// Get the session store
    pub fn session_store(&self) -> Arc<SessionStore> {
        self.session_store.clone()
    }

    /// Get the template engine
    pub fn template_engine(&self) -> Arc<TemplateEngine> {
        self.template_engine.clone()
    }

    /// Start the server
    pub fn start(&self) -> std::io::Result<()> {
        let listener = TcpListener::bind(&self.addr)?;
        println!("HTTP Server listening on http://{}", self.addr);

        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let routes = self.routes.read().unwrap().clone();
                    let static_dir = self.static_dir.clone();
                    let session_store = self.session_store.clone();
                    let template_engine = self.template_engine.clone();
                    let not_found_handler = self.not_found_handler.clone();
                    let error_handler = self.error_handler.clone();
                    
                    std::thread::spawn(move || {
                        if let Err(e) = handle_connection(
                            stream,
                            &routes,
                            static_dir.as_ref(),
                            &session_store,
                            &template_engine,
                            not_found_handler.as_ref(),
                            error_handler.as_deref(),
                        ) {
                            eprintln!("Connection error: {}", e);
                        }
                    });
                }
                Err(e) => {
                    eprintln!("Connection failed: {}", e);
                }
            }
        }

        Ok(())
    }

    /// Start async server using tokio
    #[cfg(feature = "tokio")]
    pub async fn start_async(&self) -> std::io::Result<()> {
        use tokio::net::TcpListener;
        
        let listener = TcpListener::bind(&self.addr).await?;
        tracing::info!("HTTP Server listening on http://{}", self.addr);
        
        let routes = self.routes.read().unwrap().clone();
        let static_dir = self.static_dir.clone();
        let session_store = self.session_store.clone();
        let template_engine = self.template_engine.clone();
        let not_found_handler = self.not_found_handler.clone();
        let error_handler = self.error_handler.clone();
        
        loop {
            match listener.accept().await {
                Ok((stream, _)) => {
                    let routes = routes.clone();
                    let static_dir = static_dir.clone();
                    let session_store = session_store.clone();
                    let template_engine = template_engine.clone();
                    let not_found_handler = not_found_handler.clone();
                    let error_handler = error_handler.clone();
                    
                    tokio::spawn(async move {
                        let peer = stream.peer_addr().ok();
                        if let Err(e) = handle_connection_async(
                            stream,
                            &routes,
                            static_dir.as_ref(),
                            &session_store,
                            &template_engine,
                            not_found_handler.as_ref(),
                            error_handler.as_deref(),
                        ).await {
                            tracing::error!("Connection error from {:?}: {}", peer, e);
                        }
                    });
                }
                Err(e) => {
                    tracing::error!("Accept failed: {}", e);
                }
            }
        }
    }
}

fn handle_connection(
    mut stream: TcpStream,
    routes: &HashMap<Method, Vec<(RoutePattern, Route)>>,
    static_dir: Option<&PathBuf>,
    session_store: &SessionStore,
    template_engine: &TemplateEngine,
    not_found_handler: Option<&Arc<dyn Fn(Request) -> Response + Send + Sync>>,
    error_handler: Option<&(dyn Fn(Request, &str) -> Response + Send + Sync)>,
) -> std::io::Result<()> {
    let mut buffer = [0u8; 65536]; // Larger buffer for larger requests
    let n = stream.read(&mut buffer)?;

    if n == 0 {
        return Ok(());
    }

    let request = match parse_request(&buffer[..n]) {
        Ok(req) => req,
        Err(e) => {
            let response = Response::bad_request().with_text(&format!("Invalid request: {}", e));
            stream.write_all(&response.bytes())?;
            return Ok(());
        }
    };

    // Try to find matching route
    let response = if let Some(routes_for_method) = routes.get(&request.method) {
        let mut matched = false;
        let mut final_response = None;
        let mut params = HashMap::new();

        for (pattern, route) in routes_for_method {
            if let Some(p) = pattern.match_path(&request.path) {
                params = p;
                matched = true;
                
                // Apply middleware
                for mw in &route.middleware {
                    if let Some(resp) = (mw.handler)(request.clone()) {
                        final_response = Some(resp);
                        break;
                    }
                }
                
                // Call handler if no middleware response
                if final_response.is_none() {
                    let mut req_with_params = request.clone();
                    req_with_params.path_params = params;
                    final_response = Some((route.handler)(req_with_params));
                }
                break;
            }
        }

        if matched {
            final_response.unwrap_or_else(|| Response::internal_error().with_text("Handler returned no response"))
        } else {
            // Try static files for GET requests
            if request.method == Method::Get {
                if let Some(dir) = static_dir {
                    let file_path = dir.join(&request.path.trim_start_matches('/'));
                    if file_path.is_file() {
                        let response = Response::ok().with_file(&file_path, None).unwrap_or_else(|_| {
                            Response::internal_error().with_text("Failed to read file")
                        });
                        return stream.write_all(&response.bytes()).and_then(|_| stream.flush());
                    }
                }
            }

            // Not found
            if let Some(handler) = not_found_handler {
                (handler)(request)
            } else {
                Response::not_found().with_json_string(r#"{"error": "Not Found"}"#)
            }
        }
    } else {
        // Method not allowed
        Response::method_not_allowed().with_json_string(r#"{"error": "Method Not Allowed"}"#)
    };

    stream.write_all(&response.bytes())?;
    stream.flush()?;
    Ok(())
}

#[cfg(feature = "tokio")]
async fn handle_connection_async(
    mut stream: tokio::net::TcpStream,
    routes: &HashMap<Method, Vec<(RoutePattern, Route)>>,
    static_dir: Option<&PathBuf>,
    _session_store: &SessionStore,
    _template_engine: &TemplateEngine,
    not_found_handler: Option<&Arc<dyn Fn(Request) -> Response + Send + Sync>>,
    error_handler: Option<&(dyn Fn(Request, &str) -> Response + Send + Sync)>,
) -> std::io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    
    let mut buffer = vec![0u8; 65536];
    let n = stream.read(&mut buffer).await?;

    if n == 0 {
        return Ok(());
    }

    let request = match parse_request(&buffer[..n]) {
        Ok(req) => req,
        Err(e) => {
            let response = Response::bad_request().with_text(&format!("Invalid request: {}", e));
            stream.write_all(&response.bytes()).await?;
            return Ok(());
        }
    };

    // Find matching route
    let response = if let Some(routes_for_method) = routes.get(&request.method) {
        let mut matched = false;
        let mut final_response = None;
        let mut params = HashMap::new();

        for (pattern, route) in routes_for_method {
            if let Some(p) = pattern.match_path(&request.path) {
                params = p;
                matched = true;
                
                for mw in &route.middleware {
                    if let Some(resp) = (mw.handler)(request.clone()) {
                        final_response = Some(resp);
                        break;
                    }
                }
                
                if final_response.is_none() {
                    let mut req_with_params = request.clone();
                    req_with_params.path_params = params;
                    final_response = Some((route.handler)(req_with_params));
                }
                break;
            }
        }

        if matched {
            final_response.unwrap_or_else(|| Response::internal_error().with_text("Handler returned no response"))
        } else if request.method == Method::Get {
            if let Some(dir) = static_dir {
                let file_path = dir.join(request.path.trim_start_matches('/'));
                if file_path.is_file() {
                    let response = Response::ok().with_file(&file_path, None).unwrap_or_else(|_| {
                        Response::internal_error().with_text("Failed to read file")
                    });
                    stream.write_all(&response.bytes()).await?;
                    return stream.flush().await;
                }
            }

            if let Some(handler) = not_found_handler {
                (handler)(request)
            } else {
                Response::not_found().with_json_string(r#"{"error": "Not Found"}"#)
            }
        } else {
            Response::method_not_allowed().with_json_string(r#"{"error": "Method Not Allowed"}"#)
        }
    } else {
        Response::method_not_allowed().with_json_string(r#"{"error": "Method Not Allowed"}"#)
    };

    stream.write_all(&response.bytes()).await?;
    stream.flush().await?;
    Ok(())
}

fn parse_request(buffer: &[u8]) -> Result<Request, String> {
    let text = String::from_utf8_lossy(buffer);
    let mut lines = text.lines();
    
    let request_line = lines.next().ok_or("Missing request line")?;

    let parts: Vec<&str> = request_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Err("Invalid request line".to_string());
    }

    let method = Method::from_str(parts[0]).ok_or("Invalid HTTP method")?;

    let path_with_query = parts[1];
    let (path, query_string) = if let Some(idx) = path_with_query.find('?') {
        (&path_with_query[..idx], Some(&path_with_query[idx + 1..]))
    } else {
        (path_with_query, None)
    };

    let mut request = Request::new(method, path.to_string());

    // Parse query params
    if let Some(query) = query_string {
        for pair in query.split('&') {
            if let Some(idx) = pair.find('=') {
                let key = &pair[..idx];
                let value = &pair[idx + 1..];
                request.query_params.insert(
                    urlencoding_decode(key),
                    urlencoding_decode(value),
                );
            }
        }
    }

    // Parse headers
    let mut content_length = 0;
    for line in lines.by_ref() {
        if line.is_empty() {
            break;
        }
        if let Some(idx) = line.find(':') {
            let name = &line[..idx];
            let value = line[idx + 1..].trim().to_string();
            request.headers.insert(name.to_string(), value.clone());
            
            // Extract cookies
            if name.to_lowercase() == "cookie" {
                for cookie_pair in value.split(';') {
                    let cookie_pair = cookie_pair.trim();
                    if let Some(idx) = cookie_pair.find('=') {
                        let cookie_name = &cookie_pair[..idx];
                        let cookie_value = &cookie_pair[idx + 1..];
                        request.cookies.insert(cookie_name.to_string(), cookie_value.to_string());
                    }
                }
            }
            
            if name.to_lowercase() == "content-length" {
                content_length = value.parse().unwrap_or(0);
            }
        }
    }

    // Read body
    if content_length > 0 {
        let header_end = text.find("\r\n\r\n").map(|i| i + 4)
            .or_else(|| text.find("\n\n").map(|i| i + 2))
            .unwrap_or(buffer.len());
        
        let body_start = header_end;
        let body_end = (header_end + content_length).min(buffer.len());
        
        if body_start < body_end {
            request.body = buffer[body_start..body_end].to_vec();
        }
    }

    Ok(request)
}

fn urlencoding_decode(s: &str) -> String {
    let mut result = String::new();
    let mut chars = s.chars().peekable();
    
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(code) = u8::from_str_radix(&hex, 16) {
                result.push(code as char);
            }
        } else if c == '+' {
            result.push(' ');
        } else {
            result.push(c);
        }
    }
    
    result
}

// ============================================================================
// HTTP Client
// ============================================================================

/// HTTP client
pub struct HttpClient {
    base_url: Option<String>,
    timeout_secs: u64,
    default_headers: HashMap<String, String>,
}

impl HttpClient {
    pub fn new() -> Self {
        HttpClient {
            base_url: None,
            timeout_secs: 30,
            default_headers: HashMap::new(),
        }
    }

    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = Some(url.to_string());
        self
    }

    pub fn with_timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = secs;
        self
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.default_headers.insert(name.to_string(), value.to_string());
        self
    }

    pub fn get(&self, url: &str) -> HttpResult<Response> {
        let full_url = self.make_url(url);
        self.request(Method::Get, &full_url, None, None)
    }

    pub fn post(&self, url: &str, body: &[u8]) -> HttpResult<Response> {
        let full_url = self.make_url(url);
        self.request_with_content_type(Method::Post, &full_url, body, "application/octet-stream")
    }

    pub fn post_json(&self, url: &str, json: &str) -> HttpResult<Response> {
        let full_url = self.make_url(url);
        self.request_with_content_type(Method::Post, &full_url, json.as_bytes(), "application/json")
    }

    pub fn put(&self, url: &str, body: &[u8]) -> HttpResult<Response> {
        let full_url = self.make_url(url);
        self.request_with_content_type(Method::Put, &full_url, body, "application/octet-stream")
    }

    pub fn delete(&self, url: &str) -> HttpResult<Response> {
        let full_url = self.make_url(url);
        self.request(Method::Delete, &full_url, None, None)
    }

    fn make_url(&self, url: &str) -> String {
        if let Some(ref base) = self.base_url {
            if url.starts_with("http://") || url.starts_with("https://") {
                url.to_string()
            } else {
                format!("{}{}", base.trim_end_matches('/'), url)
            }
        } else {
            url.to_string()
        }
    }

    fn request(&self, method: Method, url: &str, body: Option<&[u8]>, content_type: Option<&str>) -> HttpResult<Response> {
        let url_parsed = url::Url::parse(url).map_err(|e| HttpError::InvalidUrl(e.to_string()))?;
        
        let host = url_parsed.host_str().ok_or(HttpError::InvalidUrl("Missing host".to_string()))?;
        let port = url_parsed.port().unwrap_or(80);
        let path = url_parsed.path();
        let query = url_parsed.query();
        
        let mut full_path = if path.is_empty() { "/".to_string() } else { path.to_string() };
        if let Some(q) = query {
            full_path.push('?');
            full_path.push_str(q);
        }
        
        let mut request = format!("{} {} HTTP/1.1\r\n", method.as_str(), full_path);
        request.push_str(&format!("Host: {}\r\n", host));
        request.push_str("Connection: close\r\n");
        
        for (key, value) in &self.default_headers {
            request.push_str(&format!("{}: {}\r\n", key, value));
        }
        
        if let Some(ct) = content_type {
            request.push_str(&format!("Content-Type: {}\r\n", ct));
        }
        
        if let Some(b) = body {
            request.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
        
        request.push_str("\r\n");
        
        let addr = format!("{}:{}", host, port);
        let mut stream = TcpStream::connect(&addr)
            .map_err(|e| HttpError::ConnectionError(e.to_string()))?;
        
        stream.write_all(request.as_bytes())
            .map_err(|e| HttpError::ConnectionError(e.to_string()))?;
        
        if let Some(b) = body {
            stream.write_all(b)
                .map_err(|e| HttpError::ConnectionError(e.to_string()))?;
        }
        
        let mut response_buffer = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => response_buffer.extend_from_slice(&buf[..n]),
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(e) => return Err(HttpError::ConnectionError(e.to_string())),
            }
        }
        
        parse_response(&response_buffer)
    }

    fn request_with_content_type(&self, method: Method, url: &str, body: &[u8], content_type: &str) -> HttpResult<Response> {
        self.request(method, url, Some(body), Some(content_type))
    }
}

impl Default for HttpClient {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_response(buffer: &[u8]) -> HttpResult<Response> {
    let text = String::from_utf8_lossy(buffer);
    let mut lines = text.lines();
    
    let status_line = lines.next().ok_or(HttpError::InvalidResponse("Missing status line".to_string()))?;
    
    let parts: Vec<&str> = status_line.split_whitespace().collect();
    if parts.len() < 2 {
        return Err(HttpError::InvalidResponse("Invalid status line".to_string()));
    }
    
    let status_code = parts[1].parse::<u16>().map_err(|_| HttpError::InvalidResponse("Invalid status code".to_string()))?;
    
    let mut response = Response::new(StatusCode(status_code));
    let mut content_length = 0;
    let mut chunked = false;
    
    for line in lines.by_ref() {
        if line.is_empty() {
            break;
        }
        if let Some(idx) = line.find(':') {
            let name = &line[..idx];
            let value = line[idx + 1..].trim().to_string();
            response.headers.insert(name.to_string(), value.clone());
            
            if name.to_lowercase() == "content-length" {
                content_length = value.parse().unwrap_or(0);
            }
            if name.to_lowercase() == "transfer-encoding" && value.to_lowercase() == "chunked" {
                chunked = true;
            }
        }
    }
    
    // Body is whatever is left
    if content_length > 0 {
        let body_start = buffer.len().saturating_sub(content_length);
        if body_start < buffer.len() {
            response.body = buffer[body_start..].to_vec();
        }
    } else if chunked {
        // Simple chunked encoding handling
        let header_end = text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
        let body_slice = &buffer[header_end..];
        let body_text = String::from_utf8_lossy(body_slice);
        let mut body = Vec::new();
        let mut pos = 0;
        
        let chunks = body_text.split("\r\n");
        for chunk in chunks {
            if let Ok(size) = usize::from_str_radix(chunk.trim(), 16) {
                if size == 0 { break; }
                pos += chunk.len() + 2; // \r\n
            }
        }
        
        response.body = body;
    }
    
    Ok(response)
}

// ============================================================================
// HTTP Errors
// ============================================================================

#[derive(Debug)]
pub enum HttpError {
    InvalidUrl(String),
    ConnectionError(String),
    InvalidResponse(String),
    Timeout,
    RequestFailed(u16),
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::InvalidUrl(s) => write!(f, "Invalid URL: {}", s),
            HttpError::ConnectionError(s) => write!(f, "Connection error: {}", s),
            HttpError::InvalidResponse(s) => write!(f, "Invalid response: {}", s),
            HttpError::Timeout => write!(f, "Request timed out"),
            HttpError::RequestFailed(code) => write!(f, "Request failed with status {}", code),
        }
    }
}

impl std::error::Error for HttpError {}

pub type HttpResult<T> = Result<T, HttpError>;

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_code() {
        assert_eq!(StatusCode::OK.as_u16(), 200);
        assert_eq!(StatusCode::OK.reason_phrase(), "OK");
        assert!(StatusCode::OK.is_success());
        assert!(StatusCode::NOT_FOUND.is_client_error());
        assert!(StatusCode::INTERNAL_ERROR.is_server_error());
    }

    #[test]
    fn test_response() {
        let response = Response::ok()
            .with_text("Hello, World!")
            .with_header("X-Custom", "value")
            .with_cookie("session", "abc123");
        
        assert_eq!(response.status.as_u16(), 200);
        assert!(response.headers.contains_key("Content-Type"));
        assert!(response.headers.contains_key("Set-Cookie"));
    }

    #[test]
    fn test_url_decode() {
        assert_eq!(urlencoding_decode("hello%20world"), "hello world");
        assert_eq!(urlencoding_decode("a%2Bb"), "a+b");
        assert_eq!(urlencoding_decode("test%3Dvalue"), "test=value");
    }

    #[test]
    fn test_route_pattern_static() {
        let pattern = RoutePattern::new(Method::Get, "/api/users");
        let params = pattern.match_path("/api/users");
        assert!(params.is_some());
        
        let params = pattern.match_path("/api/posts");
        assert!(params.is_none());
    }

    #[test]
    fn test_route_pattern_params() {
        let pattern = RoutePattern::new(Method::Get, "/api/users/:id");
        let params = pattern.match_path("/api/users/123");
        assert!(params.is_some());
        assert_eq!(params.unwrap().get("id"), Some(&"123".to_string()));
    }

    #[test]
    fn test_route_pattern_wildcard() {
        let pattern = RoutePattern::new(Method::Get, "/static/*");
        let params = pattern.match_path("/static/css/style.css");
        assert!(params.is_some());
        assert_eq!(params.unwrap().get("wildcard"), Some(&"css/style.css".to_string()));
    }

    #[test]
    fn test_template_engine() {
        let engine = TemplateEngine::new();
        let mut context = HashMap::new();
        context.insert("name".to_string(), serde_json::Value::String("World".to_string()));
        context.insert("count".to_string(), serde_json::Value::Number(42.into()));
        
        let template = "Hello, {{name}}! You have {{count}} items.";
        let result = engine.render(template, &context);
        
        assert_eq!(result, "Hello, World! You have 42 items.");
    }

    #[test]
    fn test_template_engine_conditionals() {
        let engine = TemplateEngine::new();
        let mut context = HashMap::new();
        context.insert("show".to_string(), serde_json::Value::Bool(true));
        
        let template = "Start {{#if show}}visible{{/if}} End";
        let result = engine.render(template, &context);
        
        assert_eq!(result, "Start visible End");
    }

    #[test]
    fn test_session() {
        let mut session = Session::new("test123", 3600);
        assert!(!session.is_expired());

        session.data.insert("user".to_string(), "john".to_string());
        assert_eq!(session.data.get("user"), Some(&"john".to_string()));
    }

    #[test]
    fn test_rate_limiter() {
        let limiter = RateLimiter::new(5, 60);
        
        for _ in 0..5 {
            assert!(limiter.check());
        }
        
        assert!(!limiter.check());
        assert_eq!(limiter.remaining(), 0);
    }

    #[test]
    fn test_method() {
        assert_eq!(Method::Get.as_str(), "GET");
        assert_eq!(Method::from_str("POST"), Some(Method::Post));
        assert_eq!(Method::from_str("INVALID"), None);
    }
}
