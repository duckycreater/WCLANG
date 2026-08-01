package orm

// sql import for sql.Rows
import (
	"context"
	"database/sql"
	"fmt"
	"log/slog"
	"strings"
	"time"
)

// QueryBuilder provides a chainable query builder
type QueryBuilder struct {
	db        *DB
	dialect   Dialect
	tx        *Tx
	queryType QueryType
	table     string
	columns   []string
	where     []Condition
	orWhere   []Condition
	join      []JoinClause
	orderBy   []OrderClause
	groupBy   []string
	having    []Condition
	limit     int
	offset    int
	forUpdate bool
	params    []interface{}
	paramIdx  int
	logger    *slog.Logger
}

// QueryType represents the type of query
type QueryType string

const (
	QueryTypeSelect QueryType = "SELECT"
	QueryTypeInsert QueryType = "INSERT"
	QueryTypeUpdate QueryType = "UPDATE"
	QueryTypeDelete QueryType = "DELETE"
)

// Condition represents a WHERE condition
type Condition struct {
	Column    string
	Operator  string
	Value     interface{}
	Connector string // AND/OR
}

// JoinClause represents a JOIN clause
type JoinClause struct {
	Type     string // INNER, LEFT, RIGHT, FULL
	Table    string
	OnLeft   string
	OnRight  string
	OnOp     string
	Using    []string
}

// OrderClause represents an ORDER BY clause
type OrderClause struct {
	Column    string
	direction string // ASC, DESC
}

// SelectBuilder creates a new SELECT query
func (db *DB) Select(columns ...string) *QueryBuilder {
	return &QueryBuilder{
		db:        db,
		dialect:   db.dialect,
		queryType: QueryTypeSelect,
		columns:   columns,
		paramIdx:  1,
		logger:    db.logger,
	}
}

// From sets the table name
func (qb *QueryBuilder) From(table string) *QueryBuilder {
	qb.table = table
	return qb
}

// Table is an alias for From
func (qb *QueryBuilder) Table(table string) *QueryBuilder {
	return qb.From(table)
}

// Where adds a WHERE condition
func (qb *QueryBuilder) Where(column string, operator string, value interface{}) *QueryBuilder {
	qb.where = append(qb.where, Condition{
		Column:    column,
		Operator:  operator,
		Value:     value,
		Connector: "AND",
	})
	return qb
}

// OrWhere adds an OR WHERE condition
func (qb *QueryBuilder) OrWhere(column string, operator string, value interface{}) *QueryBuilder {
	qb.orWhere = append(qb.orWhere, Condition{
		Column:    column,
		Operator:  operator,
		Value:     value,
		Connector: "OR",
	})
	return qb
}

// WhereIn adds a WHERE IN condition
func (qb *QueryBuilder) WhereIn(column string, values ...interface{}) *QueryBuilder {
	placeholders := make([]string, len(values))
	for i := range values {
		placeholders[i] = qb.nextPlaceholder()
	}
	condition := fmt.Sprintf("%s IN (%s)", column, strings.Join(placeholders, ", "))
	qb.where = append(qb.where, Condition{
		Column:   condition,
		Operator: "",
		Value:    values,
	})
	qb.params = append(qb.params, values...)
	return qb
}

// WhereNotIn adds a WHERE NOT IN condition
func (qb *QueryBuilder) WhereNotIn(column string, values ...interface{}) *QueryBuilder {
	placeholders := make([]string, len(values))
	for i := range values {
		placeholders[i] = qb.nextPlaceholder()
	}
	condition := fmt.Sprintf("%s NOT IN (%s)", column, strings.Join(placeholders, ", "))
	qb.where = append(qb.where, Condition{
		Column:   condition,
		Operator: "",
		Value:    values,
	})
	qb.params = append(qb.params, values...)
	return qb
}

// WhereNull adds a WHERE column IS NULL condition
func (qb *QueryBuilder) WhereNull(column string) *QueryBuilder {
	qb.where = append(qb.where, Condition{
		Column:   column,
		Operator: "IS NULL",
		Value:    nil,
	})
	return qb
}

// WhereNotNull adds a WHERE column IS NOT NULL condition
func (qb *QueryBuilder) WhereNotNull(column string) *QueryBuilder {
	qb.where = append(qb.where, Condition{
		Column:   column,
		Operator: "IS NOT NULL",
		Value:    nil,
	})
	return qb
}

// WhereBetween adds a WHERE BETWEEN condition
func (qb *QueryBuilder) WhereBetween(column string, low, high interface{}) *QueryBuilder {
	qb.where = append(qb.where, Condition{
		Column:   column,
		Operator: fmt.Sprintf("BETWEEN %s AND %s", qb.nextPlaceholder(), qb.nextPlaceholder()),
		Value:    []interface{}{low, high},
	})
	qb.params = append(qb.params, low, high)
	return qb
}

// WhereRaw adds a raw WHERE clause
func (qb *QueryBuilder) WhereRaw(sql string, args ...interface{}) *QueryBuilder {
	qb.where = append(qb.where, Condition{
		Column:   sql,
		Operator: "",
		Value:    args,
	})
	qb.params = append(qb.params, args...)
	return qb
}

// Join adds a JOIN clause
func (qb *QueryBuilder) Join(table, onLeft, onRight string) *QueryBuilder {
	qb.join = append(qb.join, JoinClause{
		Type:    "INNER",
		Table:   table,
		OnLeft:  onLeft,
		OnRight: onRight,
		OnOp:    "=",
	})
	return qb
}

// LeftJoin adds a LEFT JOIN clause
func (qb *QueryBuilder) LeftJoin(table, onLeft, onRight string) *QueryBuilder {
	qb.join = append(qb.join, JoinClause{
		Type:    "LEFT",
		Table:   table,
		OnLeft:  onLeft,
		OnRight: onRight,
		OnOp:    "=",
	})
	return qb
}

// RightJoin adds a RIGHT JOIN clause
func (qb *QueryBuilder) RightJoin(table, onLeft, onRight string) *QueryBuilder {
	qb.join = append(qb.join, JoinClause{
		Type:    "RIGHT",
		Table:   table,
		OnLeft:  onLeft,
		OnRight: onRight,
		OnOp:    "=",
	})
	return qb
}

// FullJoin adds a FULL JOIN clause
func (qb *QueryBuilder) FullJoin(table, onLeft, onRight string) *QueryBuilder {
	qb.join = append(qb.join, JoinClause{
		Type:    "FULL",
		Table:   table,
		OnLeft:  onLeft,
		OnRight: onRight,
		OnOp:    "=",
	})
	return qb
}

// JoinOn adds a JOIN with custom ON condition
func (qb *QueryBuilder) JoinOn(joinType, table, onClause string) *QueryBuilder {
	qb.join = append(qb.join, JoinClause{
		Type:  joinType,
		Table: table,
		OnLeft: onClause,
	})
	return qb
}

// OrderBy adds an ORDER BY clause
func (qb *QueryBuilder) OrderBy(column string, direction ...string) *QueryBuilder {
	dir := "ASC"
	if len(direction) > 0 {
		dir = strings.ToUpper(direction[0])
	}
	qb.orderBy = append(qb.orderBy, OrderClause{
		Column:    column,
		direction: dir,
	})
	return qb
}

// OrderByDesc adds ORDER BY DESC
func (qb *QueryBuilder) OrderByDesc(column string) *QueryBuilder {
	return qb.OrderBy(column, "DESC")
}

// OrderByAsc adds ORDER BY ASC
func (qb *QueryBuilder) OrderByAsc(column string) *QueryBuilder {
	return qb.OrderBy(column, "ASC")
}

// GroupBy adds a GROUP BY clause
func (qb *QueryBuilder) GroupBy(columns ...string) *QueryBuilder {
	qb.groupBy = append(qb.groupBy, columns...)
	return qb
}

// Having adds a HAVING condition
func (qb *QueryBuilder) Having(column string, operator string, value interface{}) *QueryBuilder {
	qb.having = append(qb.having, Condition{
		Column:   column,
		Operator: operator,
		Value:    value,
	})
	return qb
}

// Limit sets the LIMIT clause
func (qb *QueryBuilder) Limit(limit int) *QueryBuilder {
	qb.limit = limit
	return qb
}

// Offset sets the OFFSET clause
func (qb *QueryBuilder) Offset(offset int) *QueryBuilder {
	qb.offset = offset
	return qb
}

// Page sets limit and offset for pagination
func (qb *QueryBuilder) Page(page, pageSize int) *QueryBuilder {
	if page < 1 {
		page = 1
	}
	qb.limit = pageSize
	qb.offset = (page - 1) * pageSize
	return qb
}

// ForUpdate adds FOR UPDATE lock
func (qb *QueryBuilder) ForUpdate() *QueryBuilder {
	qb.forUpdate = true
	return qb
}

// nextPlaceholder returns the next parameter placeholder
func (qb *QueryBuilder) nextPlaceholder() string {
	switch qb.dialect {
	case DialectPostgreSQL:
		placeholder := fmt.Sprintf("$%d", qb.paramIdx)
		qb.paramIdx++
		return placeholder
	case DialectMySQL:
		placeholder := "?"
		qb.paramIdx++
		return placeholder
	default:
		placeholder := "?"
		qb.paramIdx++
		return placeholder
	}
}

// buildSelect builds the SELECT query
func (qb *QueryBuilder) buildSelect() (string, []interface{}) {
	var sql strings.Builder
	var params []interface{}

	sql.WriteString("SELECT ")

	// Columns
	if len(qb.columns) == 0 {
		sql.WriteString("*")
	} else {
		sql.WriteString(strings.Join(qb.columns, ", "))
	}

	// Table
	sql.WriteString(" FROM ")
	sql.WriteString(qb.table)

	// Joins
	for _, j := range qb.join {
		sql.WriteString(fmt.Sprintf(" %s JOIN %s", j.Type, j.Table))
		if len(j.Using) > 0 {
			sql.WriteString(fmt.Sprintf(" USING (%s)", strings.Join(j.Using, ", ")))
		} else if j.OnLeft != "" {
			sql.WriteString(fmt.Sprintf(" ON %s %s %s", j.OnLeft, j.OnOp, j.OnRight))
		}
	}

	// WHERE
	qb.buildWhere(&sql, &params)

	// GROUP BY
	if len(qb.groupBy) > 0 {
		sql.WriteString(" GROUP BY ")
		sql.WriteString(strings.Join(qb.groupBy, ", "))
	}

	// HAVING
	if len(qb.having) > 0 {
		sql.WriteString(" HAVING ")
		for i, h := range qb.having {
			if i > 0 {
				sql.WriteString(" AND ")
			}
			sql.WriteString(fmt.Sprintf("%s %s %s", h.Column, h.Operator, qb.nextPlaceholder()))
			params = append(params, h.Value)
		}
	}

	// ORDER BY
	if len(qb.orderBy) > 0 {
		sql.WriteString(" ORDER BY ")
		clauses := make([]string, len(qb.orderBy))
		for i, o := range qb.orderBy {
			clauses[i] = fmt.Sprintf("%s %s", o.Column, o.direction)
		}
		sql.WriteString(strings.Join(clauses, ", "))
	}

	// LIMIT
	if qb.limit > 0 {
		sql.WriteString(fmt.Sprintf(" LIMIT %d", qb.limit))
	}

	// OFFSET
	if qb.offset > 0 {
		sql.WriteString(fmt.Sprintf(" OFFSET %d", qb.offset))
	}

	// FOR UPDATE
	if qb.forUpdate {
		sql.WriteString(" FOR UPDATE")
	}

	return sql.String(), params
}

// buildWhere builds the WHERE clause
func (qb *QueryBuilder) buildWhere(sql *strings.Builder, params *[]interface{}) {
	if len(qb.where) == 0 && len(qb.orWhere) == 0 {
		return
	}

	sql.WriteString(" WHERE ")

	conditions := qb.where

	for i, w := range conditions {
		if i > 0 {
			sql.WriteString(" AND ")
		}

		if w.Connector == "OR" {
			sql.WriteString(" OR ")
		}

		if w.Operator == "" {
			sql.WriteString(w.Column)
			if w.Value != nil {
				*params = append(*params, w.Value)
			}
		} else {
			*params = append(*params, w.Value)
			sql.WriteString(fmt.Sprintf("%s %s %s", w.Column, w.Operator, qb.nextPlaceholder()))
		}
	}

	for _, o := range qb.orWhere {
		sql.WriteString(fmt.Sprintf(" OR %s %s %s", o.Column, o.Operator, qb.nextPlaceholder()))
		*params = append(*params, o.Value)
	}
}

// ToSQL returns the built SQL query
func (qb *QueryBuilder) ToSQL() (string, []interface{}) {
	switch qb.queryType {
	case QueryTypeSelect:
		return qb.buildSelect()
	case QueryTypeInsert:
		return qb.buildInsert()
	case QueryTypeUpdate:
		return qb.buildUpdate()
	case QueryTypeDelete:
		return qb.buildDelete()
	}
	return "", nil
}

// SQL returns just the SQL string
func (qb *QueryBuilder) SQL() string {
	sql, _ := qb.ToSQL()
	return sql
}

// Params returns the parameters
func (qb *QueryBuilder) Params() []interface{} {
	_, params := qb.ToSQL()
	return params
}

// FindAll executes the query and returns all results
func (qb *QueryBuilder) FindAll(ctx context.Context) (*sql.Rows, error) {
	sql, params := qb.ToSQL()
	return qb.execute(ctx, sql, params)
}

// FindOne executes the query and returns a single result
func (qb *QueryBuilder) FindOne(ctx context.Context) *sql.Row {
	qb.limit = 1
	sql, params := qb.ToSQL()
	row := qb.executeRow(ctx, sql, params)
	return row
}

// Pluck executes the query and returns a single column
func (qb *QueryBuilder) Pluck(ctx context.Context, column string, dest interface{}) error {
	qb.columns = []string{column}
	sql, params := qb.ToSQL()
	row := qb.executeRow(ctx, sql, params)
	return row.Scan(dest)
}

// Count returns the count of matching rows
func (qb *QueryBuilder) Count(ctx context.Context) (int64, error) {
	originalColumns := qb.columns
	qb.columns = []string{"COUNT(*)"}

	qb2 := *qb
	qb2.columns = originalColumns

	sql, params := qb.ToSQL()
	row := qb.executeRow(ctx, sql, params)

	var count int64
	err := row.Scan(&count)
	return count, err
}

// Exists checks if any records exist
func (qb *QueryBuilder) Exists(ctx context.Context) (bool, error) {
	qb.columns = []string{"1"}
	qb.limit = 1
	sql, params := qb.ToSQL()

	row := qb.executeRow(ctx, sql, params)

	var exists int
	err := row.Scan(&exists)
	return exists > 0, err
}

// UpdateBuilder creates an UPDATE query
type UpdateBuilder struct {
	*QueryBuilder
	setClauses map[string]interface{}
}

// Update starts an UPDATE query
func (db *DB) Update(table string) *UpdateBuilder {
	return &UpdateBuilder{
		QueryBuilder: &QueryBuilder{
			db:        db,
			dialect:   db.dialect,
			queryType: QueryTypeUpdate,
			table:     table,
			paramIdx:  1,
			logger:    db.logger,
		},
		setClauses: make(map[string]interface{}),
	}
}

// Set adds a SET clause
func (ub *UpdateBuilder) Set(column string, value interface{}) *UpdateBuilder {
	ub.setClauses[column] = value
	return ub
}

// SetMap adds multiple SET clauses from a map
func (ub *UpdateBuilder) SetMap(values map[string]interface{}) *UpdateBuilder {
	for k, v := range values {
		ub.setClauses[k] = v
	}
	return ub
}

// buildUpdate builds the UPDATE query
func (ub *UpdateBuilder) buildUpdate() (string, []interface{}) {
	var sql strings.Builder
	var params []interface{}

	sql.WriteString(fmt.Sprintf("UPDATE %s SET ", ub.table))

	// SET clauses
	sets := make([]string, 0, len(ub.setClauses))
	for col, val := range ub.setClauses {
		sets = append(sets, fmt.Sprintf("%s = %s", col, ub.nextPlaceholder()))
		params = append(params, val)
	}
	sql.WriteString(strings.Join(sets, ", "))

	// WHERE
	ub.buildWhere(&sql, &params)

	return sql.String(), params
}

// Update executes the UPDATE query
func (ub *UpdateBuilder) Update(ctx context.Context) (int64, error) {
	sql, params := ub.ToSQL()
	result, err := ub.execute(ctx, sql, params)
	if err != nil {
		return 0, err
	}
	return result.RowsAffected()
}

// Incr increments a column value
func (ub *UpdateBuilder) Incr(column string, delta interface{}) *UpdateBuilder {
	ub.setClauses[column] = fmt.Sprintf("%s + %v", column, delta)
	return ub
}

// Decr decrements a column value
func (ub *UpdateBuilder) Decr(column string, delta interface{}) *UpdateBuilder {
	ub.setClauses[column] = fmt.Sprintf("%s - %v", column, delta)
	return ub
}

// InsertBuilder creates an INSERT query
type InsertBuilder struct {
	*QueryBuilder
	columns    []string
	values     [][]interface{}
	onConflict *OnConflict
	returning  []string
}

// OnConflict represents ON CONFLICT clause
type OnConflict struct {
	Columns   []string
	Constraint string
	DoUpdate  bool
	UpdateColumns []string
}

// Insert starts an INSERT query
func (db *DB) Insert(table string) *InsertBuilder {
	return &InsertBuilder{
		QueryBuilder: &QueryBuilder{
			db:        db,
			dialect:   db.dialect,
			queryType: QueryTypeInsert,
			table:     table,
			paramIdx:  1,
			logger:    db.logger,
		},
		columns: make([]string, 0),
		values:  make([][]interface{}, 0),
	}
}

// Columns sets the columns
func (ib *InsertBuilder) Columns(columns ...string) *InsertBuilder {
	ib.columns = columns
	return ib
}

// Values adds a row of values
func (ib *InsertBuilder) Values(values ...interface{}) *InsertBuilder {
	ib.values = append(ib.values, values)
	return ib
}

// ValuesMap adds values from a map
func (ib *InsertBuilder) ValuesMap(values map[string]interface{}) *InsertBuilder {
	if len(ib.columns) == 0 {
		ib.columns = make([]string, 0, len(values))
		for col := range values {
			ib.columns = append(ib.columns, col)
		}
	}

	vals := make([]interface{}, len(ib.columns))
	for i, col := range ib.columns {
		vals[i] = values[col]
	}
	ib.values = append(ib.values, vals)

	return ib
}

// OnConflict sets the ON CONFLICT clause
func (ib *InsertBuilder) OnConflict(columns ...string) *InsertBuilder {
	ib.onConflict = &OnConflict{
		Columns: columns,
	}
	return ib
}

// OnConflictConstraint sets the ON CONFLICT ON CONSTRAINT clause
func (ib *InsertBuilder) OnConflictConstraint(constraint string) *InsertBuilder {
	ib.onConflict = &OnConflict{
		Constraint: constraint,
	}
	return ib
}

// DoUpdate makes the conflict update existing row
func (ib *InsertBuilder) DoUpdate(columns ...string) *InsertBuilder {
	if ib.onConflict == nil {
		ib.onConflict = &OnConflict{}
	}
	ib.onConflict.DoUpdate = true
	ib.onConflict.UpdateColumns = columns
	return ib
}

// Returning adds RETURNING clause (PostgreSQL)
func (ib *InsertBuilder) Returning(columns ...string) *InsertBuilder {
	ib.returning = columns
	return ib
}

// buildInsert builds the INSERT query
func (ib *InsertBuilder) buildInsert() (string, []interface{}) {
	var sql strings.Builder
	var params []interface{}

	sql.WriteString("INSERT INTO ")
	sql.WriteString(ib.table)

	// Columns
	if len(ib.columns) > 0 {
		sql.WriteString(" (")
		sql.WriteString(strings.Join(ib.columns, ", "))
		sql.WriteString(")")
	}

	// VALUES
	sql.WriteString(" VALUES ")

	valuePlaceholders := make([]string, len(ib.columns))
	for i := range ib.columns {
		valuePlaceholders[i] = ib.nextPlaceholder()
	}

	valueStr := fmt.Sprintf("(%s)", strings.Join(valuePlaceholders, ", "))
	values := make([]string, len(ib.values))
	for i, row := range ib.values {
		values[i] = valueStr
		params = append(params, row...)
	}
	sql.WriteString(strings.Join(values, ", "))

	// ON CONFLICT
	if ib.onConflict != nil {
		sql.WriteString(" ON CONFLICT ")
		if len(ib.onConflict.Columns) > 0 {
			sql.WriteString("(")
			sql.WriteString(strings.Join(ib.onConflict.Columns, ", "))
			sql.WriteString(")")
		} else if ib.onConflict.Constraint != "" {
			sql.WriteString("ON CONSTRAINT ")
			sql.WriteString(ib.onConflict.Constraint)
		}

		if ib.onConflict.DoUpdate {
			sql.WriteString(" DO UPDATE SET ")
			if len(ib.onConflict.UpdateColumns) > 0 {
				sets := make([]string, len(ib.onConflict.UpdateColumns))
				for i, col := range ib.onConflict.UpdateColumns {
					sets[i] = fmt.Sprintf("%s = EXCLUDED.%s", col, col)
				}
				sql.WriteString(strings.Join(sets, ", "))
			} else {
				sets := make([]string, len(ib.columns))
				for i, col := range ib.columns {
					sets[i] = fmt.Sprintf("%s = EXCLUDED.%s", col, col)
				}
				sql.WriteString(strings.Join(sets, ", "))
			}
		} else {
			sql.WriteString(" DO NOTHING")
		}
	}

	// RETURNING
	if len(ib.returning) > 0 && ib.dialect == DialectPostgreSQL {
		sql.WriteString(" RETURNING ")
		sql.WriteString(strings.Join(ib.returning, ", "))
	}

	return sql.String(), params
}

// Insert executes the INSERT query
func (ib *InsertBuilder) Insert(ctx context.Context) (interface{}, error) {
	sql, params := ib.ToSQL()
	row := ib.executeRow(ctx, sql, params)

	if len(ib.returning) > 0 {
		var result interface{}
		err := row.Scan(&result)
		return result, err
	}

	result, err := ib.db.Exec(ctx, sql, params...)
	if err != nil {
		return nil, err
	}
	return result.LastInsertId()
}

// BatchInsert inserts multiple rows efficiently
func (ib *InsertBuilder) BatchInsert(ctx context.Context) (int64, error) {
	sql, params := ib.ToSQL()
	result, err := ib.db.Exec(ctx, sql, params...)
	if err != nil {
		return 0, err
	}
	return result.RowsAffected()
}

// DeleteBuilder creates a DELETE query
type DeleteBuilder struct {
	*QueryBuilder
	usingTables []string
}

// Delete starts a DELETE query
func (db *DB) Delete(table string) *DeleteBuilder {
	return &DeleteBuilder{
		QueryBuilder: &QueryBuilder{
			db:        db,
			dialect:   db.dialect,
			queryType: QueryTypeDelete,
			table:     table,
			paramIdx:  1,
			logger:    db.logger,
		},
	}
}

// buildDelete builds the DELETE query
func (db *DeleteBuilder) buildDelete() (string, []interface{}) {
	var sql strings.Builder
	var params []interface{}

	sql.WriteString("DELETE FROM ")
	sql.WriteString(db.table)

	// WHERE
	db.buildWhere(&sql, &params)

	return sql.String(), params
}

// Delete executes the DELETE query
func (db *DeleteBuilder) Delete(ctx context.Context) (int64, error) {
	sql, params := db.ToSQL()
	result, err := db.execute(ctx, sql, params)
	if err != nil {
		return 0, err
	}
	return result.RowsAffected()
}

// execute runs a query with the builder's database/transaction
func (qb *QueryBuilder) execute(ctx context.Context, sql string, params []interface{}) (*sql.Rows, error) {
	qb.logQuery(sql, params)

	if qb.tx != nil {
		return qb.tx.Query(sql, params...)
	}
	return qb.db.Query(ctx, sql, params...)
}

// executeRow runs a query that returns a single row
func (qb *QueryBuilder) executeRow(ctx context.Context, sql string, params []interface{}) *sql.Row {
	qb.logQuery(sql, params)

	if qb.tx != nil {
		return qb.tx.QueryRow(sql, params...)
	}
	return qb.db.QueryRow(ctx, sql, params...)
}

// logQuery logs the query
func (qb *QueryBuilder) logQuery(sql string, params []interface{}) {
	if qb.logger != nil {
		qb.logger.Debug("executing query",
			"sql", sql,
			"params", params,
		)
	}
}

// Subquery represents a subquery
type Subquery struct {
	Builder *QueryBuilder
	sql     string
}

// Subquery creates a subquery
func Subquery(builder *QueryBuilder) *Subquery {
	sql, _ := builder.ToSQL()
	return &Subquery{
		Builder: builder,
		sql:     fmt.Sprintf("(%s)", sql),
	}
}

// RawSQL represents a raw SQL expression
type RawSQL struct {
	SQL    string
	Params []interface{}
}

// Raw creates a raw SQL expression
func Raw(sql string, params ...interface{}) *RawSQL {
	return &RawSQL{
		SQL:    sql,
		Params: params,
	}
}

// Pagination holds pagination info
type Pagination struct {
	Page       int
	PageSize   int
	Total      int64
	TotalPages int
	PerPage    int
	Current    int
	HasNext    bool
	HasPrev    bool
}

// Paginate executes the query with pagination
func (qb *QueryBuilder) Paginate(ctx context.Context, page, pageSize int) (*Pagination, error) {
	// Get total count
	total, err := qb.Count(ctx)
	if err != nil {
		return nil, err
	}

	// Set pagination
	qb.Page(page, pageSize)

	totalPages := int(total) / pageSize
	if int(total)%pageSize > 0 {
		totalPages++
	}

	return &Pagination{
		Page:       page,
		PageSize:   pageSize,
		Total:      total,
		TotalPages: totalPages,
		PerPage:    pageSize,
		Current:    page,
		HasNext:    page < totalPages,
		HasPrev:    page > 1,
	}, nil
}

// TruncateBuilder creates a TRUNCATE query
type TruncateBuilder struct {
	db      *DB
	table   string
	restart bool
cascade bool
}

// Truncate starts a TRUNCATE query
func (db *DB) Truncate(table string) *TruncateBuilder {
	return &TruncateBuilder{
		db:      db,
		table:   table,
		restart: true,
	}
}

// RestartIdentity adds RESTART IDENTITY
func (tb *TruncateBuilder) RestartIdentity() *TruncateBuilder {
	tb.restart = true
	return tb
}

// Cascade adds CASCADE
func (tb *TruncateBuilder) Cascade() *TruncateBuilder {
	tb.cascade = true
	return tb
}

// Execute executes the TRUNCATE
func (tb *TruncateBuilder) Execute(ctx context.Context) error {
	sql := fmt.Sprintf("TRUNCATE TABLE %s", tb.table)
	if tb.restart {
		sql += " RESTART IDENTITY"
	}
	if tb.cascade {
		sql += " CASCADE"
	}
	_, err := tb.db.Exec(ctx, sql)
	return err
}

// Transaction executes a function within a transaction
func (db *DB) Transaction(ctx context.Context, fn func(*Tx) error) error {
	tx, err := db.Begin(ctx)
	if err != nil {
		return fmt.Errorf("failed to begin transaction: %w", err)
	}

	defer func() {
		if r := recover(); r != nil {
			tx.Rollback()
			panic(r)
		}
	}()

	if err := fn(tx); err != nil {
		if rbErr := tx.Rollback(); rbErr != nil {
			return fmt.Errorf("rollback failed: %w (original error: %v)", rbErr, err)
		}
		return err
	}

	if err := tx.Commit(); err != nil {
		return fmt.Errorf("commit failed: %w", err)
	}

	return nil
}

// NamedParams represents named parameters
type NamedParams map[string]interface{}

// GetParam returns a named parameter
func (np NamedParams) GetParam(name string) interface{} {
	return np[name]
}
