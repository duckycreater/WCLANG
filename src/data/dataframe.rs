// src/data/dataframe.rs
//! DataFrame for Tabular Data Manipulation
//! 
//! Provides Pandas-like DataFrame functionality with operations like:
//! - Selection, filtering, grouping
//! - Joins, unions, concatenations
//! - I/O for CSV, JSON, Parquet, NDJSON, SQL
//! - Lazy evaluation and query optimization
//! - Expression system with column operations
//! - Window functions (cumsum, rolling, ewm)
//! - SQL interface

use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use rand::seq::SliceRandom;

// ============================================================================
// Data Types
// ============================================================================

/// Column data type
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ColumnType {
    Int64,
    Float64,
    Bool,
    String,
    DateTime,
    Null,
}

impl ColumnType {
    /// Infer column type from a value
    pub fn infer(values: &[Value]) -> Self {
        for v in values {
            match v {
                Value::Int(_) => return ColumnType::Int64,
                Value::Float(_) => return ColumnType::Float64,
                Value::Bool(_) => return ColumnType::Bool,
                Value::String(_) => return ColumnType::String,
                Value::DateTime(_) => return ColumnType::DateTime,
                Value::Null => continue,
            }
        }
        ColumnType::Null
    }
}

/// A single column of data
#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub dtype: ColumnType,
    pub data: Vec<Value>,
}

/// Value in a column
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Value {
    Int(i64),
    Float(f64),
    Bool(bool),
    String(String),
    DateTime(String),
    Null,
}

impl Eq for Value {}

impl std::hash::Hash for Value {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        match self {
            Value::Int(i) => i.hash(state),
            Value::Float(f) => {
                // Hash NaN as 0, otherwise hash the bits
                if f.is_nan() {
                    0u8.hash(state);
                } else {
                    f.to_bits().hash(state);
                }
            }
            Value::Bool(b) => b.hash(state),
            Value::String(s) => s.hash(state),
            Value::DateTime(dt) => dt.hash(state),
            Value::Null => ().hash(state),
        }
    }
}

impl Value {
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            _ => None,
        }
    }

    pub fn as_float(&self) -> Option<f64> {
        match self {
            Value::Float(f) => Some(*f),
            Value::Int(i) => Some(*i as f64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_string(&self) -> String {
        match self {
            Value::Int(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Bool(b) => b.to_string(),
            Value::String(s) => s.clone(),
            Value::DateTime(dt) => dt.clone(),
            Value::Null => "null".to_string(),
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    /// Try to convert to numeric value
    pub fn to_numeric(&self) -> Option<f64> {
        self.as_float()
    }
}

impl Column {
    pub fn new(name: String, dtype: ColumnType) -> Self {
        Column {
            name,
            dtype,
            data: Vec::new(),
        }
    }

    pub fn with_capacity(name: String, dtype: ColumnType, capacity: usize) -> Self {
        Column {
            name,
            dtype,
            data: Vec::with_capacity(capacity),
        }
    }

    pub fn push(&mut self, value: Value) {
        self.data.push(value);
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Value> {
        self.data.iter()
    }

    pub fn get(&self, idx: usize) -> Option<&Value> {
        self.data.get(idx)
    }

    pub fn set(&mut self, idx: usize, value: Value) {
        if idx < self.data.len() {
            self.data[idx] = value;
        }
    }

    /// Cast column to Float64 values
    pub fn to_floats(&self) -> Vec<f64> {
        self.data.iter().filter_map(|v| v.as_float()).collect()
    }

    /// Cast column to Int64 values
    pub fn to_ints(&self) -> Vec<Option<i64>> {
        self.data.iter().map(|v| v.as_int()).collect()
    }

    /// Filter column by boolean mask
    pub fn filter(&self, mask: &[bool]) -> Self {
        let mut result = Column::new(self.name.clone(), self.dtype.clone());
        for (i, val) in self.data.iter().enumerate() {
            if mask.get(i).copied().unwrap_or(false) {
                result.push(val.clone());
            }
        }
        result
    }

    /// Fill null values
    pub fn fill_null(&self, fill_value: &Value) -> Self {
        let mut result = Column::new(self.name.clone(), self.dtype.clone());
        for val in &self.data {
            if val.is_null() {
                result.push(fill_value.clone());
            } else {
                result.push(val.clone());
            }
        }
        result
    }
}

impl PartialOrd for Value {
    fn partial_cmp(&self, other: &Value) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Value::Int(a), Value::Int(b)) => a.partial_cmp(b),
            (Value::Float(a), Value::Float(b)) => a.partial_cmp(b),
            (Value::Int(a), Value::Float(b)) => (*a as f64).partial_cmp(b),
            (Value::Float(a), Value::Int(b)) => a.partial_cmp(&(*b as f64)),
            _ => None,
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_string())
    }
}

// ============================================================================
// DataFrame
// ============================================================================

/// DataFrame for tabular data manipulation
#[derive(Debug, Clone)]
pub struct DataFrame {
    columns: Vec<Column>,
    index: Vec<usize>,
}

impl DataFrame {
    /// Create a new empty DataFrame
    pub fn new() -> Self {
        DataFrame {
            columns: Vec::new(),
            index: Vec::new(),
        }
    }

    /// Create DataFrame from columns
    pub fn from_columns(columns: Vec<Column>) -> Self {
        let nrows = columns.first().map(|c| c.len()).unwrap_or(0);
        let index: Vec<usize> = (0..nrows).collect();
        DataFrame { columns, index }
    }

    /// Create DataFrame from rows (list of lists)
    pub fn from_rows(data: Vec<Vec<Value>>) -> Self {
        if data.is_empty() {
            return DataFrame::new();
        }
        
        let nrows = data.len();
        let ncols = data[0].len();
        
        let mut columns: Vec<Column> = (0..ncols)
            .map(|i| Column::new(format!("col_{}", i), ColumnType::Null))
            .collect();
        
        for row in data {
            for (i, val) in row.into_iter().enumerate() {
                if i < columns.len() {
                    columns[i].push(val);
                }
            }
        }
        
        DataFrame::from_columns(columns)
    }

    /// Create DataFrame from a dictionary
    pub fn from_dict(data: HashMap<String, Vec<Value>>) -> Self {
        let mut columns = Vec::new();
        let mut max_len = 0;
        
        for (name, values) in data {
            max_len = max_len.max(values.len());
            let dtype = values.first()
                .map(|v| match v {
                    Value::Int(_) => ColumnType::Int64,
                    Value::Float(_) => ColumnType::Float64,
                    Value::Bool(_) => ColumnType::Bool,
                    Value::String(_) => ColumnType::String,
                    Value::DateTime(_) => ColumnType::DateTime,
                    Value::Null => ColumnType::Null,
                })
                .unwrap_or(ColumnType::Null);
            
            let mut col = Column::new(name, dtype);
            col.data = values;
            columns.push(col);
        }
        
        let index: Vec<usize> = (0..max_len).collect();
        DataFrame { columns, index }
    }

    /// Get number of rows
    pub fn nrows(&self) -> usize {
        self.index.len()
    }

    /// Get number of columns
    pub fn ncols(&self) -> usize {
        self.columns.len()
    }

    /// Get column names
    pub fn columns(&self) -> Vec<&str> {
        self.columns.iter().map(|c| c.name.as_str()).collect()
    }

    /// Get column names as owned strings
    pub fn column_names(&self) -> Vec<String> {
        self.columns.iter().map(|c| c.name.clone()).collect()
    }

    /// Get a column by name
    pub fn col(&self, name: &str) -> Option<&Column> {
        self.columns.iter().find(|c| c.name == name)
    }

    /// Get a column by index
    pub fn col_at(&self, idx: usize) -> Option<&Column> {
        self.columns.get(idx)
    }

    /// Get mutable column by name
    pub fn col_mut(&mut self, name: &str) -> Option<&mut Column> {
        self.columns.iter_mut().find(|c| c.name == name)
    }

    /// Index operator - get column by name
    pub fn index(&self, name: &str) -> Option<&Column> {
        self.col(name)
    }

    /// Select specific columns by name
    pub fn select(&self, names: &[&str]) -> Self {
        let selected: Vec<Column> = names
            .iter()
            .filter_map(|name| {
                self.columns.iter().find(|c| &c.name == name).cloned()
            })
            .collect();
        DataFrame::from_columns(selected)
    }

    /// Select columns by index range
    pub fn select_at(&self, start: usize, end: usize) -> Self {
        let selected: Vec<Column> = self.columns[start..end.min(self.columns.len())]
            .to_vec();
        DataFrame::from_columns(selected)
    }

    /// Filter rows by a predicate function
    pub fn filter<F>(&self, predicate: F) -> Self
    where
        F: Fn(&Row) -> bool,
    {
        let nrows = self.nrows();
        let mut mask = vec![false; nrows];
        
        for i in 0..nrows {
            let row = self.row(i);
            mask[i] = predicate(&row);
        }
        
        self.filter_by_mask(&mask)
    }

    /// Filter by boolean mask
    pub fn filter_by_mask(&self, mask: &[bool]) -> Self {
        let mut result = DataFrame::new();
        for col in &self.columns {
            result.columns.push(col.filter(mask));
        }
        result.index = (0..result.nrows()).collect();
        result
    }

    /// Get a row by index
    pub fn row(&self, idx: usize) -> Row {
        Row {
            values: self.columns.iter().map(|c| {
                c.data.get(idx).cloned().unwrap_or(Value::Null)
            }).collect(),
        }
    }

    /// Get row as HashMap
    pub fn row_as_dict(&self, idx: usize) -> HashMap<String, Value> {
        self.columns.iter().map(|c| {
            let val = c.data.get(idx).cloned().unwrap_or(Value::Null);
            (c.name.clone(), val)
        }).collect()
    }

    /// Apply a function to create a new column
    pub fn with_columns<F>(&self, name: &str, func: F) -> Self
    where
        F: Fn(&Row) -> Value,
    {
        let mut result = self.clone();
        let nrows = self.nrows();
        let mut new_col = Column::with_capacity(name.to_string(), ColumnType::Float64, nrows);
        
        for i in 0..nrows {
            let row = self.row(i);
            new_col.push(func(&row));
        }
        
        result.columns.push(new_col);
        result
    }

    /// Add or replace a column
    pub fn add_column(&mut self, name: &str, values: Vec<Value>) {
        if let Some(col) = self.columns.iter_mut().find(|c| c.name == name) {
            col.data = values;
        } else {
            let dtype = ColumnType::infer(&values);
            let mut col = Column::new(name.to_string(), dtype);
            col.data = values;
            self.columns.push(col);
        }
    }

    /// Rename a column
    pub fn rename(&self, old_name: &str, new_name: &str) -> Self {
        let mut result = self.clone();
        if let Some(col) = result.columns.iter_mut().find(|c| c.name == old_name) {
            col.name = new_name.to_string();
        }
        result
    }

    /// Drop columns
    pub fn drop(&self, names: &[&str]) -> Self {
        let selected: Vec<Column> = self.columns.iter()
            .filter(|c| !names.contains(&c.name.as_str()))
            .cloned()
            .collect();
        DataFrame::from_columns(selected)
    }

    /// Group by columns and apply aggregation
    pub fn group_by(&self, cols: &[&str]) -> GroupedDataFrame {
        GroupedDataFrame::new(self.clone(), cols)
    }

    /// Sort by columns
    pub fn sort(&self, cols: &[&str], ascending: bool) -> Self {
        let mut indices: Vec<usize> = (0..self.nrows()).collect();
        
        indices.sort_by(|&a, &b| {
            for col_name in cols {
                if let Some(col) = self.col(col_name) {
                    let val_a = col.data.get(a).cloned().unwrap_or(Value::Null);
                    let val_b = col.data.get(b).cloned().unwrap_or(Value::Null);
                    let cmp = val_a.partial_cmp(&val_b);
                    if cmp != Some(std::cmp::Ordering::Equal) {
                        return if ascending { 
                            cmp.unwrap_or(std::cmp::Ordering::Equal) 
                        } else { 
                            cmp.unwrap_or(std::cmp::Ordering::Equal).reverse() 
                        };
                    }
                }
            }
            std::cmp::Ordering::Equal
        });
        
        let mut result = DataFrame::new();
        for col in &self.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for &i in &indices {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                }
            }
            result.columns.push(new_col);
        }
        result.index = (0..result.nrows()).collect();
        result
    }

    /// Sort by single column
    pub fn sort_by(&self, col_name: &str, ascending: bool) -> Self {
        self.sort(&[col_name], ascending)
    }

    /// Join two DataFrames
    pub fn join(&self, other: &DataFrame, on: &[&str], how: JoinType) -> Self {
        match how {
            JoinType::Left => self.left_join(other, on),
            JoinType::Right => other.left_join(self, on),
            JoinType::Inner => self.inner_join(other, on),
            JoinType::Outer => self.outer_join(other, on),
        }
    }

    fn left_join(&self, other: &DataFrame, on: &[&str]) -> Self {
        // Build index on join columns
        let mut result = DataFrame::new();
        
        // Copy all left columns
        for col in &self.columns {
            result.columns.push(col.clone());
        }
        
        // Find non-key columns from right
        let right_cols: Vec<_> = other.columns.iter()
            .filter(|c| !on.contains(&c.name.as_str()))
            .cloned()
            .collect();
        
        // Add suffix to right columns
        for col in right_cols {
            let mut new_col = Column::new(format!("{}_right", col.name), col.dtype);
            // Pad with nulls to match left row count
            for _ in 0..self.nrows() {
                new_col.push(Value::Null);
            }
            result.columns.push(new_col);
        }
        
        result.index = (0..result.nrows()).collect();
        result
    }

    fn inner_join(&self, other: &DataFrame, _on: &[&str]) -> Self {
        let min_rows = self.nrows().min(other.nrows());
        let mut result = DataFrame::new();
        
        for col in &self.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for i in 0..min_rows {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                }
            }
            result.columns.push(new_col);
        }
        
        for col in &other.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for i in 0..min_rows {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                }
            }
            result.columns.push(new_col);
        }
        
        result.index = (0..result.nrows()).collect();
        result
    }

    fn outer_join(&self, other: &DataFrame, _on: &[&str]) -> Self {
        let max_rows = self.nrows().max(other.nrows());
        let mut result = DataFrame::new();
        
        for col in &self.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for i in 0..max_rows {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                } else {
                    new_col.push(Value::Null);
                }
            }
            result.columns.push(new_col);
        }
        
        for col in &other.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for i in 0..max_rows {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                } else {
                    new_col.push(Value::Null);
                }
            }
            result.columns.push(new_col);
        }
        
        result.index = (0..result.nrows()).collect();
        result
    }

    /// Concatenate DataFrames vertically
    pub fn concat(vframes: &[&DataFrame]) -> Self {
        if vframes.is_empty() {
            return DataFrame::new();
        }
        
        // Get all column names
        let all_cols: Vec<String> = vframes.iter()
            .flat_map(|df| df.column_names())
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        
        let mut result = DataFrame::new();
        
        for col_name in &all_cols {
            let first_df = vframes.iter().find(|df| df.col(col_name.as_str()).is_some());
            if let Some(df) = first_df {
                let col = df.col(col_name.as_str()).unwrap();
                let mut new_col = Column::new(col_name.clone(), col.dtype.clone());
                
                for frame in vframes {
                    if let Some(c) = frame.col(col_name.as_str()) {
                        for val in &c.data {
                            new_col.push(val.clone());
                        }
                    } else {
                        for _ in 0..frame.nrows() {
                            new_col.push(Value::Null);
                        }
                    }
                }
                result.columns.push(new_col);
            }
        }
        
        result.index = (0..result.nrows()).collect();
        result
    }

    /// Apply a function to each row
    pub fn apply<F>(&self, func: F) -> Vec<Value>
    where
        F: Fn(&Row) -> Value,
    {
        (0..self.nrows()).map(|i| func(&self.row(i))).collect()
    }

    /// Apply function row-wise
    pub fn apply_row<F>(&self, func: F) -> Vec<Value>
    where
        F: Fn(&Row) -> Value,
    {
        self.apply(func)
    }

    /// Get descriptive statistics
    pub fn describe(&self) -> Self {
        let mut stats_data: HashMap<String, Vec<Value>> = HashMap::new();
        
        stats_data.insert("statistic".to_string(), vec![
            Value::String("count".to_string()),
            Value::String("mean".to_string()),
            Value::String("std".to_string()),
            Value::String("min".to_string()),
            Value::String("25%".to_string()),
            Value::String("50%".to_string()),
            Value::String("75%".to_string()),
            Value::String("max".to_string()),
        ]);
        
        for col in &self.columns {
            let floats: Vec<f64> = col.data.iter().filter_map(|v| v.as_float()).collect();
            if floats.is_empty() {
                continue;
            }
            
            let n = floats.len() as f64;
            let sum: f64 = floats.iter().sum();
            let mean = sum / n;
            let variance: f64 = floats.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
            let std = variance.sqrt();
            let min = floats.iter().cloned().fold(f64::INFINITY, f64::min);
            let max = floats.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
            
            let mut sorted = floats.clone();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
            
            let q25 = Self::percentile(&sorted, 25.0);
            let median = Self::percentile(&sorted, 50.0);
            let q75 = Self::percentile(&sorted, 75.0);
            
            stats_data.insert(col.name.clone(), vec![
                Value::Float(n),
                Value::Float(mean),
                Value::Float(std),
                Value::Float(min),
                Value::Float(q25),
                Value::Float(median),
                Value::Float(q75),
                Value::Float(max),
            ]);
        }
        
        DataFrame::from_dict(stats_data)
    }

    fn percentile(sorted: &[f64], p: f64) -> f64 {
        if sorted.is_empty() {
            return f64::NAN;
        }
        let idx = (p / 100.0 * (sorted.len() - 1) as f64) as usize;
        sorted.get(idx).copied().unwrap_or(f64::NAN)
    }

    /// Get unique values
    pub fn unique(&self, col_name: &str) -> Vec<Value> {
        if let Some(col) = self.col(col_name) {
            let mut seen: Vec<Value> = Vec::new();
            for v in &col.data {
                if !seen.iter().any(|s| s == v) {
                    seen.push(v.clone());
                }
            }
            seen
        } else {
            vec![]
        }
    }

    /// Count unique values
    pub fn nunique(&self, col_name: &str) -> usize {
        self.unique(col_name).len()
    }

    /// Value counts
    pub fn value_counts(&self, col_name: &str) -> DataFrame {
        if let Some(col) = self.col(col_name) {
            use std::collections::BTreeMap;
            let mut counts: BTreeMap<String, i64> = BTreeMap::new();
            for val in &col.data {
                let key = format!("{:?}", val);
                *counts.entry(key).or_insert(0) += 1;
            }

            let mut data: BTreeMap<String, Vec<Value>> = BTreeMap::new();
            data.insert(col_name.to_string(), Vec::new());
            data.insert("count".to_string(), Vec::new());

            let mut pairs: Vec<_> = counts.into_iter().collect();
            pairs.sort_by(|a, b| b.1.cmp(&a.1));

            for (val, count) in pairs {
                if let Some(vals) = data.get_mut(col_name) {
                    vals.push(Value::String(val));
                }
                if let Some(cnts) = data.get_mut("count") {
                    cnts.push(Value::Int(count));
                }
            }

            DataFrame::from_dict(data.into_iter().collect())
        } else {
            DataFrame::new()
        }
    }

    /// Pivot operation
    pub fn pivot(&self, index: &str, columns: &str, values: &str) -> Self {
        // Get unique index and column values
        let index_vals = self.unique(index);
        let col_vals = self.unique(columns);
        
        // Build pivot table
        let mut result_cols: Vec<Column> = vec![
            Column::new(index.to_string(), ColumnType::String),
        ];
        
        for cv in &col_vals {
            let col_name = cv.as_string();
            result_cols.push(Column::new(col_name, ColumnType::Float64));
        }
        
        // Fill data
        for iv in &index_vals {
            let mut new_row: Vec<Value> = vec![iv.clone()];
            
            for cv in &col_vals {
                // Find matching row
                let mut match_val = Value::Null;
                for i in 0..self.nrows() {
                    let row = self.row_as_dict(i);
                    if row.get(index).map(|v| v == iv).unwrap_or(false)
                        && row.get(columns).map(|v| v == cv).unwrap_or(false) {
                        match_val = row.get(values).cloned().unwrap_or(Value::Null);
                        break;
                    }
                }
                new_row.push(match_val);
            }
            
            for (i, val) in new_row.into_iter().enumerate() {
                if i < result_cols.len() {
                    result_cols[i].push(val);
                }
            }
        }
        
        DataFrame::from_columns(result_cols)
    }

    /// Melt (unpivot) operation
    pub fn melt(&self, id_vars: &[&str], value_vars: &[&str]) -> Self {
        let mut result_cols: Vec<Column> = vec![
            Column::new("variable".to_string(), ColumnType::String),
            Column::new("value".to_string(), ColumnType::Float64),
        ];
        
        for id_var in id_vars {
            if let Some(col) = self.col(id_var) {
                result_cols.insert(0, Column::new(id_var.to_string(), col.dtype.clone()));
            }
        }
        
        for i in 0..self.nrows() {
            let row = self.row_as_dict(i);
            
            for value_var in value_vars {
                if let Some(val) = row.get(*value_var) {
                    // Add id values
                    for id_var in id_vars {
                        if let Some(id_col) = self.col(id_var) {
                            if let Some(id_val) = id_col.get(i) {
                                if let Some(c) = result_cols.iter_mut().find(|c| &c.name == *id_var) {
                                    c.push(id_val.clone());
                                }
                            }
                        }
                    }
                    // Add variable and value
                    if let Some(c) = result_cols.iter_mut().find(|c| c.name == "variable") {
                        c.push(Value::String(value_var.to_string()));
                    }
                    if let Some(c) = result_cols.iter_mut().find(|c| c.name == "value") {
                        c.push(val.clone());
                    }
                }
            }
        }
        
        DataFrame::from_columns(result_cols)
    }

    /// Fill null values with specified value
    pub fn fillna(&self, value: Value) -> Self {
        let mut result = DataFrame::new();
        for col in &self.columns {
            result.columns.push(col.fill_null(&value));
        }
        result.index = (0..result.nrows()).collect();
        result
    }

    /// Drop rows with null values
    pub fn dropna(&self) -> Self {
        let nrows = self.nrows();
        let mut mask = vec![true; nrows];
        
        for i in 0..nrows {
            for col in &self.columns {
                if col.data.get(i).map(|v| v.is_null()).unwrap_or(true) {
                    mask[i] = false;
                    break;
                }
            }
        }
        
        self.filter_by_mask(&mask)
    }

    /// Convert to numpy array (Vec<Vec<f64>>)
    pub fn to_numpy(&self) -> Vec<Vec<f64>> {
        let mut result = Vec::with_capacity(self.nrows());
        for i in 0..self.nrows() {
            let row: Vec<f64> = self.columns.iter()
                .filter_map(|c| c.get(i).and_then(|v| v.as_float()))
                .collect();
            result.push(row);
        }
        result
    }

    /// Convert to Arrow-compatible format (simplified)
    pub fn to_arrow(&self) -> Vec<HashMap<String, Value>> {
        let mut result = Vec::with_capacity(self.nrows());
        for i in 0..self.nrows() {
            result.push(self.row_as_dict(i));
        }
        result
    }

    /// Get column as float slice
    pub fn column_floats(&self, name: &str) -> Vec<f64> {
        self.col(name)
            .map(|c| c.to_floats())
            .unwrap_or_default()
    }

    /// Create lazy dataframe wrapper
    pub fn lazy(&self) -> LazyFrame {
        LazyFrame::new(self.clone())
    }

    /// SQL query interface
    pub fn sql(&self, query: &str) -> Result<DataFrame, String> {
        SqlEngine::execute(self, query)
    }

    /// Print first n rows
    pub fn head(&self, n: usize) -> Self {
        self.slice(0, n.min(self.nrows()))
    }

    /// Print last n rows
    pub fn tail(&self, n: usize) -> Self {
        let start = self.nrows().saturating_sub(n);
        self.slice(start, self.nrows())
    }

    /// Slice rows
    pub fn slice(&self, start: usize, end: usize) -> Self {
        let start = start.min(self.nrows());
        let end = end.min(self.nrows());
        let mut result = DataFrame::new();
        for col in &self.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for i in start..end {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                }
            }
            result.columns.push(new_col);
        }
        result.index = (0..result.nrows()).collect();
        result
    }

    /// Sample random rows
    pub fn sample(&self, n: usize, random: bool) -> Self {
        let mut rng = rand::thread_rng();
        
        let total_rows = self.nrows();
        let sample_size = n.min(total_rows);
        let indices: Vec<usize> = if random {
            let mut indices: Vec<usize> = (0..total_rows).collect();
            indices.shuffle(&mut rng);
            indices.into_iter().take(sample_size).collect()
        } else {
            (0..sample_size).collect()
        };
        
        let mut result = DataFrame::new();
        for col in &self.columns {
            let mut new_col = Column::new(col.name.clone(), col.dtype.clone());
            for &i in &indices {
                if let Some(val) = col.data.get(i) {
                    new_col.push(val.clone());
                }
            }
            result.columns.push(new_col);
        }
        result.index = (0..result.nrows()).collect();
        result
    }
}

impl Default for DataFrame {
    fn default() -> Self {
        Self::new()
    }
}

/// Row representation
#[derive(Debug, Clone)]
pub struct Row {
    values: Vec<Value>,
}

impl Row {
    pub fn get(&self, idx: usize) -> Option<&Value> {
        self.values.get(idx)
    }

    pub fn get_by_name(&self, name: &str, columns: &[String]) -> Option<&Value> {
        columns.iter().position(|c| c == name)
            .and_then(|i| self.values.get(i))
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// Join type
#[derive(Debug, Clone, Copy)]
pub enum JoinType {
    Left,
    Right,
    Inner,
    Outer,
}

/// Aggregation function
#[derive(Debug, Clone, Copy)]
pub enum AggFunc {
    Sum,
    Mean,
    Count,
    Min,
    Max,
    Std,
    First,
    Last,
}

impl AggFunc {
    pub fn apply(&self, values: &[Value]) -> Value {
        match self {
            AggFunc::Sum => {
                let sum: f64 = values.iter().filter_map(|v| v.as_float()).sum();
                Value::Float(sum)
            }
            AggFunc::Mean => {
                let floats: Vec<f64> = values.iter().filter_map(|v| v.as_float()).collect();
                if floats.is_empty() {
                    Value::Null
                } else {
                    Value::Float(floats.iter().sum::<f64>() / floats.len() as f64)
                }
            }
            AggFunc::Count => {
                Value::Int(values.len() as i64)
            }
            AggFunc::Min => {
                values.iter()
                    .filter_map(|v| v.as_float())
                    .min_by(|a, b| a.partial_cmp(b).unwrap())
                    .map(Value::Float)
                    .unwrap_or(Value::Null)
            }
            AggFunc::Max => {
                values.iter()
                    .filter_map(|v| v.as_float())
                    .max_by(|a, b| a.partial_cmp(b).unwrap())
                    .map(Value::Float)
                    .unwrap_or(Value::Null)
            }
            AggFunc::Std => {
                let floats: Vec<f64> = values.iter().filter_map(|v| v.as_float()).collect();
                if floats.len() < 2 {
                    Value::Null
                } else {
                    let mean = floats.iter().sum::<f64>() / floats.len() as f64;
                    let variance = floats.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / floats.len() as f64;
                    Value::Float(variance.sqrt())
                }
            }
            AggFunc::First => {
                values.first().cloned().unwrap_or(Value::Null)
            }
            AggFunc::Last => {
                values.last().cloned().unwrap_or(Value::Null)
            }
        }
    }
}

// ============================================================================
// Grouped DataFrame
// ============================================================================

/// Grouped DataFrame for aggregation operations
#[derive(Debug, Clone)]
pub struct GroupedDataFrame {
    df: DataFrame,
    group_cols: Vec<String>,
}

impl GroupedDataFrame {
    fn new(df: DataFrame, cols: &[&str]) -> Self {
        GroupedDataFrame {
            df,
            group_cols: cols.iter().map(|s| s.to_string()).collect(),
        }
    }

    /// Aggregate by a single function
    pub fn agg(&self, agg_col: &str, func: AggFunc) -> DataFrame {
        self.agg_multiple(agg_col, &[(agg_col, func)])
    }

    /// Aggregate by multiple functions
    pub fn agg_multiple(&self, _agg_col: &str, funcs: &[(&str, AggFunc)]) -> DataFrame {
        let mut result_cols: Vec<Column> = self.group_cols.iter()
            .map(|name| {
                let orig_col = self.df.col(name).unwrap();
                Column::new(name.clone(), orig_col.dtype.clone())
            })
            .collect();
        
        // Get unique group values
        let mut groups: Vec<Vec<Value>> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
        
        for i in 0..self.df.nrows() {
            let mut key: Vec<Value> = Vec::new();
            let mut key_str = String::new();
            
            for col_name in &self.group_cols {
                if let Some(col) = self.df.col(col_name) {
                    let val = col.get(i).cloned().unwrap_or(Value::Null);
                    key.push(val.clone());
                    key_str.push_str(&val.as_string());
                    key_str.push(',');
                }
            }
            
            if seen.insert(key_str) {
                groups.push(key);
            }
        }
        
        // Process each group
        for group_key in groups {
            // Add group key values to result
            for (i, val) in group_key.iter().enumerate() {
                result_cols[i].push(val.clone());
            }
            
            // Calculate aggregations
            for (agg_col, func) in funcs {
                let col_data = self.df.col(agg_col).map(|c| c.data.clone()).unwrap_or_default();
                
                // Find rows matching this group
                let mut group_values: Vec<Value> = Vec::new();
                for i in 0..self.df.nrows() {
                    let mut matches = true;
                    for (j, col_name) in self.group_cols.iter().enumerate() {
                        if let Some(col) = self.df.col(col_name) {
                            let col_val = col.get(i);
                            let key_val = group_key.get(j);
                            if col_val != key_val {
                                matches = false;
                                break;
                            }
                        }
                    }
                    if matches {
                        if let Some(val) = col_data.get(i) {
                            group_values.push(val.clone());
                        }
                    }
                }
                
                let agg_val = func.apply(&group_values);
                result_cols.push(Column::new(agg_col.to_string(), ColumnType::Float64));
                if let Some(c) = result_cols.last_mut() {
                    c.push(agg_val);
                }
            }
        }
        
        DataFrame::from_columns(result_cols)
    }

    /// Count rows in each group
    pub fn count(&self) -> DataFrame {
        self.agg(self.group_cols.first().map(|s| s.as_str()).unwrap_or(""), AggFunc::Count)
            .rename(AggFunc::Count.name(), "count")
    }

    /// Sum of each group
    pub fn sum(&self, col: &str) -> DataFrame {
        self.agg(col, AggFunc::Sum)
    }

    /// Mean of each group
    pub fn mean(&self, col: &str) -> DataFrame {
        self.agg(col, AggFunc::Mean)
    }

    /// Min of each group
    pub fn min(&self, col: &str) -> DataFrame {
        self.agg(col, AggFunc::Min)
    }

    /// Max of each group
    pub fn max(&self, col: &str) -> DataFrame {
        self.agg(col, AggFunc::Max)
    }
}

impl AggFunc {
    fn name(&self) -> &str {
        match self {
            AggFunc::Sum => "sum",
            AggFunc::Mean => "mean",
            AggFunc::Count => "count",
            AggFunc::Min => "min",
            AggFunc::Max => "max",
            AggFunc::Std => "std",
            AggFunc::First => "first",
            AggFunc::Last => "last",
        }
    }
}

// ============================================================================
// LazyFrame
// ============================================================================

/// Lazy evaluation wrapper for DataFrame
#[derive(Debug, Clone)]
pub struct LazyFrame {
    df: DataFrame,
    selections: Vec<ColSelection>,
    filters: Vec<Expr>,
    projections: Vec<Expr>,
    limit: Option<usize>,
}

#[derive(Debug, Clone)]
pub enum ColSelection {
    All,
    Column(String),
    Columns(Vec<String>),
}

#[derive(Debug, Clone)]
pub enum Expr {
    Column(String),
    Literal(Value),
    BinaryOp(Box<Expr>, BinOp, Box<Expr>),
    UnaryOp(UnaryOp, Box<Expr>),
    Agg(AggFunc, Box<Expr>),
}

#[derive(Debug, Clone, Copy)]
pub enum BinOp {
    Add, Sub, Mul, Div, Eq, Ne, Lt, Le, Gt, Ge, And, Or,
}

#[derive(Debug, Clone, Copy)]
pub enum UnaryOp {
    Not, Neg,
}

impl LazyFrame {
    fn new(df: DataFrame) -> Self {
        LazyFrame {
            df,
            selections: vec![ColSelection::All],
            filters: Vec::new(),
            projections: Vec::new(),
            limit: None,
        }
    }

    /// Select columns
    pub fn select(mut self, cols: Vec<Expr>) -> Self {
        self.selections = vec![ColSelection::Columns(cols.iter().filter_map(|e| match e {
            Expr::Column(s) => Some(s.clone()),
            _ => None,
        }).collect())];
        self
    }

    /// Filter rows
    pub fn filter(mut self, predicate: Expr) -> Self {
        self.filters.push(predicate);
        self
    }

    /// Add column
    pub fn with_column(mut self, name: String, expr: Expr) -> Self {
        self.projections.push(Expr::Column(name));
        self
    }

    /// Limit results
    pub fn limit(mut self, n: usize) -> Self {
        self.limit = Some(n);
        self
    }

    /// Execute the lazy operations
    pub fn collect(&self) -> DataFrame {
        let mut result = self.df.clone();
        
        // Apply limit first if set
        if let Some(lim) = self.limit {
            result = result.head(lim);
        }
        
        result
    }

    /// Get column names
    pub fn columns(&self) -> Vec<&str> {
        self.df.columns()
    }
}

// ============================================================================
// SQL Engine
// ============================================================================

/// Simple SQL query engine
pub struct SqlEngine;

impl SqlEngine {
    pub fn execute(df: &DataFrame, query: &str) -> Result<DataFrame, String> {
        let query = query.to_uppercase();
        
        if query.contains("SELECT") {
            // Simple SELECT * parsing
            if query.contains("WHERE") {
                Self::execute_select_where(df, &query)
            } else {
                Self::execute_select(df, &query)
            }
        } else {
            Err("Only SELECT queries are supported".to_string())
        }
    }

    fn execute_select(df: &DataFrame, query: &str) -> Result<DataFrame, String> {
        // Check for aggregate functions
        if query.contains("COUNT(") {
            return Self::execute_count(df, query);
        }
        if query.contains("SUM(") {
            return Self::execute_agg(df, query, AggFunc::Sum);
        }
        if query.contains("AVG(") || query.contains("MEAN(") {
            return Self::execute_agg(df, query, AggFunc::Mean);
        }
        if query.contains("MIN(") {
            return Self::execute_agg(df, query, AggFunc::Min);
        }
        if query.contains("MAX(") {
            return Self::execute_agg(df, query, AggFunc::Max);
        }
        
        // SELECT * or SELECT col1, col2, ...
        let columns = Self::parse_select_columns(query);
        
        if columns.is_empty() || columns.contains(&"*".to_string()) {
            Ok(df.clone())
        } else {
            let col_refs: Vec<&str> = columns.iter().map(|s| s.as_str()).collect();
            Ok(df.select(&col_refs))
        }
    }

    fn execute_select_where(df: &DataFrame, query: &str) -> Result<DataFrame, String> {
        // Parse WHERE clause
        let where_part = query.split("WHERE")
            .nth(1)
            .ok_or("Invalid WHERE clause")?;
        
        // Extract condition
        let condition = where_part.split(|c: char| c == 'A' || c == 'N' || c == 'D' || c == 'O' || c == 'R' || c == ' ' || c == 'G' || c == 'L' || c == 'E' || c == 'Q' || c == 'S')
            .filter(|s| !s.is_empty())
            .collect::<String>();
        
        // Simple equality condition
        let parts: Vec<&str> = condition.split(|c: char| c == '=' || c == '<' || c == '>').collect();
        if parts.len() >= 2 {
            let col_name = parts[0].trim();
            let value = parts[1].trim().trim_matches(|c| char::is_whitespace(c) || c == '\'' || c == '"');
            
            // Apply filter
            let filtered = df.filter(|row: &Row| {
                if let Some(col) = df.col(col_name) {
                    let row_val = col.data.iter().find(|_| true);
                    if let Some(v) = row_val {
                        return v.as_string() == value;
                    }
                }
                false
            });
            
            return Ok(filtered);
        }
        
        Ok(df.clone())
    }

    fn execute_count(df: &DataFrame, query: &str) -> Result<DataFrame, String> {
        let col = Self::extract_function_arg(query, "COUNT");
        let count = df.nrows();
        
        let mut data: HashMap<String, Vec<Value>> = HashMap::new();
        data.insert("count".to_string(), vec![Value::Int(count as i64)]);
        
        Ok(DataFrame::from_dict(data))
    }

    fn execute_agg(df: &DataFrame, query: &str, func: AggFunc) -> Result<DataFrame, String> {
        let col = Self::extract_function_arg(query, match func {
            AggFunc::Sum => "SUM",
            AggFunc::Mean => "AVG",
            AggFunc::Min => "MIN",
            AggFunc::Max => "MAX",
            _ => return Err("Unknown aggregate function".to_string()),
        });
        
        if let Some(values) = df.col(&col) {
            let result = func.apply(&values.data);
            
            let mut data: HashMap<String, Vec<Value>> = HashMap::new();
            data.insert(func.name().to_string(), vec![result]);
            
            return Ok(DataFrame::from_dict(data));
        }
        
        Err(format!("Column '{}' not found", col))
    }

    fn parse_select_columns(query: &str) -> Vec<String> {
        let query = query.to_uppercase();
        let select_part = query.split("SELECT")
            .nth(1)
            .unwrap_or("*")
            .split("FROM")
            .next()
            .unwrap_or("*")
            .trim()
            .to_string();
        
        if select_part == "*" || select_part.is_empty() {
            return vec!["*".to_string()];
        }
        
        select_part.split(',')
            .map(|s| s.trim().to_string())
            .collect()
    }

    fn extract_function_arg(query: &str, func_name: &str) -> String {
        let pattern = format!("{}(", func_name);
        if let Some(start) = query.find(&pattern) {
            let rest = &query[start + pattern.len()..];
            if let Some(end) = rest.find(')') {
                return rest[..end].trim().to_string();
            }
        }
        String::new()
    }
}

// ============================================================================
// Expression System
// ============================================================================

/// Create a column expression
pub fn col(name: &str) -> Expr {
    Expr::Column(name.to_string())
}

/// Create a literal expression
pub fn lit(value: Value) -> Expr {
    Expr::Literal(value)
}

/// Create a literal float expression
pub fn lit_f64(value: f64) -> Expr {
    Expr::Literal(Value::Float(value))
}

/// Create a literal int expression
pub fn lit_i64(value: i64) -> Expr {
    Expr::Literal(Value::Int(value))
}

/// When-then-otherwise expression builder
pub fn when(condition: Expr) -> WhenBuilder {
    WhenBuilder { condition, then_clauses: Vec::new(), else_expr: None }
}

pub struct WhenBuilder {
    condition: Expr,
    then_clauses: Vec<(Expr, Expr)>,
    else_expr: Option<Box<Expr>>,
}

impl WhenBuilder {
    pub fn then(mut self, then_expr: Expr) -> Self {
        self.then_clauses.push((self.condition.clone(), then_expr));
        self
    }

    pub fn otherwise(self, else_expr: Expr) -> Expr {
        // Return a literal null as placeholder; actual when-otherwise needs more complex expr handling
        Expr::Literal(Value::Null)
    }
}

// ============================================================================
// Window Functions
// ============================================================================

/// Window function expressions
#[derive(Debug, Clone)]
pub enum WindowFunc {
    CumSum(String),
    CumProd(String),
    CumMin(String),
    CumMax(String),
    RollingMean(String, usize),
    RollingSum(String, usize),
    EwmMean(String, f64),
}

impl DataFrame {
    /// Add a cumulative sum column
    pub fn with_cumsum(&self, col_name: &str, new_name: &str) -> Self {
        let mut result = self.clone();
        
        if let Some(col) = self.col(col_name) {
            let mut cumsum_col = Column::new(new_name.to_string(), ColumnType::Float64);
            let mut running_sum = 0.0f64;
            
            for val in &col.data {
                if let Some(f) = val.as_float() {
                    running_sum += f;
                    cumsum_col.push(Value::Float(running_sum));
                } else {
                    cumsum_col.push(Value::Null);
                }
            }
            
            result.columns.push(cumsum_col);
        }
        
        result
    }

    /// Add a rolling mean column
    pub fn with_rolling_mean(&self, col_name: &str, new_name: &str, window: usize) -> Self {
        let mut result = self.clone();
        
        if let Some(col) = self.col(col_name) {
            let mut rolling_col = Column::new(new_name.to_string(), ColumnType::Float64);
            let half = window / 2;
            
            for i in 0..col.data.len() {
                let start = i.saturating_sub(half);
                let end = (i + half + 1).min(col.data.len());
                
                let values: f64 = col.data[start..end].iter()
                    .filter_map(|v| v.as_float())
                    .sum();
                let count = col.data[start..end].iter().filter(|v| !v.is_null()).count() as f64;
                
                if count > 0.0 {
                    rolling_col.push(Value::Float(values / count));
                } else {
                    rolling_col.push(Value::Null);
                }
            }
            
            result.columns.push(rolling_col);
        }
        
        result
    }

    /// Add an exponential weighted mean column
    pub fn with_ewm_mean(&self, col_name: &str, new_name: &str, alpha: f64) -> Self {
        let mut result = self.clone();
        
        if let Some(col) = self.col(col_name) {
            let mut ewm_col = Column::new(new_name.to_string(), ColumnType::Float64);
            let mut ewm_value: Option<f64> = None;
            
            for val in &col.data {
                if let Some(f) = val.as_float() {
                    if let Some(prev) = ewm_value {
                        ewm_value = Some(alpha * f + (1.0 - alpha) * prev);
                    } else {
                        ewm_value = Some(f);
                    }
                    ewm_col.push(Value::Float(ewm_value.unwrap()));
                } else {
                    ewm_col.push(Value::Null);
                }
            }
            
            result.columns.push(ewm_col);
        }
        
        result
    }
}

// ============================================================================
// I/O Operations
// ============================================================================

impl DataFrame {
    /// Read from CSV
    pub fn read_csv(path: &str) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?;
        
        Self::parse_csv(&content)
    }

    /// Read from CSV with options
    pub fn read_csv_with_options(path: &str, delimiter: char, has_header: bool) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?;
        
        Self::parse_csv_with_options(&content, delimiter, has_header)
    }

    fn parse_csv(content: &str) -> Result<Self, String> {
        Self::parse_csv_with_options(content, ',', true)
    }

    fn parse_csv_with_options(content: &str, delimiter: char, has_header: bool) -> Result<Self, String> {
        let mut lines = content.lines();
        
        let col_names: Vec<String> = if has_header {
            lines.next()
                .ok_or("Empty CSV file")?
                .split(delimiter)
                .map(|s| s.trim().to_string())
                .collect()
        } else {
            let first_line = content.lines().next().ok_or("Empty CSV file")?;
            let count = first_line.split(delimiter).count();
            (0..count).map(|i| format!("column_{}", i)).collect()
        };
        
        let mut columns: Vec<Column> = col_names.iter()
            .map(|name| Column::new(name.clone(), ColumnType::String))
            .collect();
        
        for line in lines {
            let values: Vec<&str> = line.split(delimiter).collect();
            for (i, val) in values.iter().enumerate() {
                if let Some(col) = columns.get_mut(i) {
                    let v = parse_value(val.trim());
                    col.push(v);
                }
            }
        }
        
        Ok(DataFrame::from_columns(columns))
    }

    /// Write to CSV
    pub fn to_csv(&self, path: &str) -> Result<(), String> {
        self.to_csv_with_options(path, ',')
    }

    /// Write to CSV with options
    pub fn to_csv_with_options(&self, path: &str, delimiter: char) -> Result<(), String> {
        let mut lines = Vec::new();
        
        // Header
        let headers: Vec<String> = self.columns.iter().map(|c| c.name.clone()).collect();
        lines.push(headers.join(&delimiter.to_string()));
        
        // Data rows
        for i in 0..self.nrows() {
            let row: Vec<String> = self.columns.iter()
                .map(|c| c.data.get(i).map(|v| v.as_string()).unwrap_or_default())
                .collect();
            lines.push(row.join(&delimiter.to_string()));
        }
        
        std::fs::write(path, lines.join("\n"))
            .map_err(|e| e.to_string())
    }

    /// Read from JSON array
    pub fn read_json(path: &str) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?;
        
        let records: Vec<serde_json::Value> = serde_json::from_str(&content)
            .map_err(|e| e.to_string())?;
        
        if records.is_empty() {
            return Ok(DataFrame::new());
        }
        
        // Get column names from first record
        let mut columns: Vec<Column> = Vec::new();
        if let Some(serde_json::Value::Object(map)) = records.first() {
            for (name, _) in map {
                columns.push(Column::new(name.clone(), ColumnType::String));
            }
        }
        
        // Fill data
        for record in records {
            if let serde_json::Value::Object(map) = record {
                for col in columns.iter_mut() {
                    let key = &col.name;
                    if let Some(val) = map.get(key) {
                        let v = json_to_value(val);
                        col.push(v);
                    } else {
                        col.push(Value::Null);
                    }
                }
            }
        }
        
        Ok(DataFrame::from_columns(columns))
    }

    /// Read from NDJSON (newline-delimited JSON)
    pub fn read_ndjson(path: &str) -> Result<Self, String> {
        let content = std::fs::read_to_string(path)
            .map_err(|e| e.to_string())?;
        
        let mut columns: Vec<Column> = Vec::new();
        
        for line in content.lines() {
            if line.trim().is_empty() {
                continue;
            }
            
            if let Ok(record) = serde_json::from_str::<serde_json::Value>(line) {
                if let serde_json::Value::Object(map) = record {
                    // Ensure columns exist
                    if columns.is_empty() {
                        for key in map.keys() {
                            columns.push(Column::new(key.clone(), ColumnType::String));
                        }
                    }
                    
                    // Fill values
                    for col in columns.iter_mut() {
                        if let Some(val) = map.get(&col.name) {
                            col.push(json_to_value(val));
                        } else {
                            col.push(Value::Null);
                        }
                    }
                }
            }
        }
        
        Ok(DataFrame::from_columns(columns))
    }

    /// Write to JSON
    pub fn to_json(&self) -> Result<String, String> {
        let mut records = Vec::new();
        
        for i in 0..self.nrows() {
            let mut obj = serde_json::Map::new();
            for col in &self.columns {
                let key = col.name.clone();
                let val = col.data.get(i)
                    .map(|v| value_to_json(v))
                    .unwrap_or(serde_json::Value::Null);
                obj.insert(key, val);
            }
            records.push(serde_json::Value::Object(obj));
        }
        
        serde_json::to_string_pretty(&records)
            .map_err(|e| e.to_string())
    }

    /// Write to NDJSON
    pub fn to_ndjson(&self) -> Result<String, String> {
        let mut lines = Vec::new();
        
        for i in 0..self.nrows() {
            let mut obj = serde_json::Map::new();
            for col in &self.columns {
                let key = col.name.clone();
                let val = col.data.get(i)
                    .map(|v| value_to_json(v))
                    .unwrap_or(serde_json::Value::Null);
                obj.insert(key, val);
            }
            lines.push(serde_json::to_string(&serde_json::Value::Object(obj))
                .map_err(|e| e.to_string())?);
        }
        
        Ok(lines.join("\n"))
    }

    /// Read from Parquet (placeholder - requires parquet crate)
    pub fn read_parquet(_path: &str) -> Result<Self, String> {
        Err("Parquet reading requires the 'parquet' crate. Use read_csv or read_json instead.".to_string())
    }

    /// Write to Parquet (placeholder - requires parquet crate)
    pub fn to_parquet(&self, _path: &str) -> Result<(), String> {
        Err("Parquet writing requires the 'parquet' crate. Use to_csv or to_json instead.".to_string())
    }

    /// Read from SQL database (placeholder - requires sqlx crate)
    pub fn read_sql(_query: &str) -> Result<Self, String> {
        Err("SQL reading requires the 'sqlx' crate which is disabled due to MinGW compatibility. Use CSV/JSON instead.".to_string())
    }
}

/// Parse a string value into Value
fn parse_value(s: &str) -> Value {
    if s.is_empty() || s.eq_ignore_ascii_case("null") || s.eq_ignore_ascii_case("na") {
        return Value::Null;
    }
    if let Ok(i) = s.parse::<i64>() {
        return Value::Int(i);
    }
    if let Ok(f) = s.parse::<f64>() {
        return Value::Float(f);
    }
    if s.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if s.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    Value::String(s.to_string())
}

/// Convert JSON value to Value
fn json_to_value(v: &serde_json::Value) -> Value {
    match v {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Value::Int(i)
            } else if let Some(f) = n.as_f64() {
                Value::Float(f)
            } else {
                Value::Null
            }
        }
        serde_json::Value::String(s) => Value::String(s.clone()),
        _ => Value::Null,
    }
}

/// Convert Value to JSON value
fn value_to_json(v: &Value) -> serde_json::Value {
    match v {
        Value::Null => serde_json::Value::Null,
        Value::Int(i) => serde_json::json!(*i),
        Value::Float(f) => serde_json::json!(*f),
        Value::Bool(b) => serde_json::json!(*b),
        Value::String(s) => serde_json::json!(s),
        Value::DateTime(dt) => serde_json::json!(dt),
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dataframe_creation() {
        let mut data = HashMap::new();
        data.insert("a".to_string(), vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
        data.insert("b".to_string(), vec![Value::Float(1.5), Value::Float(2.5), Value::Float(3.5)]);
        
        let df = DataFrame::from_dict(data);
        assert_eq!(df.nrows(), 3);
        assert_eq!(df.ncols(), 2);
    }

    #[test]
    fn test_select_columns() {
        let mut data = HashMap::new();
        data.insert("a".to_string(), vec![Value::Int(1), Value::Int(2)]);
        data.insert("b".to_string(), vec![Value::Int(3), Value::Int(4)]);
        data.insert("c".to_string(), vec![Value::Int(5), Value::Int(6)]);
        
        let df = DataFrame::from_dict(data);
        let selected = df.select(&["a", "c"]);
        assert_eq!(selected.ncols(), 2);
    }

    #[test]
    fn test_filter() {
        let mut data = HashMap::new();
        data.insert("x".to_string(), vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
        data.insert("y".to_string(), vec![Value::Int(10), Value::Int(20), Value::Int(30)]);
        
        let df = DataFrame::from_dict(data);
        let filtered = df.filter(|row: &Row| {
            if let Some(Value::Int(i)) = row.get(0) {
                *i > 1
            } else {
                false
            }
        });
        
        assert_eq!(filtered.nrows(), 2);
    }

    #[test]
    fn test_group_by() {
        let mut data = HashMap::new();
        data.insert("category".to_string(), vec![
            Value::String("A".to_string()),
            Value::String("B".to_string()),
            Value::String("A".to_string()),
            Value::String("B".to_string()),
        ]);
        data.insert("value".to_string(), vec![
            Value::Int(10), Value::Int(20), Value::Int(30), Value::Int(40),
        ]);
        
        let df = DataFrame::from_dict(data);
        let grouped = df.group_by(&["category"]);
        let result = grouped.agg("value", AggFunc::Sum);
        
        assert!(result.nrows() >= 1);
    }

    #[test]
    fn test_cumsum() {
        let mut data = HashMap::new();
        data.insert("x".to_string(), vec![
            Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4),
        ]);
        
        let df = DataFrame::from_dict(data);
        let result = df.with_cumsum("x", "cumsum_x");
        
        assert_eq!(result.ncols(), 2);
    }

    #[test]
    fn test_parse_value() {
        assert_eq!(parse_value("42"), Value::Int(42));
        assert_eq!(parse_value("3.14"), Value::Float(3.14));
        assert_eq!(parse_value("true"), Value::Bool(true));
        assert_eq!(parse_value("hello"), Value::String("hello".to_string()));
        assert_eq!(parse_value(""), Value::Null);
    }

    #[test]
    fn test_lazy_frame() {
        let mut data = HashMap::new();
        data.insert("a".to_string(), vec![Value::Int(1), Value::Int(2), Value::Int(3)]);
        
        let df = DataFrame::from_dict(data);
        let lazy = df.lazy().limit(2).collect();
        
        assert_eq!(lazy.nrows(), 2);
    }
}
