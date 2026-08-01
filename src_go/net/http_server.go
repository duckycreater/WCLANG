package net

import (
	"bufio"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/subtle"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"html/template"
	"io"
	"log/slog"
	"math/rand"
	"MIME"
	"mime/multipart"
	"net"
	"net/http"
	"net/http/httputil"
	"net/textproto"
	"net/url"
	"path"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/gorilla/websocket"
)

// Method represents HTTP methods
type Method string

const (
	MethodGet     Method = "GET"
	MethodPost    Method = "POST"
	MethodPut     Method = "PUT"
	MethodDelete  Method = "DELETE"
	MethodPatch   Method = "PATCH"
	MethodOptions Method = "OPTIONS"
	MethodHead    Method = "HEAD"
)

// Route represents a registered route
type Route struct {
	Method      Method
	Path        string
	Handler     http.Handler
	HandlerFunc http.HandlerFunc
	Middlewares []Middleware
	Params      []string
}

// ContextKey is a type for context keys
type ContextKey string

const (
	ContextKeyParams    ContextKey = "params"
	ContextKeySession   ContextKey = "session"
	ContextKeyUser      ContextKey = "user"
	ContextKeyStartTime ContextKey = "start_time"
	ContextKeyRequestID ContextKey = "request_id"
)

// Params holds route parameters
type Params map[string]string

// Session represents a user session
type Session struct {
	ID        string
	Values    map[string]interface{}
	CreatedAt time.Time
	ExpiresAt time.Time
}

// Cookie represents HTTP cookie options
type Cookie struct {
	Name     string
	Value    string
	Path     string
	Domain   string
	Expires  time.Time
	MaxAge   int
	Secure   bool
	HttpOnly bool
	SameSite http.SameSite
}

// TemplateData holds template rendering data
type TemplateData map[string]interface{}

// RadixNode represents a node in the radix tree
type RadixNode struct {
	Children   map[string]*RadixNode
	Handler    http.HandlerFunc
	Method     Method
	Params     []string
	IsWildcard bool
	WildcardParam string
}

// NewRadixNode creates a new radix tree node
func NewRadixNode() *RadixNode {
	return &RadixNode{
		Children: make(map[string]*RadixNode),
	}
}

// RadixRouter is a radix tree based HTTP router
type RadixRouter struct {
	root     *RadixNode
	routes   []Route
	mu       sync.RWMutex
	log      *slog.Logger
}

// NewRadixRouter creates a new radix router
func NewRadixRouter(log *slog.Logger) *RadixRouter {
	return &RadixRouter{
		root:  NewRadixNode(),
		routes: make([]Route, 0),
		log:   log,
	}
}

// registerRoute registers a route with the radix tree
func (r *RadixRouter) registerRoute(method Method, path string, handler http.HandlerFunc, middlewares []Middleware) error {
	r.mu.Lock()
	defer r.mu.Unlock()

	parts := r.parsePath(path)
	node := r.root

	for i, part := range parts {
		if part == "*" {
			// Wildcard parameter
			if node.Children["*"] == nil {
				node.Children["*"] = NewRadixNode()
				node.Children["*"].IsWildcard = true
				if i > 0 {
					node.Children["*"].WildcardParam = parts[i-1]
				}
			}
			node = node.Children["*"]
		} else if strings.HasPrefix(part, ":") {
			// Named parameter
			paramName := strings.TrimPrefix(part, ":")
			if node.Children[":"] == nil {
				node.Children[":"] = NewRadixNode()
			}
			node = node.Children["@"]
			node.Params = append(node.Params, paramName)
		} else if strings.HasPrefix(part, "{") && strings.HasSuffix(part, "}") {
			// Braced parameter {name}
			paramName := strings.Trim(part, "{}")
			if node.Children[":"] == nil {
				node.Children[":"] = NewRadixNode()
			}
			node = node.Children["@"]
			node.Params = append(node.Params, paramName)
		} else {
			// Static segment
			if node.Children[part] == nil {
				node.Children[part] = NewRadixNode()
			}
			node = node.Children[part]
		}
	}

	node.Method = method
	node.HandlerFunc = handler

	// Also register in simple map for exact path matching
	r.routes = append(r.routes, Route{
		Method:      method,
		Path:        path,
		HandlerFunc: handler,
		Middlewares: middlewares,
		Params:      node.Params,
	})

	return nil
}

// parsePath splits a path into segments
func (r *RadixRouter) parsePath(path string) []string {
	parts := strings.Split(strings.Trim(path, "/"), "/")
	result := make([]string, 0, len(parts))
	for _, part := range parts {
		if part != "" {
			result = append(result, part)
		}
	}
	return result
}

// matchRoute matches a path against registered routes
func (r *RadixRouter) matchRoute(method Method, path string) (http.HandlerFunc, Params, []Middleware) {
	r.mu.RLock()
	defer r.mu.RUnlock()

	parts := r.parsePath(path)
	node := r.root
	params := make(Params)

	for i, part := range parts {
		// Try exact match first
		if child, ok := node.Children[part]; ok {
			node = child
		} else if child, ok := node.Children[":"]; ok {
			// Named parameter
			if len(child.Params) > 0 {
				params[child.Params[0]] = part
			} else if node.Children["*"] != nil {
				params["wildcard"] = strings.Join(parts[i:], "/")
				return node.Children["*"].HandlerFunc, params, r.getMiddlewares(method, path)
			}
			node = child
		} else if child, ok := node.Children["*"]; ok {
			// Wildcard
			params["wildcard"] = strings.Join(parts[i:], "/")
			return child.HandlerFunc, params, r.getMiddlewares(method, path)
		} else {
			return nil, nil, nil
		}
	}

	if node.HandlerFunc != nil && node.Method == method {
		return node.HandlerFunc, params, r.getMiddlewares(method, path)
	}

	// Fallback to linear search for exact matches
	for _, route := range r.routes {
		if route.Method == method && route.Path == path {
			return route.HandlerFunc, params, route.Middlewares
		}
	}

	return nil, nil, nil
}

// getMiddlewares retrieves middlewares for a route
func (r *RadixRouter) getMiddlewares(method Method, path string) []Middleware {
	for _, route := range r.routes {
		if route.Method == method && route.Path == path {
			return route.Middlewares
		}
	}
	return nil
}

// Middleware is a function that wraps http.Handler
type Middleware func(http.Handler) http.Handler

// MiddlewareFunc is an adapter for http.HandlerFunc as Middleware
type MiddlewareFunc func(http.HandlerFunc) http.HandlerFunc

// ApplyMiddleware applies a MiddlewareFunc to a HandlerFunc
func (m MiddlewareFunc) ApplyMiddleware(h http.HandlerFunc) http.HandlerFunc {
	return m(h)
}

// contextMiddleware extracts request context
func ContextMiddleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ctx := context.WithValue(r.Context(), ContextKeyStartTime, time.Now())
		ctx = context.WithValue(ctx, ContextKeyRequestID, generateRequestID())
		next.ServeHTTP(w, r.WithContext(ctx))
	})
}

// LoggingMiddleware logs HTTP requests
func LoggingMiddleware(log *slog.Logger) Middleware {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			start := time.Now()
			requestID, _ := r.Context().Value(ContextKeyRequestID).(string)

			// Wrap response writer to capture status code
			wrapped := &ResponseWriter{
				ResponseWriter: w,
				StatusCode:     http.StatusOK,
			}

			log.Info("request started",
				"request_id", requestID,
				"method", r.Method,
				"path", r.URL.Path,
				"remote_addr", r.RemoteAddr,
			)

			next.ServeHTTP(wrapped, r)

			duration := time.Since(start)
			log.Info("request completed",
				"request_id", requestID,
				"method", r.Method,
				"path", r.URL.Path,
				"status", wrapped.StatusCode,
				"duration_ms", duration.Milliseconds(),
			)
		})
	}
}

// ResponseWriter wraps http.ResponseWriter to capture status code
type ResponseWriter struct {
	http.ResponseWriter
	StatusCode int
	Written    bool
}

func (rw *ResponseWriter) WriteHeader(code int) {
	rw.StatusCode = code
	rw.ResponseWriter.WriteHeader(code)
	rw.Written = true
}

func (rw *ResponseWriter) Write(b []byte) (int, error) {
	if !rw.Written {
		rw.WriteHeader(http.StatusOK)
	}
	return rw.ResponseWriter.Write(b)
}

// CORSMiddleware handles CORS headers
func CORSMiddleware(config CORSConfig) Middleware {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			if config.AllowOrigins == nil {
				next.ServeHTTP(w, r)
				return
			}

			origin := r.Header.Get("Origin")
			if origin != "" && config.isOriginAllowed(origin) {
				w.Header().Set("Access-Control-Allow-Origin", origin)
				w.Header().Set("Access-Control-Allow-Credentials", strconv.FormatBool(config.AllowCredentials))
				w.Header().Set("Access-Control-Allow-Methods", strings.Join(config.AllowMethods, ", "))
				w.Header().Set("Access-Control-Allow-Headers", strings.Join(config.AllowHeaders, ", "))
				w.Header().Set("Access-Control-Max-Age", strconv.Itoa(config.MaxAge))
			}

			if r.Method == http.MethodOptions {
				w.WriteHeader(http.StatusNoContent)
				return
			}

			next.ServeHTTP(w, r)
		})
	}
}

// CORSConfig holds CORS configuration
type CORSConfig struct {
	AllowOrigins     []string
	AllowMethods     []string
	AllowHeaders     []string
	AllowCredentials bool
	ExposeHeaders    []string
	MaxAge           int
}

// isOriginAllowed checks if an origin is allowed
func (c *CORSConfig) isOriginAllowed(origin string) bool {
	for _, allowed := range c.AllowOrigins {
		if allowed == "*" || allowed == origin {
			return true
		}
		if strings.HasSuffix(allowed, "*") {
			prefix := strings.TrimSuffix(allowed, "*")
			if strings.HasPrefix(origin, prefix) {
				return true
			}
		}
	}
	return false
}

// RateLimitMiddleware implements token bucket rate limiting
func RateLimitMiddleware(requestsPerSecond int, burst int) Middleware {
	type client struct {
		tokens     float64
		lastUpdate time.Time
		mu         sync.Mutex
	}

	clients := make(map[string]*client)
	var mu sync.Mutex

	refillRate := float64(requestsPerSecond)

	cleanup := time.NewTicker(time.Minute)
	go func() {
		for range cleanup.C {
			mu.Lock()
			for ip, c := range clients {
				c.mu.Lock()
				if time.Since(c.lastUpdate) > time.Minute*5 {
					delete(clients, ip)
				}
				c.mu.Unlock()
			}
			mu.Unlock()
		}
	}()

	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			ip := getClientIP(r)

			mu.Lock()
			c, exists := clients[ip]
			if !exists {
				c = &client{
					tokens:     float64(burst),
					lastUpdate: time.Now(),
				}
				clients[ip] = c
			}
			mu.Unlock()

			c.mu.Lock()
			defer c.mu.Unlock()

			now := time.Now()
			elapsed := now.Sub(c.lastUpdate).Seconds()
			c.tokens += elapsed * refillRate
			if c.tokens > float64(burst) {
				c.tokens = float64(burst)
			}
			c.lastUpdate = now

			if c.tokens < 1 {
				w.Header().Set("Retry-After", strconv.Itoa(int(time.Until(now.Add(time.Duration((1-c.tokens)/refillRate)*time.Second)).Seconds())))
				http.Error(w, "Rate limit exceeded", http.StatusTooManyRequests)
				return
			}

			c.tokens--

			next.ServeHTTP(w, r)
		})
	}
}

// CompressionMiddleware enables gzip compression
func CompressionMiddleware(next http.Handler) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !strings.Contains(r.Header.Get("Accept-Encoding"), "gzip") {
			next.ServeHTTP(w, r)
			return
		}

		w.Header().Set("Content-Encoding", "gzip")
		w.Header().Set("Vary", "Accept-Encoding")

		gz := gzip.NewWriter(w)
		defer gz.Close()

		next.ServeHTTP(w, r)
	})
}

// AuthMiddleware handles authentication
type AuthValidator func(r *http.Request) (interface{}, error)

func AuthMiddleware(validator AuthValidator, realm string) Middleware {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			user, err := validator(r)
			if err != nil {
				if realm != "" {
					w.Header().Set("WWW-Authenticate", fmt.Sprintf(`Basic realm="%s"`, realm))
				}
				http.Error(w, "Unauthorized", http.StatusUnauthorized)
				return
			}

			ctx := context.WithValue(r.Context(), ContextKeyUser, user)
			next.ServeHTTP(w, r.WithContext(ctx))
		})
	}
}

// BasicAuthValidator validates basic authentication
func BasicAuthValidator(username, password string) AuthValidator {
	return func(r *http.Request) (interface{}, error) {
		user, pass, ok := r.BasicAuth()
		if !ok {
			return nil, errors.New("missing credentials")
		}

		userMatch := subtle.ConstantTimeCompare([]byte(user), []byte(username)) == 1
		passMatch := subtle.ConstantTimeCompare([]byte(pass), []byte(password)) == 1

		if !userMatch || !passMatch {
			return nil, errors.New("invalid credentials")
		}

		return user, nil
	}
}

// JWTAuthValidator validates JWT tokens (placeholder)
func JWTAuthValidator(jwtSecret string) AuthValidator {
	return func(r *http.Request) (interface{}, error) {
		token := r.Header.Get("Authorization")
		if token == "" {
			return nil, errors.New("missing token")
		}

		token = strings.TrimPrefix(token, "Bearer ")

		// In production, validate JWT here
		// For now, just return the token as user
		return token, nil
	}
}

// TimeoutMiddleware adds request timeout
func TimeoutMiddleware(timeout time.Duration) Middleware {
	return func(next http.Handler) http.Handler {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			ctx, cancel := context.WithTimeout(r.Context(), timeout)
			defer cancel()

			done := make(chan struct{})

			go func() {
				next.ServeHTTP(w, r.WithContext(ctx))
				close(done)
			}()

			select {
			case <-done:
				return
			case <-ctx.Done():
				http.Error(w, "Request timeout", http.StatusGatewayTimeout)
			}
		})
	}
}

// Server is the main HTTP server with all features
type Server struct {
	http.Server
	router          *RadixRouter
	log             *slog.Logger
	middlewares     []Middleware
	staticPath      string
	staticPrefix    string
	templates        *template.Template
	sessionStore    SessionStore
	wsUpgrader       *websocket.Upgrader
	readTimeout     time.Duration
	writeTimeout    time.Duration
	idleTimeout     time.Duration
	maxHeaderBytes  int
	connPool        *ConnPool
	shutdownTimeout time.Duration
	shutdownCh      chan struct{}
	wg              sync.WaitGroup
}

// ServerConfig holds server configuration
type ServerConfig struct {
	Addr            string
	ReadTimeout     time.Duration
	WriteTimeout    time.Duration
	IdleTimeout     time.Duration
	MaxHeaderBytes int
	StaticPath     string
	StaticPrefix   string
	ShutdownTimeout time.Duration
}

// NewServer creates a new HTTP server
func NewServer(config ServerConfig, log *slog.Logger) *Server {
	if log == nil {
		log = slog.Default()
	}

	server := &Server{
		router: NewRadixRouter(log),
		log:    log,
		middlewares: []Middleware{
			ContextMiddleware,
			LoggingMiddleware(log),
		},
		staticPath:      config.StaticPath,
		staticPrefix:    config.StaticPrefix,
		shutdownTimeout: config.ShutdownTimeout,
		shutdownCh:      make(chan struct{}),
	}

	if config.ShutdownTimeout == 0 {
		server.shutdownTimeout = 30 * time.Second
	}

	server.readTimeout = config.ReadTimeout
	server.writeTimeout = config.WriteTimeout
	server.idleTimeout = config.IdleTimeout
	server.maxHeaderBytes = config.MaxHeaderBytes

	server.Handler = server
	server.Addr = config.Addr

	server.wsUpgrader = &websocket.Upgrader{
		CheckOrigin: func(r *http.Request) bool {
			return true
		},
		ReadBufferSize:  1024,
		WriteBufferSize: 1024,
	}

	return server
}

// GET registers a GET route
func (s *Server) GET(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodGet, path, handler, middlewares)
}

// POST registers a POST route
func (s *Server) POST(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodPost, path, handler, middlewares)
}

// PUT registers a PUT route
func (s *Server) PUT(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodPut, path, handler, middlewares)
}

// DELETE registers a DELETE route
func (s *Server) DELETE(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodDelete, path, handler, middlewares)
}

// PATCH registers a PATCH route
func (s *Server) PATCH(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodPatch, path, handler, middlewares)
}

// OPTIONS registers an OPTIONS route
func (s *Server) OPTIONS(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodOptions, path, handler, middlewares)
}

// HEAD registers a HEAD route
func (s *Server) HEAD(path string, handler http.HandlerFunc, middlewares ...Middleware) {
	s.registerRoute(MethodHead, path, handler, middlewares)
}

// Use adds global middleware
func (s *Server) Use(middleware Middleware) {
	s.middlewares = append(s.middlewares, middleware)
}

// UseMiddleware adds middleware with options
func (s *Server) UseMiddleware(middleware Middleware) {
	s.middlewares = append(s.middlewares, middleware)
}

// registerRoute registers a route
func (s *Server) registerRoute(method Method, path string, handler http.HandlerFunc, middlewares []Middleware) {
	if err := s.router.registerRoute(method, path, handler, middlewares); err != nil {
		s.log.Error("failed to register route", "error", err, "method", method, "path", path)
	}
}

// ServeHTTP handles HTTP requests
func (s *Server) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	// Build handler chain
	handler := http.HandlerFunc(s.handleRequest)

	// Apply global middlewares
	for i := len(s.middlewares) - 1; i >= 0; i-- {
		handler = s.middlewares[i](handler).(http.HandlerFunc)
	}

	handler.ServeHTTP(w, r)
}

// handleRequest processes incoming requests
func (s *Server) handleRequest(w http.ResponseWriter, r *http.Request) {
	path := r.URL.Path

	// Check for static file serving
	if s.staticPath != "" && s.staticPrefix != "" {
		if strings.HasPrefix(path, s.staticPrefix) {
			s.serveStatic(w, r)
			return
		}
	}

	// Try WebSocket upgrade first
	if r.Header.Get("Upgrade") == "websocket" {
		s.handleWebSocket(w, r)
		return
	}

	// Match route
	handler, params, middlewares := s.router.matchRoute(Method(r.Method), path)

	if handler == nil {
		http.NotFound(w, r)
		return
	}

	// Store params in context
	ctx := context.WithValue(r.Context(), ContextKeyParams, params)
	r = r.WithContext(ctx)

	// Apply route-specific middlewares
	for i := len(middlewares) - 1; i >= 0; i-- {
		handler = middlewares[i](handler).(http.HandlerFunc)
	}

	handler(w, r)
}

// serveStatic serves static files
func (s *Server) serveStatic(w http.ResponseWriter, r *http.Request) {
	filePath := r.URL.Path
	if s.staticPrefix != "" {
		filePath = strings.TrimPrefix(filePath, s.staticPrefix)
	}

	fullPath := filepath.Join(s.staticPath, filePath)

	// Security: prevent path traversal
	if !strings.HasPrefix(fullPath, filepath.Clean(s.staticPath)+string(filepath.Separator)) {
		http.Error(w, "Forbidden", http.StatusForbidden)
		return
	}

	http.ServeFile(w, r, fullPath)
}

// handleWebSocket upgrades HTTP to WebSocket
func (s *Server) handleWebSocket(w http.ResponseWriter, r *http.Request) {
	conn, err := s.wsUpgrader.Upgrade(w, r, nil)
	if err != nil {
		s.log.Error("WebSocket upgrade failed", "error", err)
		return
	}

	// Call registered WebSocket handler if available
	// This would be implemented as a specific handler registration
	s.log.Info("WebSocket connection established", "remote_addr", r.RemoteAddr)
}

// HandleWebSocket registers a WebSocket handler
func (s *Server) HandleWebSocket(path string, handler func(*websocket.Conn)) {
	s.GET(path, func(w http.ResponseWriter, r *http.Request) {
		conn, err := s.wsUpgrader.Upgrade(w, r, nil)
		if err != nil {
			s.log.Error("WebSocket upgrade failed", "error", err)
			return
		}
		handler(conn)
	})
}

// HandleSSE registers a Server-Sent Events handler
func (s *Server) HandleSSE(path string, handler func(http.ResponseWriter, *http.Request)) {
	s.GET(path, func(w http.ResponseWriter, r *http.Request) {
		// Set SSE headers
		w.Header().Set("Content-Type", "text/event-stream")
		w.Header().Set("Cache-Control", "no-cache")
		w.Header().Set("Connection", "keep-alive")
		w.Header().Set("Access-Control-Allow-Origin", "*")

		handler(w, r)
	})
}

// SSEClient represents an SSE client connection
type SSEClient struct {
	ID       string
	Channel  chan []byte
	CloseCh  chan struct{}
	mu       sync.RWMutex
	closed   bool
}

// SSEHub manages SSE clients
type SSEHub struct {
	clients    map[string]*SSEClient
	register   chan *SSEClient
	unregister chan *SSEClient
	broadcast  chan []byte
	mu         sync.RWMutex
}

// NewSSEHub creates a new SSE hub
func NewSSEHub() *SSEHub {
	hub := &SSEHub{
		clients:    make(map[string]*SSEClient),
		register:   make(chan *SSEClient),
		unregister: make(chan *SSEClient),
		broadcast:  make(chan []byte, 256),
	}

	go hub.run()
	return hub
}

func (h *SSEHub) run() {
	for {
		select {
		case client := <-h.register:
			h.mu.Lock()
			h.clients[client.ID] = client
			h.mu.Unlock()

		case client := <-h.unregister:
			h.mu.Lock()
			if _, ok := h.clients[client.ID]; ok {
				delete(h.clients, client.ID)
				close(client.Channel)
			}
			h.mu.Unlock()

		case message := <-h.broadcast:
			h.mu.RLock()
			for _, client := range h.clients {
				select {
				case client.Channel <- message:
				default:
					close(client.Channel)
					delete(h.clients, client.ID)
				}
			}
			h.mu.RUnlock()
		}
	}
}

// Broadcast sends a message to all clients
func (h *SSEHub) Broadcast(event string, data interface{}) error {
	jsonData, err := json.Marshal(data)
	if err != nil {
		return fmt.Errorf("failed to marshal broadcast data: %w", err)
	}

	message := fmt.Sprintf("event: %s\ndata: %s\n\n", event, string(jsonData))
	h.broadcast <- []byte(message)
	return nil
}

// SessionStore manages sessions
type SessionStore interface {
	Get(ctx context.Context, id string) (*Session, error)
	Set(ctx context.Context, session *Session) error
	Delete(ctx context.Context, id string) error
}

// InMemorySessionStore is a session store implementation
type InMemorySessionStore struct {
	sessions map[string]*Session
	mu       sync.RWMutex
}

// NewInMemorySessionStore creates a new in-memory session store
func NewInMemorySessionStore() *InMemorySessionStore {
	return &InMemorySessionStore{
		sessions: make(map[string]*Session),
	}
}

func (s *InMemorySessionStore) Get(ctx context.Context, id string) (*Session, error) {
	s.mu.RLock()
	defer s.mu.RUnlock()

	session, ok := s.sessions[id]
	if !ok {
		return nil, fmt.Errorf("session not found: %s", id)
	}

	if time.Now().After(session.ExpiresAt) {
		delete(s.sessions, id)
		return nil, fmt.Errorf("session expired: %s", id)
	}

	return session, nil
}

func (s *InMemorySessionStore) Set(ctx context.Context, session *Session) error {
	s.mu.Lock()
	defer s.mu.Unlock()

	s.sessions[session.ID] = session
	return nil
}

func (s *InMemorySessionStore) Delete(ctx context.Context, id string) error {
	s.mu.Lock()
	defer s.mu.Unlock()

	delete(s.sessions, id)
	return nil
}

// GetSession retrieves session from context
func GetSession(r *http.Request) (*Session, error) {
	sessionID := r.Header.Get("X-Session-ID")
	if sessionID == "" {
		cookie, err := r.Cookie("session_id")
		if err != nil {
			return nil, fmt.Errorf("no session: %w", err)
		}
		sessionID = cookie.Value
	}

	// In production, retrieve from session store
	return &Session{ID: sessionID}, nil
}

// SetCookie sets a cookie on the response
func SetCookie(w http.ResponseWriter, cookie Cookie) {
	http.SetCookie(w, &http.Cookie{
		Name:     cookie.Name,
		Value:    cookie.Value,
		Path:     cookie.Path,
		Domain:   cookie.Domain,
		Expires:  cookie.Expires,
		MaxAge:   cookie.MaxAge,
		Secure:   cookie.Secure,
		HttpOnly: cookie.HttpOnly,
		SameSite: cookie.SameSite,
	})
}

// ParseJSON parses JSON request body
func ParseJSON(w http.ResponseWriter, r *http.Request, v interface{}) error {
	if r.Body == nil {
		return fmt.Errorf("request body is empty")
	}

	contentType := r.Header.Get("Content-Type")
	if !strings.Contains(contentType, "application/json") {
		return fmt.Errorf("content-type must be application/json, got: %s", contentType)
	}

	decoder := json.NewDecoder(r.Body)
	decoder.DisallowUnknownFields()

	if err := decoder.Decode(v); err != nil {
		return fmt.Errorf("failed to parse JSON: %w", err)
	}

	return nil
}

// ParseForm parses form data
func ParseForm(r *http.Request, v interface{}) error {
	if err := r.ParseForm(); err != nil {
		return fmt.Errorf("failed to parse form: %w", err)
	}

	// In production, use reflection to populate struct
	_ = v
	return nil
}

// ParseMultipart parses multipart form data
func ParseMultipart(r *http.Request) (*multipart.Form, error) {
	if err := r.ParseMultipartForm(32 << 20); err != nil { // 32 MB
		return nil, fmt.Errorf("failed to parse multipart form: %w", err)
	}
	return r.MultipartForm, nil
}

// RenderTemplate renders an HTML template
func RenderTemplate(w http.ResponseWriter, name string, data TemplateData) error {
	if strings.Contains(name, "..") {
		return fmt.Errorf("invalid template name")
	}

	// In production, use pre-compiled templates
	tmpl := template.New(name)
	tmpl.Funcs(template.FuncMap{
		"json": func(v interface{}) (string, error) {
			b, err := json.Marshal(v)
			if err != nil {
				return "", err
			}
			return string(b), nil
		},
	})

	// Parse templates from filesystem or string
	_, err := tmpl.Parse(`{{template "content" .}}`)
	if err != nil {
		return fmt.Errorf("failed to render template: %w", err)
	}

	return tmpl.Execute(w, data)
}

// ParseJSONBody is a helper to parse JSON body into a struct
func ParseJSONBody(r *http.Request, v interface{}) error {
	body, err := io.ReadAll(r.Body)
	if err != nil {
		return fmt.Errorf("failed to read body: %w", err)
	}
	return json.Unmarshal(body, v)
}

// ResponseJSON sends a JSON response
func ResponseJSON(w http.ResponseWriter, statusCode int, v interface{}) error {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(statusCode)
	return json.NewEncoder(w).Encode(v)
}

// ResponseError sends an error response
func ResponseError(w http.ResponseWriter, statusCode int, message string) error {
	return ResponseJSON(w, statusCode, map[string]string{"error": message})
}

// GetParams retrieves route parameters from context
func GetParams(ctx context.Context) Params {
	params, _ := ctx.Value(ContextKeyParams).(Params)
	if params == nil {
		return make(Params)
	}
	return params
}

// GetParam retrieves a single parameter
func GetParam(ctx context.Context, name string) string {
	params := GetParams(ctx)
	return params[name]
}

// GetUser retrieves the authenticated user from context
func GetUser(ctx context.Context) interface{} {
	return ctx.Value(ContextKeyUser)
}

// ConnPool manages connection pooling
type ConnPool struct {
	conns    chan net.Conn
	mu       sync.Mutex
	active   int
	maxConns int
	Factory  func() (net.Conn, error)
}

// NewConnPool creates a new connection pool
func NewConnPool(maxConns int, factory func() (net.Conn, error)) *ConnPool {
	return &ConnPool{
		conns:    make(chan net.Conn, maxConns),
		maxConns: maxConns,
		Factory:  factory,
	}
}

// Get retrieves a connection from the pool
func (p *ConnPool) Get(ctx context.Context) (net.Conn, error) {
	select {
	case conn := <-p.conns:
		return conn, nil
	default:
	}

	p.mu.Lock()
	if p.active >= p.maxConns {
		p.mu.Unlock()
		select {
		case conn := <-p.conns:
			return conn, nil
		case <-ctx.Done():
			return nil, ctx.Err()
		}
	}
	p.active++
	p.mu.Unlock()

	return p.Factory()
}

// Put returns a connection to the pool
func (p *ConnPool) Put(conn net.Conn) {
	if conn == nil {
		p.mu.Lock()
		p.active--
		p.mu.Unlock()
		return
	}

	select {
	case p.conns <- conn:
	default:
		p.mu.Lock()
		p.active--
		p.mu.Unlock()
		conn.Close()
	}
}

// Close closes all connections in the pool
func (p *ConnPool) Close() {
	p.mu.Lock()
	defer p.mu.Unlock()

	close(p.conns)
	for conn := range p.conns {
		conn.Close()
	}
	p.active = 0
}

// Start starts the server
func (s *Server) Start() error {
	s.log.Info("starting HTTP server", "addr", s.Addr)

	if s.readTimeout == 0 {
		s.readTimeout = 30 * time.Second
	}
	if s.writeTimeout == 0 {
		s.writeTimeout = 30 * time.Second
	}
	if s.idleTimeout == 0 {
		s.idleTimeout = 120 * time.Second
	}
	if s.maxHeaderBytes == 0 {
		s.maxHeaderBytes = 1 << 20 // 1 MB
	}

	s.ReadTimeout = s.readTimeout
	s.WriteTimeout = s.writeTimeout
	s.IdleTimeout = s.idleTimeout
	s.MaxHeaderBytes = s.maxHeaderBytes

	if s.ConnContext != nil {
		s.ConnContext = func(ctx context.Context, c net.Conn) context.Context {
			return ctx
		}
	}

	err := s.ListenAndServe()
	if err == http.ErrServerClosed {
		return nil
	}
	return err
}

// Shutdown gracefully shuts down the server
func (s *Server) Shutdown() error {
	s.log.Info("shutting down HTTP server")

	close(s.shutdownCh)

	ctx, cancel := context.WithTimeout(context.Background(), s.shutdownTimeout)
	defer cancel()

	return s.Server.Shutdown(ctx)
}

// SetSessionStore sets the session store
func (s *Server) SetSessionStore(store SessionStore) {
	s.sessionStore = store
}

// SetTemplates sets the template engine
func (s *Server) SetTemplates(templates *template.Template) {
	s.templates = templates
}

// Helper functions

func generateRequestID() string {
	b := make([]byte, 16)
	rand.Read(b)
	return base64.URLEncoding.EncodeToString(b)
}

func getClientIP(r *http.Request) string {
	xff := r.Header.Get("X-Forwarded-For")
	if xff != "" {
		ips := strings.Split(xff, ",")
		return strings.TrimSpace(ips[0])
	}

	xri := r.Header.Get("X-Real-IP")
	if xri != "" {
		return xri
	}

	host, _, err := net.SplitHostPort(r.RemoteAddr)
	if err != nil {
		return r.RemoteAddr
	}
	return host
}

// HTTPClient provides a configured HTTP client
type HTTPClient struct {
	Client       *http.Client
	BaseURL      string
	timeout      time.Duration
	maxRetries   int
	headers      map[string]string
	mu           sync.RWMutex
}

// NewHTTPClient creates a new HTTP client
func NewHTTPClient(baseURL string, timeout time.Duration) *HTTPClient {
	return &HTTPClient{
		Client: &http.Client{
			Timeout: timeout,
			Transport: &http.Transport{
				MaxIdleConns:        100,
				MaxIdleConnsPerHost: 10,
				IdleConnTimeout:     90 * time.Second,
				DialContext: (&net.Dialer{
					Timeout:   30 * time.Second,
					KeepAlive: 30 * time.Second,
				}).DialContext,
			},
		},
		BaseURL:    baseURL,
		timeout:    timeout,
		maxRetries: 3,
		headers:    make(map[string]string),
	}
}

// SetHeader sets a default header
func (c *HTTPClient) SetHeader(key, value string) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.headers[key] = value
}

// Request makes an HTTP request
func (c *HTTPClient) Request(ctx context.Context, method, path string, body interface{}, result interface{}) error {
	var bodyReader io.Reader
	if body != nil {
		data, err := json.Marshal(body)
		if err != nil {
			return fmt.Errorf("failed to marshal request body: %w", err)
		}
		bodyReader = bytes.NewReader(data)
	}

	url := c.BaseURL + path
	if !strings.HasPrefix(path, "http") {
		url = c.BaseURL + path
	}

	req, err := http.NewRequestWithContext(ctx, method, url, bodyReader)
	if err != nil {
		return fmt.Errorf("failed to create request: %w", err)
	}

	c.mu.RLock()
	for key, value := range c.headers {
		req.Header.Set(key, value)
	}
	c.mu.RUnlock()

	req.Header.Set("Content-Type", "application/json")

	var lastErr error
	for i := 0; i < c.maxRetries; i++ {
		resp, err := c.Client.Do(req)
		if err != nil {
			lastErr = err
			continue
		}
		defer resp.Body.Close()

		if resp.StatusCode >= 200 && resp.StatusCode < 300 {
			if result != nil {
				if err := json.NewDecoder(resp.Body).Decode(result); err != nil {
					return fmt.Errorf("failed to decode response: %w", err)
				}
			}
			return nil
		}

		if resp.StatusCode >= 500 && i < c.maxRetries-1 {
			lastErr = fmt.Errorf("server error: %s", resp.Status)
			time.Sleep(time.Duration(i+1) * 100 * time.Millisecond)
			continue
		}

		return fmt.Errorf("request failed: %s", resp.Status)
	}

	return fmt.Errorf("request failed after %d retries: %w", c.maxRetries, lastErr)
}

// Get performs a GET request
func (c *HTTPClient) Get(ctx context.Context, path string, result interface{}) error {
	return c.Request(ctx, http.MethodGet, path, nil, result)
}

// Post performs a POST request
func (c *HTTPClient) Post(ctx context.Context, path string, body, result interface{}) error {
	return c.Request(ctx, http.MethodPost, path, body, result)
}

// Put performs a PUT request
func (c *HTTPClient) Put(ctx context.Context, path string, body, result interface{}) error {
	return c.Request(ctx, http.MethodPut, path, body, result)
}

// Delete performs a DELETE request
func (c *HTTPClient) Delete(ctx context.Context, path string, result interface{}) error {
	return c.Request(ctx, http.MethodDelete, path, nil, result)
}

// HealthHandler returns a health check handler
func HealthHandler() http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		ResponseJSON(w, http.StatusOK, map[string]string{
			"status": "healthy",
			"time":   time.Now().Format(time.RFC3339),
		})
	}
}

// MetricsHandler returns basic metrics
type Metrics struct {
	RequestsTotal   int64
	RequestsSuccess int64
	RequestsError   int64
	mu              sync.RWMutex
}

var globalMetrics = &Metrics{}

func (m *Metrics) IncrementRequests() {
	m.mu.Lock()
	m.RequestsTotal++
	m.mu.Unlock()
}

func (m *Metrics) IncrementSuccess() {
	m.mu.Lock()
	m.RequestsSuccess++
	m.mu.Unlock()
}

func (m *Metrics) IncrementError() {
	m.mu.Lock()
	m.RequestsError++
	m.mu.Unlock()
}

// MetricsHandler returns metrics as JSON
func MetricsHandler() http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		globalMetrics.mu.RLock()
		defer globalMetrics.mu.RUnlock()

		ResponseJSON(w, http.StatusOK, map[string]interface{}{
			"requests_total":   globalMetrics.RequestsTotal,
			"requests_success": globalMetrics.RequestsSuccess,
			"requests_error":   globalMetrics.RequestsError,
		})
	}
}
