package orm

import (
	"context"
	"database/sql"
	"fmt"
	"log/slog"
	"reflect"
	"strings"
	"sync"
	"time"

	_ "github.com/lib/pq"   // PostgreSQL driver
	_ "github.com/mattn/go-sqlite3" // SQLite driver
)

// Dialect represents a database dialect
type Dialect string

const (
	DialectPostgreSQL Dialect = "postgres"
	DialectMySQL     Dialect = "mysql"
	DialectSQLite    Dialect = "sqlite"
	DialectSQLServer Dialect = "mssql"
)

// Config holds database configuration
type Config struct {
	Dialect       Dialect
	DSN           string
	MaxOpenConns  int
	MaxIdleConns  int
	ConnMaxLifetime time.Duration
	ConnMaxIdleTime  time.Duration
	QueryTimeout    time.Duration
	Logger         *slog.Logger
}

// DefaultConfig returns default configuration
func DefaultConfig() Config {
	return Config{
		MaxOpenConns:   25,
		MaxIdleConns:   5,
		ConnMaxLifetime: time.Hour,
		ConnMaxIdleTime: 5 * time.Minute,
		QueryTimeout:    30 * time.Second,
		Logger:         slog.Default(),
	}
}

// DB represents a database connection manager
type DB struct {
	sqlDB       *sql.DB
	dialect     Dialect
	config      Config
	logger      *slog.Logger
	queryCache  *QueryCache
	stats       *DBStats
	mu          sync.RWMutex
}

// DBStats holds database statistics
type DBStats struct {
	QueriesTotal   int64
	QueriesSuccess int64
	QueriesError   int64
	QueryDuration  time.Duration
	mu             sync.Mutex
}

// Open opens a database connection
func Open(config Config) (*DB, error) {
	db := &DB{
		dialect:    config.Dialect,
		config:     config,
		logger:     config.Logger,
		queryCache: NewQueryCache(100),
		stats:      &DBStats{},
	}

	if db.logger == nil {
		db.logger = slog.Default()
	}

	sqlDB, err := sql.Open(string(db.dialect), config.DSN)
	if err != nil {
		return nil, fmt.Errorf("failed to open database: %w", err)
	}

	sqlDB.SetMaxOpenConns(config.MaxOpenConns)
	sqlDB.SetMaxIdleConns(config.MaxIdleConns)
	sqlDB.SetConnMaxLifetime(config.ConnMaxLifetime)
	sqlDB.SetConnMaxIdleTime(config.ConnMaxIdleTime)

	db.sqlDB = sqlDB

	// Test connection
	if err := db.Ping(); err != nil {
		return nil, fmt.Errorf("failed to ping database: %w", err)
	}

	return db, nil
}

// Close closes the database connection
func (db *DB) Close() error {
	return db.sqlDB.Close()
}

// Ping tests the database connection
func (db *DB) Ping() error {
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	return db.sqlDB.PingContext(ctx)
}

// BeginTx starts a new transaction
func (db *DB) BeginTx(ctx context.Context, opts *sql.TxOptions) (*Tx, error) {
	tx, err := db.sqlDB.BeginTx(ctx, opts)
	if err != nil {
		return nil, fmt.Errorf("failed to begin transaction: %w", err)
	}
	return &Tx{tx: tx, db: db, ctx: ctx}, nil
}

// Begin starts a new transaction with default options
func (db *DB) Begin(ctx context.Context) (*Tx, error) {
	return db.BeginTx(ctx, nil)
}

// Query executes a query that returns rows
func (db *DB) Query(ctx context.Context, query string, args ...interface{}) (*sql.Rows, error) {
	start := time.Now()
	defer db.recordQuery(start)

	if db.config.QueryTimeout > 0 {
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeout(ctx, db.config.QueryTimeout)
		defer cancel()
	}

	rows, err := db.sqlDB.QueryContext(ctx, query, args...)
	if err != nil {
		db.recordError()
		return nil, fmt.Errorf("query failed: %w", err)
	}

	return rows, nil
}

// QueryRow executes a query that returns a single row
func (db *DB) QueryRow(ctx context.Context, query string, args ...interface{}) *sql.Row {
	start := time.Now()
	defer db.recordQuery(start)

	if db.config.QueryTimeout > 0 {
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeout(ctx, db.config.QueryTimeout)
		defer cancel()
	}

	return db.sqlDB.QueryRowContext(ctx, query, args...)
}

// Exec executes a query that doesn't return rows
func (db *DB) Exec(ctx context.Context, query string, args ...interface{}) (sql.Result, error) {
	start := time.Now()
	defer db.recordQuery(start)

	if db.config.QueryTimeout > 0 {
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeout(ctx, db.config.QueryTimeout)
		defer cancel()
	}

	result, err := db.sqlDB.ExecContext(ctx, query, args...)
	if err != nil {
		db.recordError()
		return nil, fmt.Errorf("exec failed: %w", err)
	}

	return result, nil
}

// recordQuery records a successful query
func (db *DB) recordQuery(start time.Time) {
	db.stats.mu.Lock()
	defer db.stats.mu.Unlock()
	db.stats.QueriesTotal++
	db.stats.QueriesSuccess++
	db.stats.QueryDuration += time.Since(start)
}

// recordError records a failed query
func (db *DB) recordError() {
	db.stats.mu.Lock()
	defer db.stats.mu.Unlock()
	db.stats.QueriesError++
}

// Stats returns database statistics
func (db *DB) Stats() sql.DBStats {
	return db.sqlDB.Stats()
}

// GetStats returns internal stats
func (db *DB) GetStats() *DBStats {
	return db.stats
}

// Tx represents a database transaction
type Tx struct {
	tx  *sql.Tx
	db  *DB
	ctx context.Context
}

// Commit commits the transaction
func (tx *Tx) Commit() error {
	if err := tx.tx.Commit(); err != nil {
		return fmt.Errorf("failed to commit transaction: %w", err)
	}
	return nil
}

// Rollback rolls back the transaction
func (tx *Tx) Rollback() error {
	if err := tx.tx.Rollback(); err != nil {
		return fmt.Errorf("failed to rollback transaction: %w", err)
	}
	return nil
}

// Query executes a query in the transaction
func (tx *Tx) Query(query string, args ...interface{}) (*sql.Rows, error) {
	return tx.tx.QueryContext(tx.ctx, query, args...)
}

// QueryRow executes a query that returns a single row
func (tx *Tx) QueryRow(query string, args ...interface{}) *sql.Row {
	return tx.tx.QueryRowContext(tx.ctx, query, args...)
}

// Exec executes a query in the transaction
func (tx *Tx) Exec(query string, args ...interface{}) (sql.Result, error) {
	return tx.tx.ExecContext(tx.ctx, query, args...)
}

// Model represents a database table
type Model struct {
	TableName string
	Fields    []Field
	PrimaryKey string
}

// Field represents a model field
type Field struct {
	Name      string
	Column    string
	Type      reflect.Kind
	Tags      map[string]string
	OmitEmpty bool
}

// ModelInfo holds metadata about a model
type ModelInfo struct {
	TableName   string
	Columns     []string
	PrimaryKey  string
	AutoIncrement bool
	CreatedAt   string
	UpdatedAt   string
}

// ModelRegistry manages model metadata
type ModelRegistry struct {
	mu     sync.RWMutex
	models map[reflect.Type]*ModelInfo
}

// NewModelRegistry creates a new model registry
func NewModelRegistry() *ModelRegistry {
	return &ModelRegistry{
		models: make(map[reflect.Type]*ModelInfo),
	}
}

// Register registers a model
func (r *ModelRegistry) Register(model interface{}) *ModelInfo {
	r.mu.Lock()
	defer r.mu.Unlock()

	t := reflect.TypeOf(model)
	if t.Kind() == reflect.Ptr {
		t = t.Elem()
	}

	info := &ModelInfo{}

	for i := 0; i < t.NumField(); i++ {
		field := t.Field(i)
		column := field.Tag.Get("db")
		if column == "" {
			column = toSnakeCase(field.Name)
		}

		info.Columns = append(info.Columns, column)

		if field.Tag.Get("primary") == "true" {
			info.PrimaryKey = column
		}

		if field.Tag.Get("auto") == "true" {
			info.AutoIncrement = true
		}

		if field.Tag.Get("created") == "true" {
			info.CreatedAt = column
		}

		if field.Tag.Get("updated") == "true" {
			info.UpdatedAt = column
		}
	}

	info.TableName = t.Name()
	if table := reflect.TypeOf(model).Elem().Field(0).Tag.Get("table"); table != "" {
		info.TableName = table
	}

	r.models[t] = info
	return info
}

// Get returns model info
func (r *ModelRegistry) Get(t reflect.Type) (*ModelInfo, bool) {
	r.mu.RLock()
	defer r.mu.RUnlock()
	info, ok := r.models[t]
	return info, ok
}

// QueryCache caches query results
type QueryCache struct {
	mu      sync.RWMutex
	cache   map[string]*CacheEntry
	maxSize int
	hits    int64
	misses  int64
}

// CacheEntry represents a cached query result
type CacheEntry struct {
	Value     interface{}
	ExpiresAt time.Time
	CreatedAt time.Time
}

// NewQueryCache creates a new query cache
func NewQueryCache(maxSize int) *QueryCache {
	if maxSize <= 0 {
		maxSize = 100
	}
	return &QueryCache{
		cache:   make(map[string]*CacheEntry),
		maxSize: maxSize,
	}
}

// Get retrieves a cached value
func (c *QueryCache) Get(key string) (interface{}, bool) {
	c.mu.RLock()
	defer c.mu.RUnlock()

	entry, ok := c.cache[key]
	if !ok {
		atomic.AddInt64(&c.misses, 1)
		return nil, false
	}

	if time.Now().After(entry.ExpiresAt) {
		return nil, false
	}

	atomic.AddInt64(&c.hits, 1)
	return entry.Value, true
}

// Set stores a value in the cache
func (c *QueryCache) Set(key string, value interface{}, ttl time.Duration) {
	c.mu.Lock()
	defer c.mu.Unlock()

	if len(c.cache) >= c.maxSize {
		c.evict()
	}

	c.cache[key] = &CacheEntry{
		Value:     value,
		CreatedAt: time.Now(),
		ExpiresAt: time.Now().Add(ttl),
	}
}

// evict removes expired entries
func (c *QueryCache) evict() {
	now := time.Now()
	for key, entry := range c.cache {
		if now.After(entry.ExpiresAt) {
			delete(c.cache, key)
		}
	}
}

// Clear clears the cache
func (c *QueryCache) Clear() {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.cache = make(map[string]*CacheEntry)
}

// CacheStats returns cache statistics
func (c *QueryCache) Stats() (hits, misses int64) {
	c.mu.RLock()
	defer c.mu.RUnlock()
	return c.hits, c.misses
}

// Migration represents a database migration
type Migration struct {
	Version   int
	Name      string
	Up        string
	Down      string
	AppliedAt time.Time
}

// Migrator handles database migrations
type Migrator struct {
	db    *DB
	table string
	mu    sync.Mutex
}

// NewMigrator creates a new migrator
func NewMigrator(db *DB) *Migrator {
	return &Migrator{
		db:    db,
		table: "schema_migrations",
	}
}

// CreateMigrationsTable creates the migrations table
func (m *Migrator) CreateMigrationsTable(ctx context.Context) error {
	query := fmt.Sprintf(`
		CREATE TABLE IF NOT EXISTS %s (
			version INT PRIMARY KEY,
			name VARCHAR(255) NOT NULL,
			applied_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
		)
	`, m.table)

	_, err := m.db.Exec(ctx, query)
	return err
}

// MigrateUp runs pending migrations
func (m *Migrator) MigrateUp(ctx context.Context, migrations []*Migration) error {
	m.mu.Lock()
	defer m.mu.Unlock()

	if err := m.CreateMigrationsTable(ctx); err != nil {
		return fmt.Errorf("failed to create migrations table: %w", err)
	}

	for _, migration := range migrations {
		applied, err := m.isApplied(ctx, migration.Version)
		if err != nil {
			return err
		}

		if applied {
			continue
		}

		if _, err := m.db.Exec(ctx, migration.Up); err != nil {
			return fmt.Errorf("migration %d (%s) failed: %w", migration.Version, migration.Name, err)
		}

		if err := m.recordMigration(ctx, migration); err != nil {
			return fmt.Errorf("failed to record migration: %w", err)
		}

		m.db.logger.Info("migration applied",
			"version", migration.Version,
			"name", migration.Name,
		)
	}

	return nil
}

// MigrateDown rolls back the last migration
func (m *Migrator) MigrateDown(ctx context.Context, migrations []*Migration) error {
	m.mu.Lock()
	defer m.mu.Unlock()

	if len(migrations) == 0 {
		return nil
	}

	migration := migrations[len(migrations)-1]

	applied, err := m.isApplied(ctx, migration.Version)
	if err != nil {
		return err
	}

	if !applied {
		return nil
	}

	if _, err := m.db.Exec(ctx, migration.Down); err != nil {
		return fmt.Errorf("migration %d down failed: %w", migration.Version, err)
	}

	if err := m.deleteMigration(ctx, migration.Version); err != nil {
		return fmt.Errorf("failed to delete migration record: %w", err)
	}

	m.db.logger.Info("migration rolled back",
		"version", migration.Version,
		"name", migration.Name,
	)

	return nil
}

func (m *Migrator) isApplied(ctx context.Context, version int) (bool, error) {
	query := fmt.Sprintf("SELECT COUNT(*) FROM %s WHERE version = $1", m.table)
	row := m.db.QueryRow(ctx, query, version)

	var count int
	if err := row.Scan(&count); err != nil {
		return false, fmt.Errorf("failed to check migration: %w", err)
	}

	return count > 0, nil
}

func (m *Migrator) recordMigration(ctx context.Context, migration *Migration) error {
	query := fmt.Sprintf("INSERT INTO %s (version, name) VALUES ($1, $2)", m.table)
	_, err := m.db.Exec(ctx, query, migration.Version, migration.Name)
	return err
}

func (m *Migrator) deleteMigration(ctx context.Context, version int) error {
	query := fmt.Sprintf("DELETE FROM %s WHERE version = $1", m.table)
	_, err := m.db.Exec(ctx, query, version)
	return err
}

// CreateTableMigration creates a migration for creating a table
func CreateTableMigration(table string, columns []ColumnDef) *Migration {
	return &Migration{
		Up:   GenerateCreateTableSQL(table, columns),
		Down: fmt.Sprintf("DROP TABLE IF EXISTS %s", table),
	}
}

// ColumnDef defines a column
type ColumnDef struct {
	Name    string
	Type    string
	NotNull bool
	Default interface{}
	Primary bool
	Auto    bool
	Unique  bool
}

// GenerateCreateTableSQL generates CREATE TABLE SQL
func GenerateCreateTableSQL(table string, columns []ColumnDef) string {
	var colDefs []string
	var primaryKeys []string

	for _, col := range columns {
		colDef := fmt.Sprintf("  %s %s", col.Name, col.Type)

		if col.NotNull {
			colDef += " NOT NULL"
		}

		if col.Default != nil {
			colDef += fmt.Sprintf(" DEFAULT %v", col.Default)
		}

		if col.Unique {
			colDef += " UNIQUE"
		}

		if col.Primary {
			primaryKeys = append(primaryKeys, col.Name)
		}

		if col.Auto {
			colDef += " AUTOINCREMENT"
		}

		colDefs = append(colDefs, colDef)
	}

	if len(primaryKeys) > 0 {
		colDefs = append(colDefs, fmt.Sprintf("  PRIMARY KEY (%s)", strings.Join(primaryKeys, ", ")))
	}

	return fmt.Sprintf("CREATE TABLE %s (\n%s\n)", table, strings.Join(colDefs, ",\n"))
}

// CreateIndexMigration creates a migration for adding an index
func CreateIndexMigration(table, name string, columns []string, unique bool) *Migration {
	uniqueStr := ""
	if unique {
		uniqueStr = "UNIQUE "
	}

	return &Migration{
		Up:   fmt.Sprintf("CREATE %sINDEX %s ON %s (%s)", uniqueStr, name, table, strings.Join(columns, ", ")),
		Down: fmt.Sprintf("DROP INDEX %s", name),
	}
}

// AddColumnMigration creates a migration for adding a column
func AddColumnMigration(table, name, colType string, notNull bool, defaultVal interface{}) *Migration {
	up := fmt.Sprintf("ALTER TABLE %s ADD COLUMN %s %s", table, name, colType)
	if notNull {
		up += fmt.Sprintf(" NOT NULL DEFAULT %v", defaultVal)
	}

	return &Migration{
		Up:   up,
		Down: fmt.Sprintf("ALTER TABLE %s DROP COLUMN %s", table, name),
	}
}

// EagerLoader handles eager loading of relations
type EagerLoader struct {
	db       *DB
	preloads map[string]*QueryBuilder
}

// NewEagerLoader creates a new eager loader
func NewEagerLoader(db *DB) *EagerLoader {
	return &EagerLoader{
		db:       db,
		preloads: make(map[string]*QueryBuilder),
	}
}

// Preload adds a relation to preload
func (l *EagerLoader) Preload(relation string, query *QueryBuilder) {
	l.preloads[relation] = query
}

// Load executes the eager loading
func (l *EagerLoader) Load(ctx context.Context, results interface{}, relation string) error {
	return nil // Implementation depends on relation type
}

// BatchExecutor handles batch operations
type BatchExecutor struct {
	db          *DB
	batchSize   int
	transaction bool
}

// NewBatchExecutor creates a new batch executor
func NewBatchExecutor(db *DB, batchSize int) *BatchExecutor {
	return &BatchExecutor{
		db:        db,
		batchSize: batchSize,
	}
}

// BatchInsert executes batch insert
func (e *BatchExecutor) BatchInsert(ctx context.Context, table string, columns []string, rows [][]interface{}) error {
	if len(rows) == 0 {
		return nil
	}

	tx, err := e.db.Begin(ctx)
	if err != nil {
		return fmt.Errorf("failed to begin transaction: %w", err)
	}
	defer tx.Rollback()

	placeholders := make([]string, len(columns))
	for i := range columns {
		placeholders[i] = "?"
	}
	placeholderStr := fmt.Sprintf("(%s)", strings.Join(placeholders, ", "))

	stmt, err := tx.tx.PrepareContext(ctx, fmt.Sprintf(
		"INSERT INTO %s (%s) VALUES %s",
		table,
		strings.Join(columns, ", "),
		placeholderStr,
	))
	if err != nil {
		return fmt.Errorf("failed to prepare statement: %w", err)
	}
	defer stmt.Close()

	for _, row := range rows {
		_, err := stmt.ExecContext(ctx, row...)
		if err != nil {
			return fmt.Errorf("failed to insert row: %w", err)
		}
	}

	if err := tx.Commit(); err != nil {
		return fmt.Errorf("failed to commit transaction: %w", err)
	}

	return nil
}

// Hooks define before/after operations
type Hooks struct {
	BeforeCreate []func(interface{}) error
	AfterCreate  []func(interface{}) error
	BeforeUpdate []func(interface{}) error
	AfterUpdate  []func(interface{}) error
	BeforeDelete []func(interface{}) error
	AfterDelete []func(interface{}) error
}

// RunBeforeCreate runs before create hooks
func (h *Hooks) RunBeforeCreate(model interface{}) error {
	for _, hook := range h.BeforeCreate {
		if err := hook(model); err != nil {
			return err
		}
	}
	return nil
}

// RunAfterCreate runs after create hooks
func (h *Hooks) RunAfterCreate(model interface{}) error {
	for _, hook := range h.AfterCreate {
		if err := hook(model); err != nil {
			return err
		}
	}
	return nil
}

// atomic helper for int64 operations
var _ int64 = 0 // Placeholder for atomic import

// toSnakeCase converts a string to snake_case
func toSnakeCase(s string) string {
	var result strings.Builder
	for i, r := range s {
		if i > 0 && 'A' <= r && r <= 'Z' {
			result.WriteRune('_')
		}
		result.WriteRune(r)
	}
	return strings.ToLower(result.String())
}

// Validator defines model validation
type Validator interface {
	Validate() error
}

// ValidationError represents a validation error
type ValidationError struct {
	Field   string
	Message string
}

func (e *ValidationError) Error() string {
	return fmt.Sprintf("%s: %s", e.Field, e.Message)
}
