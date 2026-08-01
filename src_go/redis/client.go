package redis

import (
	"bufio"
	"bytes"
	"compress/gzip"
	"context"
	"crypto/tls"
	"encoding/json"
	"errors"
	"fmt"
	"hash/fnv"
	"io"
	"log/slog"
	"net"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
	"unsafe"
)

// ErrNil is returned when a key doesn't exist
var ErrNil = errors.New("redis: nil")

// ErrTxFailed is returned when a transaction fails
var ErrTxFailed = errors.New("redis: transaction failed")

// Client represents a Redis client
type Client struct {
	addr         string
	pool         *Pool
	logger       *slog.Logger
	dialOpts     []DialOption
	readTimeout  time.Duration
	writeTimeout time.Duration
	clusterMode  bool
	clusterNodes []string
	mu           sync.RWMutex
}

// Pool represents a connection pool
type Pool struct {
	conns    chan *Conn
	mu       sync.Mutex
	active   int
	idle     int
	maxConns int
	minConns int
	maxIdle  int
	maxAge   time.Duration
	idleTimeout time.Duration
	dialer   *net.Dialer
	dialOpts []DialOption
	onClose  func(*Conn)
}

// Conn represents a Redis connection
type Conn struct {
	netConn net.Conn
	br      *bufio.Reader
	bw      *bufio.Writer
	rd      *redisReader
	mu      sync.Mutex
	usedAt  time.Time
	createdAt time.Time
	pool    *Pool
}

// PoolConfig holds pool configuration
type PoolConfig struct {
	MaxConns    int
	MinConns    int
	MaxIdle     int
	MaxAge      time.Duration
	IdleTimeout time.Duration
	DialTimeout time.Duration
	ReadTimeout time.Duration
}

// DefaultPoolConfig returns default pool configuration
func DefaultPoolConfig() PoolConfig {
	return PoolConfig{
		MaxConns:    100,
		MinConns:    10,
		MaxIdle:     20,
		MaxAge:      time.Hour,
		IdleTimeout: 5 * time.Minute,
		DialTimeout: 5 * time.Second,
		ReadTimeout: 3 * time.Second,
	}
}

// DialOption holds options for dialing
type DialOption func(*dialOptions)

type dialOptions struct {
	password   string
	db         int
	tlsConfig  *tls.Config
	initCmd    []string
	useFloat64 bool
}

// WithPassword sets the password
func WithPassword(password string) DialOption {
	return func(o *dialOptions) {
		o.password = password
	}
}

// WithDB sets the database number
func WithDB(db int) DialOption {
	return func(o *dialOptions) {
		o.db = db
	}
}

// WithTLS sets the TLS config
func WithTLS(cfg *tls.Config) DialOption {
	return func(o *dialOptions) {
		o.tlsConfig = cfg
	}
}

// WithInitCmd sets initial commands
func WithInitCmd(cmd ...string) DialOption {
	return func(o *dialOptions) {
		o.initCmd = cmd
	}
}

// NewClient creates a new Redis client
func NewClient(addr string, opts ...DialOption) *Client {
	c := &Client{
		addr:    addr,
		pool:    nil,
		logger:  slog.Default(),
		dialOpts: opts,
	}
	return c
}

// NewPool creates a new connection pool
func NewPool(addr string, config PoolConfig, dialOpts ...DialOption) *Pool {
	return &Pool{
		conns:       make(chan *Conn, config.MaxConns),
		maxConns:    config.MaxConns,
		minConns:    config.MinConns,
		maxIdle:     config.MaxIdle,
		maxAge:      config.MaxAge,
		idleTimeout: config.IdleTimeout,
		dialer: &net.Dialer{
			Timeout: config.DialTimeout,
		},
		dialOpts: dialOpts,
	}
}

// SetPool sets the connection pool
func (c *Client) SetPool(pool *Pool) {
	c.pool = pool
}

// Connect establishes connections
func (c *Client) Connect(ctx context.Context) error {
	if c.pool != nil {
		return nil
	}

	cfg := DefaultPoolConfig()
	cfg.MaxConns = 10
	pool := NewPool(c.addr, cfg, c.dialOpts...)

	if err := pool.init(ctx); err != nil {
		return fmt.Errorf("failed to initialize pool: %w", err)
	}

	c.pool = pool
	return nil
}

func (p *Pool) init(ctx context.Context) error {
	for i := 0; i < p.minConns; i++ {
		conn, err := p.dial(ctx)
		if err != nil {
			return err
		}
		p.conns <- conn
		atomic.AddInt64((*int64)(&p.active), 1)
		atomic.AddInt64((*int64)(&p.idle), 1)
	}
	return nil
}

func (p *Pool) dial(ctx context.Context) (*Conn, error) {
	netConn, err := p.dialer.DialContext(ctx, "tcp", p.dialOpts[0].(string))
	if err != nil {
		return nil, fmt.Errorf("failed to dial: %w", err)
	}

	conn := &Conn{
		netConn:   netConn,
		br:        bufio.NewReader(netConn),
		bw:        bufio.NewWriter(netConn),
		createdAt: time.Now(),
		usedAt:    time.Now(),
		pool:      p,
	}

	return conn, nil
}

// Get gets a connection from the pool
func (p *Pool) Get(ctx context.Context) (*Conn, error) {
	// Try to get from idle pool
	select {
	case conn := <-p.conns:
		atomic.AddInt64((*int64)(&p.idle), -1)
		conn.usedAt = time.Now()

		// Check if connection is still alive
		if err := conn.ping(); err != nil {
			conn.Close()
			atomic.AddInt64((*int64)(&p.active), -1)
			return p.Get(ctx) // Recursive call to get another
		}

		atomic.AddInt64((*int64)(&p.active), 1)
		return conn, nil
	default:
	}

	// Check if we can create new connection
	p.mu.Lock()
	if p.active >= p.maxConns {
		p.mu.Unlock()
		// Wait for a connection to be available
		select {
		case conn := <-p.conns:
			atomic.AddInt64((*int64)(&p.idle), -1)
			conn.usedAt = time.Now()
			atomic.AddInt64((*int64)(&p.active), 1)
			return conn, nil
		case <-ctx.Done():
			return nil, ctx.Err()
		}
	}
	atomic.AddInt64((*int64)(&p.active), 1)
	p.mu.Unlock()

	// Create new connection
	conn, err := p.dial(ctx)
	if err != nil {
		atomic.AddInt64((*int64)(&p.active), -1)
		return nil, err
	}

	return conn, nil
}

// Put returns a connection to the pool
func (p *Pool) Put(conn *Conn) {
	if conn == nil {
		atomic.AddInt64((*int64)(&p.active), -1)
		return
	}

	atomic.AddInt64((*int64)(&p.idle), 1)
	conn.usedAt = time.Now()

	select {
	case p.conns <- conn:
	default:
		// Pool full, close the connection
		conn.Close()
		atomic.AddInt64((*int64)(&p.active), -1)
		atomic.AddInt64((*int64)(&p.idle), -1)
	}
}

// Close closes the pool
func (p *Pool) Close() error {
	close(p.conns)
	for conn := range p.conns {
		conn.Close()
	}
	return nil
}

// Stats returns pool statistics
type PoolStats struct {
	Active   int
	Idle     int
	Requests int64
	Hits     int64
	Timeouts int64
}

func (p *Pool) Stats() PoolStats {
	return PoolStats{
		Active:   int(atomic.LoadInt32((*int32)(unsafe.Pointer(&p.active)))),
		Idle:     int(atomic.LoadInt32((*int32)(unsafe.Pointer(&p.idle)))),
		Requests: atomic.LoadInt64((*int64)(unsafe.Pointer(&p.active))),
	}
}

// redisReader reads Redis responses
type redisReader struct {
	br *bufio.Reader
}

func (r *redisReader) ReadLine() ([]byte, error) {
	return r.br.ReadBytes('\n')
}

func (r *redisReader) ReadResponse() (interface{}, error) {
	line, err := r.br.ReadBytes('\n')
	if err != nil {
		return nil, err
	}

	if len(line) == 0 {
		return nil, errors.New("empty response")
	}

	switch line[0] {
	case '+': // Simple string
		return strings.TrimSuffix(string(line[1:]), "\r\n"), nil
	case '-': // Error
		return nil, errors.New(strings.TrimSuffix(string(line[1:]), "\r\n"))
	case ':': // Integer
		return strconv.ParseInt(strings.TrimSuffix(string(line[1:]), "\r\n"), 10, 64)
	case '$': // Bulk string
		length, err := strconv.Atoi(strings.TrimSuffix(string(line[1:]), "\r\n"))
		if err != nil {
			return nil, err
		}
		if length == -1 {
			return nil, ErrNil
		}
		data := make([]byte, length+2)
		r.br.Read(data)
		return string(data[:length]), nil
	case '*': // Array
		count, err := strconv.Atoi(strings.TrimSuffix(string(line[1:]), "\r\n"))
		if err != nil {
			return nil, err
		}
		if count == -1 {
			return nil, ErrNil
		}
		result := make([]interface{}, count)
		for i := 0; i < count; i++ {
			result[i], err = r.ReadResponse()
			if err != nil {
				return nil, err
			}
		}
		return result, nil
	}

	return nil, errors.New("unknown response type")
}

// Close closes the connection
func (c *Conn) Close() error {
	return c.netConn.Close()
}

// ping checks if connection is alive
func (c *Conn) ping() error {
	_, err := c.Do("PING")
	return err
}

// Do executes a command
func (c *Client) Do(ctx context.Context, cmd string, args ...interface{}) (interface{}, error) {
	conn, err := c.pool.Get(ctx)
	if err != nil {
		return nil, fmt.Errorf("failed to get connection: %w", err)
	}
	defer c.pool.Put(conn)

	return conn.Do(cmd, args...)
}

// Do executes a command on a connection
func (c *Conn) Do(cmd string, args ...interface{}) (interface{}, error) {
	c.mu.Lock()
	defer c.mu.Unlock()

	if err := c.bw.Flush(); err != nil {
		return nil, err
	}

	// Write command
	if err := c.writeCommand(cmd, args...); err != nil {
		return nil, fmt.Errorf("failed to write command: %w", err)
	}

	if err := c.bw.Flush(); err != nil {
		return nil, fmt.Errorf("failed to flush: %w", err)
	}

	// Read response
	return c.readResponse()
}

func (c *Conn) writeCommand(cmd string, args ...interface{}) error {
	// Write command header
	if err := c.bw.WriteByte('*'); err != nil {
		return err
	}
	if _, err := c.bw.WriteString(strconv.Itoa(len(args) + 1)); err != nil {
		return err
	}
	if err := c.bw.WriteByte('\r'); err != nil {
		return err
	}
	if err := c.bw.WriteByte('\n'); err != nil {
		return err
	}

	// Write command
	if err := c.bw.WriteByte('$'); err != nil {
		return err
	}
	if _, err := c.bw.WriteString(strconv.Itoa(len(cmd))); err != nil {
		return err
	}
	if err := c.bw.WriteByte('\r'); err != nil {
		return err
	}
	if err := c.bw.WriteByte('\n'); err != nil {
		return err
	}
	if _, err := c.bw.WriteString(cmd); err != nil {
		return err
	}
	if err := c.bw.WriteByte('\r'); err != nil {
		return err
	}
	if err := c.bw.WriteByte('\n'); err != nil {
		return err
	}

	// Write arguments
	for _, arg := range args {
		var argStr string
		switch v := arg.(type) {
		case string:
			argStr = v
		case []byte:
			argStr = string(v)
		case int:
			argStr = strconv.Itoa(v)
		case int64:
			argStr = strconv.FormatInt(v, 10)
		case float64:
			argStr = strconv.FormatFloat(v, 'f', -1, 64)
		default:
			argStr = fmt.Sprintf("%v", v)
		}

		if err := c.bw.WriteByte('$'); err != nil {
			return err
		}
		if _, err := c.bw.WriteString(strconv.Itoa(len(argStr))); err != nil {
			return err
		}
		if err := c.bw.WriteByte('\r'); err != nil {
			return err
		}
		if err := c.bw.WriteByte('\n'); err != nil {
			return err
		}
		if _, err := c.bw.WriteString(argStr); err != nil {
			return err
		}
		if err := c.bw.WriteByte('\r'); err != nil {
			return err
		}
		if err := c.bw.WriteByte('\n'); err != nil {
			return err
		}
	}

	return nil
}

func (c *Conn) readResponse() (interface{}, error) {
	line, err := c.br.ReadBytes('\n')
	if err != nil {
		return nil, err
	}

	if len(line) < 2 {
		return nil, errors.New("invalid response")
	}

	switch line[0] {
	case '+':
		return strings.TrimSuffix(string(line[1:len(line)-2]), "\n"), nil
	case '-':
		return nil, errors.New(strings.TrimSuffix(string(line[1:len(line)-2]), "\n"))
	case ':':
		return strconv.ParseInt(strings.TrimSuffix(string(line[1:len(line)-2]), "\n"), 10, 64)
	case '$':
		length, err := strconv.Atoi(strings.TrimSuffix(string(line[1:len(line)-2]), "\n"))
		if err != nil {
			return nil, err
		}
		if length == -1 {
			return nil, ErrNil
		}
		data := make([]byte, length+2)
		if _, err := io.ReadFull(c.br, data); err != nil {
			return nil, err
		}
		return string(data[:length]), nil
	case '*':
		count, err := strconv.Atoi(strings.TrimSuffix(string(line[1:len(line)-2]), "\n"))
		if err != nil {
			return nil, err
		}
		if count == -1 {
			return nil, ErrNil
		}
		result := make([]interface{}, count)
		for i := 0; i < count; i++ {
			result[i], err = c.readResponse()
			if err != nil {
				return nil, err
			}
		}
		return result, nil
	}

	return nil, errors.New("unknown response type")
}

// String operations

// Set sets a string value
func (c *Client) Set(ctx context.Context, key string, value interface{}) error {
	_, err := c.Do(ctx, "SET", key, value)
	return err
}

// SetEX sets a string value with expiration
func (c *Client) SetEX(ctx context.Context, key string, value interface{}, expiration time.Duration) error {
	_, err := c.Do(ctx, "SETEX", key, int64(expiration.Seconds()), value)
	return err
}

// SetNX sets a string value if it doesn't exist
func (c *Client) SetNX(ctx context.Context, key string, value interface{}) (bool, error) {
	result, err := c.Do(ctx, "SETNX", key, value)
	if err != nil {
		return false, err
	}
	return result.(int64) == 1, nil
}

// Get gets a string value
func (c *Client) Get(ctx context.Context, key string) (string, error) {
	result, err := c.Do(ctx, "GET", key)
	if err == ErrNil {
		return "", ErrNil
	}
	if err != nil {
		return "", err
	}
	return result.(string), nil
}

// MGet gets multiple string values
func (c *Client) MGet(ctx context.Context, keys ...string) ([]interface{}, error) {
	args := make([]interface{}, len(keys))
	for i, k := range keys {
		args[i] = k
	}
	return c.Do(ctx, "MGET", args...).([]interface{}), nil
}

// MSet sets multiple string values
func (c *Client) MSet(ctx context.Context, pairs ...interface{}) error {
	_, err := c.Do(ctx, "MSET", pairs...)
	return err
}

// Del deletes keys
func (c *Client) Del(ctx context.Context, keys ...string) (int64, error) {
	args := make([]interface{}, len(keys))
	for i, k := range keys {
		args[i] = k
	}
	result, err := c.Do(ctx, "DEL", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Incr increments a value
func (c *Client) Incr(ctx context.Context, key string) (int64, error) {
	result, err := c.Do(ctx, "INCR", key)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// IncrBy increments by a value
func (c *Client) IncrBy(ctx context.Context, key string, delta int64) (int64, error) {
	result, err := c.Do(ctx, "INCRBY", key, delta)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Decr decrements a value
func (c *Client) Decr(ctx context.Context, key string) (int64, error) {
	result, err := c.Do(ctx, "DECR", key)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Expire sets expiration on a key
func (c *Client) Expire(ctx context.Context, key string, expiration time.Duration) (bool, error) {
	result, err := c.Do(ctx, "EXPIRE", key, int64(expiration.Seconds()))
	if err != nil {
		return false, err
	}
	return result.(int64) == 1, nil
}

// TTL gets time to live for a key
func (c *Client) TTL(ctx context.Context, key string) (time.Duration, error) {
	result, err := c.Do(ctx, "TTL", key)
	if err != nil {
		return 0, err
	}
	return time.Duration(result.(int64)) * time.Second, nil
}

// Exists checks if keys exist
func (c *Client) Exists(ctx context.Context, keys ...string) (int64, error) {
	args := make([]interface{}, len(keys))
	for i, k := range keys {
		args[i] = k
	}
	result, err := c.Do(ctx, "EXISTS", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Hash operations

// HSet sets a hash field
func (c *Client) HSet(ctx context.Context, key, field string, value interface{}) error {
	_, err := c.Do(ctx, "HSET", key, field, value)
	return err
}

// HGet gets a hash field
func (c *Client) HGet(ctx context.Context, key, field string) (string, error) {
	result, err := c.Do(ctx, "HGET", key, field)
	if err == ErrNil {
		return "", ErrNil
	}
	if err != nil {
		return "", err
	}
	return result.(string), nil
}

// HGetAll gets all hash fields
func (c *Client) HGetAll(ctx context.Context, key string) (map[string]string, error) {
	result, err := c.Do(ctx, "HGETALL", key)
	if err != nil {
		return nil, err
	}

	items := result.([]interface{})
	resultMap := make(map[string]string)
	for i := 0; i < len(items); i += 2 {
		resultMap[items[i].(string)] = items[i+1].(string)
	}
	return resultMap, nil
}

// HMSet sets multiple hash fields
func (c *Client) HMSet(ctx context.Context, key string, fields map[string]interface{}) error {
	args := make([]interface{}, 0, len(fields)*2+1)
	args = append(args, key)
	for k, v := range fields {
		args = append(args, k, v)
	}
	_, err := c.Do(ctx, "HMSET", args...)
	return err
}

// HIncrBy increments a hash field
func (c *Client) HIncrBy(ctx context.Context, key, field string, delta int64) (int64, error) {
	result, err := c.Do(ctx, "HINCRBY", key, field, delta)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// HDel deletes hash fields
func (c *Client) HDel(ctx context.Context, key string, fields ...string) (int64, error) {
	args := make([]interface{}, len(fields)+1)
	args[0] = key
	for i, f := range fields {
		args[i+1] = f
	}
	result, err := c.Do(ctx, "HDEL", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// HExists checks if a hash field exists
func (c *Client) HExists(ctx context.Context, key, field string) (bool, error) {
	result, err := c.Do(ctx, "HEXISTS", key, field)
	if err != nil {
		return false, err
	}
	return result.(int64) == 1, nil
}

// HLen gets the number of fields in a hash
func (c *Client) HLen(ctx context.Context, key string) (int64, error) {
	result, err := c.Do(ctx, "HLEN", key)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// List operations

// LPush pushes to the left of a list
func (c *Client) LPush(ctx context.Context, key string, values ...interface{}) (int64, error) {
	args := make([]interface{}, len(values)+1)
	args[0] = key
	for i, v := range values {
		args[i+1] = v
	}
	result, err := c.Do(ctx, "LPUSH", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// RPush pushes to the right of a list
func (c *Client) RPush(ctx context.Context, key string, values ...interface{}) (int64, error) {
	args := make([]interface{}, len(values)+1)
	args[0] = key
	for i, v := range values {
		args[i+1] = v
	}
	result, err := c.Do(ctx, "RPUSH", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// LPop pops from the left of a list
func (c *Client) LPop(ctx context.Context, key string) (string, error) {
	result, err := c.Do(ctx, "LPOP", key)
	if err == ErrNil {
		return "", ErrNil
	}
	if err != nil {
		return "", err
	}
	return result.(string), nil
}

// RPop pops from the right of a list
func (c *Client) RPop(ctx context.Context, key string) (string, error) {
	result, err := c.Do(ctx, "RPOP", key)
	if err == ErrNil {
		return "", ErrNil
	}
	if err != nil {
		return "", err
	}
	return result.(string), nil
}

// LRange gets a range of list elements
func (c *Client) LRange(ctx context.Context, key string, start, stop int64) ([]string, error) {
	result, err := c.Do(ctx, "LRANGE", key, start, stop)
	if err != nil {
		return nil, err
	}

	items := result.([]interface{})
	strs := make([]string, len(items))
	for i, item := range items {
		strs[i] = item.(string)
	}
	return strs, nil
}

// LLen gets the length of a list
func (c *Client) LLen(ctx context.Context, key string) (int64, error) {
	result, err := c.Do(ctx, "LLEN", key)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Set operations

// SAdd adds to a set
func (c *Client) SAdd(ctx context.Context, key string, members ...interface{}) (int64, error) {
	args := make([]interface{}, len(members)+1)
	args[0] = key
	for i, m := range members {
		args[i+1] = m
	}
	result, err := c.Do(ctx, "SADD", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// SMembers gets all set members
func (c *Client) SMembers(ctx context.Context, key string) ([]string, error) {
	result, err := c.Do(ctx, "SMEMBERS", key)
	if err != nil {
		return nil, err
	}

	items := result.([]interface{})
	strs := make([]string, len(items))
	for i, item := range items {
		strs[i] = item.(string)
	}
	return strs, nil
}

// SIsMember checks if a member is in a set
func (c *Client) SIsMember(ctx context.Context, key, member string) (bool, error) {
	result, err := c.Do(ctx, "SISMEMBER", key, member)
	if err != nil {
		return false, err
	}
	return result.(int64) == 1, nil
}

// SRem removes from a set
func (c *Client) SRem(ctx context.Context, key string, members ...string) (int64, error) {
	args := make([]interface{}, len(members)+1)
	args[0] = key
	for i, m := range members {
		args[i+1] = m
	}
	result, err := c.Do(ctx, "SREM", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// SCard gets the cardinality of a set
func (c *Client) SCard(ctx context.Context, key string) (int64, error) {
	result, err := c.Do(ctx, "SCARD", key)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Sorted Set operations

// ZAdd adds to a sorted set
func (c *Client) ZAdd(ctx context.Context, key string, members ...ZMember) (int64, error) {
	args := make([]interface{}, len(members)*2+1)
	args[0] = key
	for i, m := range members {
		args[i*2+1] = m.Score
		args[i*2+2] = m.Member
	}
	result, err := c.Do(ctx, "ZADD", args...)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// ZMember represents a sorted set member
type ZMember struct {
	Score  float64
	Member interface{}
}

// ZRange gets a range of sorted set members
func (c *Client) ZRange(ctx context.Context, key string, start, stop int64) ([]string, error) {
	result, err := c.Do(ctx, "ZRANGE", key, start, stop)
	if err != nil {
		return nil, err
	}

	items := result.([]interface{})
	strs := make([]string, len(items))
	for i, item := range items {
		strs[i] = item.(string)
	}
	return strs, nil
}

// ZRangeWithScores gets members with scores
func (c *Client) ZRangeWithScores(ctx context.Context, key string, start, stop int64) ([]ZMember, error) {
	result, err := c.Do(ctx, "ZRANGE", key, start, stop, "WITHSCORES")
	if err != nil {
		return nil, err
	}

	items := result.([]interface{})
	members := make([]ZMember, len(items)/2)
	for i := 0; i < len(items); i += 2 {
		members[i/2] = ZMember{
			Score:  items[i+1].(float64),
			Member: items[i],
		}
	}
	return members, nil
}

// ZRank gets the rank of a member
func (c *Client) ZRank(ctx context.Context, key, member string) (int64, error) {
	result, err := c.Do(ctx, "ZRANK", key, member)
	if err == ErrNil {
		return -1, nil
	}
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// ZScore gets the score of a member
func (c *Client) ZScore(ctx context.Context, key, member string) (float64, error) {
	result, err := c.Do(ctx, "ZSCORE", key, member)
	if err == ErrNil {
		return 0, ErrNil
	}
	if err != nil {
		return 0, err
	}
	return result.(float64), nil
}

// ZIncrBy increments the score of a member
func (c *Client) ZIncrBy(ctx context.Context, key string, increment float64, member string) (float64, error) {
	result, err := c.Do(ctx, "ZINCRBY", key, increment, member)
	if err != nil {
		return 0, err
	}
	return result.(float64), nil
}

// Pub/Sub operations

// PubSub represents a pub/sub subscription
type PubSub struct {
	c       *Client
	ch      chan interface{}
	conn    *Conn
	patterns []string
	channels []string
}

// Subscribe subscribes to channels
func (c *Client) Subscribe(ctx context.Context, channels ...string) (*PubSub, error) {
	conn, err := c.pool.Get(ctx)
	if err != nil {
		return nil, err
	}

	ps := &PubSub{
		c:       c,
		ch:      make(chan interface{}, 100),
		conn:    conn,
		channels: channels,
	}

	go func() {
		defer c.pool.Put(conn)

		// Send SUBSCRIBE command
		args := make([]interface{}, len(channels))
		for i, ch := range channels {
			args[i] = ch
		}
		conn.Do("SUBSCRIBE", args...)

		// Read messages
		for {
			msg, err := conn.readResponse()
			if err != nil {
				return
			}

			items, ok := msg.([]interface{})
			if !ok || len(items) < 3 {
				continue
			}

			ps.ch <- Message{
				Type:    items[0].(string),
				Channel: items[1].(string),
				Payload: items[2].(string),
			}
		}
	}()

	return ps, nil
}

// Message represents a pub/sub message
type Message struct {
	Type    string
	Channel string
	Payload string
}

// Receive receives a message
func (ps *PubSub) Receive(ctx context.Context) (interface{}, error) {
	select {
	case msg := <-ps.ch:
		return msg, nil
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

// Close closes the subscription
func (ps *PubSub) Close() error {
	return ps.conn.Close()
}

// Publish publishes a message
func (c *Client) Publish(ctx context.Context, channel, message string) (int64, error) {
	result, err := c.Do(ctx, "PUBLISH", channel, message)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// Pipeline

// Pipeline represents a pipeline
type Pipeline struct {
	c      *Client
	ctx    context.Context
	cmds   [][]interface{}
	conn   *Conn
}

// Pipeline returns a new pipeline
func (c *Client) Pipeline(ctx context.Context) (*Pipeline, error) {
	conn, err := c.pool.Get(ctx)
	if err != nil {
		return nil, err
	}

	return &Pipeline{
		c:    c,
		ctx:  ctx,
		cmds: make([][]interface{}, 0),
		conn: conn,
	}, nil
}

// Append adds a command to the pipeline
func (p *Pipeline) Append(cmd string, args ...interface{}) {
	p.cmds = append(p.cmds, append([]interface{}{cmd}, args...))
}

// Set adds a SET command
func (p *Pipeline) Set(key, value interface{}) {
	p.Append("SET", key, value)
}

// Get adds a GET command
func (p *Pipeline) Get(key string) {
	p.Append("GET", key)
}

// Incr adds an INCR command
func (p *Pipeline) Incr(key string) {
	p.Append("INCR", key)
}

// HSet adds an HSET command
func (p *Pipeline) HSet(key, field, value interface{}) {
	p.Append("HSET", key, field, value)
}

// LPush adds an LPUSH command
func (p *Pipeline) LPush(key, value interface{}) {
	p.Append("LPUSH", key, value)
}

// Exec executes all commands
func (p *Pipeline) Exec() ([]interface{}, error) {
	if len(p.cmds) == 0 {
		return nil, nil
	}

	// Execute all commands
	for _, cmd := range p.cmds {
		if err := p.conn.writeCommand(cmd[0].(string), cmd[1:]...); err != nil {
			return nil, err
		}
	}
	p.conn.bw.Flush()

	// Read all responses
	results := make([]interface{}, len(p.cmds))
	for i := range p.cmds {
		resp, err := p.conn.readResponse()
		if err != nil {
			results[i] = err
		} else {
			results[i] = resp
		}
	}

	// Return connection to pool
	p.c.pool.Put(p.conn)

	return results, nil
}

// Transaction

// Tx represents a Redis transaction
type Tx struct {
	*c
}

// Watch watches keys for changes
func (c *Client) Watch(ctx context.Context, fn func(*Tx) error, keys ...string) error {
	conn, err := c.pool.Get(ctx)
	if err != nil {
		return err
	}
	defer c.pool.Put(conn)

	for {
		// Execute WATCH
		args := make([]interface{}, len(keys))
		for i, k := range keys {
			args[i] = k
		}
		if _, err := conn.Do("WATCH", args...); err != nil {
			return err
		}

		// Execute transaction
		tx := &Tx{c: &Client{pool: &Pool{}}}

		if err := fn(tx); err != nil {
			conn.Do("UNWATCH")
			return err
		}

		// Execute MULTI/EXEC
		if _, err := conn.Do("MULTI"); err != nil {
			return err
		}

		// Check if transaction was aborted
		result, err := conn.Do("EXEC")
		if err != nil {
			return err
		}

		if result == nil {
			// Transaction aborted, retry
			continue
		}

		return nil
	}
}

// Script operations

// Eval executes a Lua script
func (c *Client) Eval(ctx context.Context, script string, keys []string, args ...interface{}) (interface{}, error) {
	cmd := []interface{}{script, len(keys)}
	cmd = append(cmd, keys...)
	cmd = append(cmd, args...)
	return c.Do(ctx, "EVAL", cmd...)
}

// EvalSha executes a Lua script by SHA
func (c *Client) EvalSha(ctx context.Context, sha1 string, keys []string, args ...interface{}) (interface{}, error) {
	cmd := []interface{}{sha1, len(keys)}
	cmd = append(cmd, keys...)
	cmd = append(cmd, args...)
	return c.Do(ctx, "EVALSHA", cmd...)
}

// ScriptLoad loads a script
func (c *Client) ScriptLoad(ctx context.Context, script string) (string, error) {
	result, err := c.Do(ctx, "SCRIPT", "LOAD", script)
	if err != nil {
		return "", err
	}
	return result.(string), nil
}

// ScriptExists checks if scripts exist
func (c *Client) ScriptExists(ctx context.Context, sha1 ...string) ([]bool, error) {
	args := make([]interface{}, len(sha1)+1)
	args[0] = "EXISTS"
	for i, s := range sha1 {
		args[i+1] = s
	}
	result, err := c.Do(ctx, "SCRIPT", args...)
	if err != nil {
		return nil, err
	}

	items := result.([]interface{})
	bools := make([]bool, len(items))
	for i, item := range items {
		bools[i] = item.(int64) == 1
	}
	return bools, nil
}

// Cluster operations

// ClusterClient is a Redis cluster client
type ClusterClient struct {
	clients   map[string]*Client
	slots     []string
	logger    *slog.Logger
	mu        sync.RWMutex
}

// NewClusterClient creates a new cluster client
func NewClusterClient(nodes []string, logger *slog.Logger) (*ClusterClient, error) {
	cc := &ClusterClient{
		clients: make(map[string]*Client),
		slots:   make([]string, 16384),
		logger:  logger,
	}

	for _, node := range nodes {
		cc.clients[node] = NewClient(node)
	}

	return cc, nil
}

// GetClient gets the client for a key
func (cc *ClusterClient) GetClient(key string) (*Client, error) {
	slot := KeySlot(key)

	cc.mu.RLock()
	defer cc.mu.RUnlock()

	// Find node responsible for slot
	node := cc.slots[slot]
	if node == "" {
		// Use first node as fallback
		for _, client := range cc.clients {
			return client, nil
		}
	}

	return cc.clients[node], nil
}

// KeySlot calculates the slot for a key
func KeySlot(key string) int {
	if strings.HasPrefix(key, "{") {
		end := strings.Index(key, "}")
		if end > 0 {
			key = key[1:end]
		}
	}

	h := fnv.New32a()
	h.Write([]byte(key))
	return int(h.Sum32()) % 16384
}

// Scan operations

// Scan iterates over keys
func (c *Client) Scan(ctx context.Context, cursor int64, match string, count int64) ([]string, int64, error) {
	result, err := c.Do(ctx, "SCAN", cursor, "MATCH", match, "COUNT", count)
	if err != nil {
		return nil, 0, err
	}

	items := result.([]interface{})
	newCursor, _ := strconv.ParseInt(items[0].(string), 10, 64)

	keyItems := items[1].([]interface{})
	keys := make([]string, len(keyItems))
	for i, k := range keyItems {
		keys[i] = k.(string)
	}

	return keys, newCursor, nil
}

// SScan iterates over set members
func (c *Client) SScan(ctx context.Context, key string, cursor int64, match string, count int64) ([]string, int64, error) {
	result, err := c.Do(ctx, "SSCAN", key, cursor, "MATCH", match, "COUNT", count)
	if err != nil {
		return nil, 0, err
	}

	items := result.([]interface{})
	newCursor, _ := strconv.ParseInt(items[0].(string), 10, 64)

	memberItems := items[1].([]interface{})
	members := make([]string, len(memberItems))
	for i, m := range memberItems {
		members[i] = m.(string)
	}

	return members, newCursor, nil
}

// ZScan iterates over sorted set members with scores
func (c *Client) ZScan(ctx context.Context, key string, cursor int64, match string, count int64) ([]ZMember, int64, error) {
	result, err := c.Do(ctx, "ZSCAN", key, cursor, "MATCH", match, "COUNT", count)
	if err != nil {
		return nil, 0, err
	}

	items := result.([]interface{})
	newCursor, _ := strconv.ParseInt(items[0].(string), 10, 64)

	memberItems := items[1].([]interface{})
	members := make([]ZMember, len(memberItems)/2)
	for i := 0; i < len(memberItems); i += 2 {
		members[i/2] = ZMember{
			Score:  memberItems[i+1].(float64),
			Member: memberItems[i],
		}
	}

	return members, newCursor, nil
}

// JSON operations (using Redis Stack)

// JSONSet sets a JSON value
func (c *Client) JSONSet(ctx context.Context, key, path string, value interface{}) error {
	data, err := json.Marshal(value)
	if err != nil {
		return err
	}
	_, err = c.Do(ctx, "JSON.SET", key, path, data)
	return err
}

// JSONGet gets a JSON value
func (c *Client) JSONGet(ctx context.Context, key, path string, dest interface{}) error {
	result, err := c.Do(ctx, "JSON.GET", key, path)
	if err == ErrNil {
		return ErrNil
	}
	if err != nil {
		return err
	}

	if str, ok := result.(string); ok {
		return json.Unmarshal([]byte(str), dest)
	}

	return json.Unmarshal(result.([]byte), dest)
}

// JSONDel deletes a JSON value
func (c *Client) JSONDel(ctx context.Context, key, path string) (int64, error) {
	result, err := c.Do(ctx, "JSON.DEL", key, path)
	if err != nil {
		return 0, err
	}
	return result.(int64), nil
}

// JSONType gets the type of a JSON value
func (c *Client) JSONType(ctx context.Context, key, path string) (string, error) {
	result, err := c.Do(ctx, "JSON.TYPE", key, path)
	if err != nil {
		return "", err
	}
	return result.(string), nil
}

// Helper functions

// Compress compresses data for storage
func Compress(data []byte) ([]byte, error) {
	var buf bytes.Buffer
	w := gzip.NewWriter(&buf)
	if _, err := w.Write(data); err != nil {
		return nil, err
	}
	if err := w.Close(); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// Decompress decompresses data
func Decompress(data []byte) ([]byte, error) {
	r, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		return nil, err
	}
	defer r.Close()
	return io.ReadAll(r)
}

// Key represents a cache key
type Key struct {
	prefix string
	id     string
}

// NewKey creates a new key
func NewKey(prefix, id string) Key {
	return Key{prefix: prefix, id: id}
}

// String returns the key string
func (k Key) String() string {
	return k.prefix + ":" + k.id
}

// ScanKeys scans keys matching a pattern
func (c *Client) ScanKeys(ctx context.Context, pattern string) ([]string, error) {
	var allKeys []string
	var cursor int64 = 0

	for {
		keys, newCursor, err := c.Scan(ctx, cursor, pattern, 100)
		if err != nil {
			return nil, err
		}

		allKeys = append(allKeys, keys...)

		if newCursor == 0 {
			break
		}
		cursor = newCursor
	}

	return allKeys, nil
}

// Cache provides a simple caching interface
type Cache interface {
	Get(ctx context.Context, key string) (interface{}, error)
	Set(ctx context.Context, key string, value interface{}, ttl time.Duration) error
	Delete(ctx context.Context, key string) error
}

// RedisCache implements Cache using Redis
type RedisCache struct {
	c *Client
}

// NewRedisCache creates a new Redis cache
func NewRedisCache(c *Client) *RedisCache {
	return &RedisCache{c: c}
}

// Get gets a cached value
func (rc *RedisCache) Get(ctx context.Context, key string) (interface{}, error) {
	result, err := rc.c.Get(ctx, key)
	if err != nil {
		return nil, err
	}

	var value interface{}
	if err := json.Unmarshal([]byte(result), &value); err != nil {
		return nil, err
	}

	return value, nil
}

// Set sets a cached value
func (rc *RedisCache) Set(ctx context.Context, key string, value interface{}, ttl time.Duration) error {
	data, err := json.Marshal(value)
	if err != nil {
		return err
	}
	return rc.c.SetEX(ctx, key, data, ttl)
}

// Delete deletes a cached value
func (rc *RedisCache) Delete(ctx context.Context, key string) error {
	_, err := rc.c.Del(ctx, key)
	return err
}
