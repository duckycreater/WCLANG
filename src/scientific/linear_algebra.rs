// Linear Algebra Library - LAPACK-style implementation
// Phase 4: Scientific Computing
// Production-quality implementation with numerical stability

use std::fmt;
use std::fs::File;
use std::io::{BufRead, BufReader, Write};

// ============================================================================
// Complex Numbers
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub fn new(re: f64, im: f64) -> Self {
        Complex { re, im }
    }

    pub fn real(x: f64) -> Self {
        Complex { re: x, im: 0.0 }
    }

    pub fn i() -> Self {
        Complex { re: 0.0, im: 1.0 }
    }

    pub fn conj(&self) -> Complex {
        Complex {
            re: self.re,
            im: -self.im,
        }
    }

    pub fn abs(&self) -> f64 {
        self.re.hypot(self.im)
    }

    pub fn arg(&self) -> f64 {
        self.re.atan2(self.im)
    }

    pub fn sqrt(&self) -> Complex {
        let r = self.abs();
        let theta = self.arg();
        let sqrt_r = r.sqrt();
        Complex {
            re: sqrt_r * (theta / 2.0).cos(),
            im: sqrt_r * (theta / 2.0).sin(),
        }
    }

    pub fn exp(&self) -> Complex {
        let r = self.re.exp();
        Complex {
            re: r * self.im.cos(),
            im: r * self.im.sin(),
        }
    }

    pub fn ln(&self) -> Complex {
        Complex {
            re: self.abs().ln(),
            im: self.arg(),
        }
    }

    pub fn powf(&self, n: f64) -> Complex {
        let r = self.abs();
        let theta = self.arg();
        let r_pow = r.powf(n);
        Complex {
            re: r_pow * (n * theta).cos(),
            im: r_pow * (n * theta).sin(),
        }
    }
}

impl std::ops::Add for Complex {
    type Output = Complex;
    fn add(self, other: Complex) -> Complex {
        Complex {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }
}

impl std::ops::Sub for Complex {
    type Output = Complex;
    fn sub(self, other: Complex) -> Complex {
        Complex {
            re: self.re - other.re,
            im: self.im - other.im,
        }
    }
}

impl std::ops::Mul for Complex {
    type Output = Complex;
    fn mul(self, other: Complex) -> Complex {
        Complex {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }
}

impl std::ops::Div for Complex {
    type Output = Complex;
    fn div(self, other: Complex) -> Complex {
        let denom = other.re * other.re + other.im * other.im;
        Complex {
            re: (self.re * other.re + self.im * other.im) / denom,
            im: (self.im * other.re - self.re * other.im) / denom,
        }
    }
}

impl std::ops::Mul<f64> for Complex {
    type Output = Complex;
    fn mul(self, other: f64) -> Complex {
        Complex {
            re: self.re * other,
            im: self.im * other,
        }
    }
}

impl std::ops::Div<f64> for Complex {
    type Output = Complex;
    fn div(self, other: f64) -> Complex {
        Complex {
            re: self.re / other,
            im: self.im / other,
        }
    }
}

impl std::ops::Neg for Complex {
    type Output = Complex;
    fn neg(self) -> Complex {
        Complex {
            re: -self.re,
            im: -self.im,
        }
    }
}

// ============================================================================
// Matrix Type
// ============================================================================

#[derive(Clone, Debug)]
pub struct Matrix {
    pub data: Vec<f64>,
    pub rows: usize,
    pub cols: usize,
}

impl Matrix {
    // Constructors
    pub fn zeros(rows: usize, cols: usize) -> Self {
        Matrix {
            data: vec![0.0; rows * cols],
            rows,
            cols,
        }
    }

    pub fn ones(rows: usize, cols: usize) -> Self {
        Matrix {
            data: vec![1.0; rows * cols],
            rows,
            cols,
        }
    }

    pub fn eye(n: usize) -> Self {
        let mut data = vec![0.0; n * n];
        for i in 0..n {
            data[i * n + i] = 1.0;
        }
        Matrix {
            data,
            rows: n,
            cols: n,
        }
    }

    pub fn from_vec(data: Vec<f64>, rows: usize, cols: usize) -> Result<Self, &'static str> {
        if data.len() != rows * cols {
            return Err("Dimension mismatch");
        }
        Ok(Matrix { data, rows, cols })
    }

    pub fn from_nested(rows_data: &[&[f64]]) -> Result<Self, &'static str> {
        if rows_data.is_empty() {
            return Err("Empty input");
        }
        let rows = rows_data.len();
        let cols = rows_data[0].len();
        for row in rows_data {
            if row.len() != cols {
                return Err("Inconsistent row lengths");
            }
        }
        let mut data = Vec::with_capacity(rows * cols);
        for row in rows_data {
            data.extend_from_slice(row);
        }
        Ok(Matrix { data, rows, cols })
    }

    pub fn diag(v: &[f64]) -> Self {
        let n = v.len();
        let mut data = vec![0.0; n * n];
        for i in 0..n {
            data[i * n + i] = v[i];
        }
        Matrix {
            data,
            rows: n,
            cols: n,
        }
    }

    pub fn rand(rows: usize, cols: usize) -> Self {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hash, Hasher};
        let mut data = Vec::with_capacity(rows * cols);
        let hasher = RandomState::new();
        for _ in 0..rows * cols {
            let mut hasher = hasher.build_hasher();
            std::time::SystemTime::now().hash(&mut hasher);
            let hash = hasher.finish();
            let val = (hash as f64) / (u64::MAX as f64);
            data.push(val);
        }
        Matrix { data, rows, cols }
    }

    pub fn randn(rows: usize, cols: usize) -> Self {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hash, Hasher};
        let n = rows * cols;
        let hasher = RandomState::new();
        let mut data = Vec::with_capacity(n);
        let mut u1 = Vec::with_capacity(n);
        let mut u2 = Vec::with_capacity(n);
        for _ in 0..n {
            let mut hasher = hasher.build_hasher();
            std::time::SystemTime::now().hash(&mut hasher);
            let hash = hasher.finish();
            let val = (hash as f64) / (u64::MAX as f64);
            u1.push(val);
        }
        for _ in 0..n {
            let mut hasher = hasher.build_hasher();
            std::time::SystemTime::now().hash(&mut hasher);
            let hash = hasher.finish();
            let val = (hash as f64) / (u64::MAX as f64);
            u2.push(val);
        }
        for i in 0..n {
            let u1_val = u1[i];
            let u2_val = u2[i];
            let mag = (-2.0 * u1_val.ln()).sqrt();
            let z0 = mag * (2.0 * std::f64::consts::PI * u2_val).cos();
            data.push(z0);
        }
        Matrix { data, rows, cols }
    }

    pub fn linspace(start: f64, end: f64, n: usize) -> Self {
        if n == 0 {
            return Matrix::zeros(0, 0);
        }
        let step = (end - start) / ((n - 1) as f64);
        let mut data = Vec::with_capacity(n);
        for i in 0..n {
            data.push(start + (i as f64) * step);
        }
        Matrix {
            data,
            rows: n,
            cols: 1,
        }
    }

    pub fn ones_like(m: &Matrix) -> Self {
        Matrix::ones(m.rows, m.cols)
    }

    pub fn zeros_like(m: &Matrix) -> Self {
        Matrix::zeros(m.rows, m.cols)
    }

    pub fn eye_like(m: &Matrix) -> Self {
        let n = m.rows.min(m.cols);
        let mut data = vec![0.0; m.rows * m.cols];
        for i in 0..n {
            data[i * m.cols + i] = 1.0;
        }
        Matrix {
            data,
            rows: m.rows,
            cols: m.cols,
        }
    }

    // Indexing
    pub fn get(&self, row: usize, col: usize) -> f64 {
        self.data[row * self.cols + col]
    }

    pub fn set(&mut self, row: usize, col: usize, val: f64) {
        self.data[row * self.cols + col] = val;
    }

    pub fn get_row(&self, row: usize) -> Vec<f64> {
        let start = row * self.cols;
        self.data[start..start + self.cols].to_vec()
    }

    pub fn get_col(&self, col: usize) -> Vec<f64> {
        (0..self.rows).map(|r| self.get(r, col)).collect()
    }

    pub fn set_row(&mut self, row: usize, values: &[f64]) {
        if values.len() != self.cols {
            panic!("Row length mismatch");
        }
        let start = row * self.cols;
        for (i, &val) in values.iter().enumerate() {
            self.data[start + i] = val;
        }
    }

    pub fn set_col(&mut self, col: usize, values: &[f64]) {
        if values.len() != self.rows {
            panic!("Column length mismatch");
        }
        for (i, &val) in values.iter().enumerate() {
            self.set(i, col, val);
        }
    }

    pub fn swap_rows(&mut self, i: usize, j: usize) {
        if i == j {
            return;
        }
        for col in 0..self.cols {
            let temp = self.get(i, col);
            self.set(i, col, self.get(j, col));
            self.set(j, col, temp);
        }
    }

    pub fn scale_row(&mut self, row: usize, scalar: f64) {
        for col in 0..self.cols {
            self.set(row, col, self.get(row, col) * scalar);
        }
    }

    pub fn add_scaled_row(&mut self, target: usize, source: usize, scalar: f64) {
        for col in 0..self.cols {
            let val = self.get(target, col) + scalar * self.get(source, col);
            self.set(target, col, val);
        }
    }

    // Flatten to 1D vector
    pub fn flatten(&self) -> Vec<f64> {
        self.data.clone()
    }

    // Reshape (row-major order)
    pub fn reshape(&self, rows: usize, cols: usize) -> Result<Matrix, &'static str> {
        if rows * cols != self.rows * self.cols {
            return Err("Total elements must match");
        }
        Ok(Matrix {
            data: self.data.clone(),
            rows,
            cols,
        })
    }

    // Reshape to column vector
    pub fn as_col(&self) -> Matrix {
        let n = self.data.len();
        Matrix {
            data: self.data.clone(),
            rows: n,
            cols: 1,
        }
    }

    // Reshape to row vector
    pub fn as_row(&self) -> Matrix {
        let n = self.data.len();
        Matrix {
            data: self.data.clone(),
            rows: 1,
            cols: n,
        }
    }
}

// ============================================================================
// Matrix Operations - Basic
// ============================================================================

impl Matrix {
    pub fn add(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        if self.rows != other.rows || self.cols != other.cols {
            return Err("Dimension mismatch");
        }
        let data: Vec<f64> = self
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a + b)
            .collect();
        Ok(Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        })
    }

    pub fn sub(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        if self.rows != other.rows || self.cols != other.cols {
            return Err("Dimension mismatch");
        }
        let data: Vec<f64> = self
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a - b)
            .collect();
        Ok(Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        })
    }

    pub fn mul(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        if self.rows != other.rows || self.cols != other.cols {
            return Err("Dimension mismatch");
        }
        let data: Vec<f64> = self
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a * b)
            .collect();
        Ok(Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        })
    }

    pub fn div(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        if self.rows != other.rows || self.cols != other.cols {
            return Err("Dimension mismatch");
        }
        let data: Vec<f64> = self
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a / b)
            .collect();
        Ok(Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        })
    }

    pub fn matmul(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        if self.cols != other.rows {
            return Err("Dimension mismatch for matrix multiplication");
        }
        let mut data = vec![0.0; self.rows * other.cols];
        for i in 0..self.rows {
            for j in 0..other.cols {
                let mut sum = 0.0;
                for k in 0..self.cols {
                    sum += self.get(i, k) * other.get(k, j);
                }
                data[i * other.cols + j] = sum;
            }
        }
        Ok(Matrix {
            data,
            rows: self.rows,
            cols: other.cols,
        })
    }

    pub fn kronecker(&self, other: &Matrix) -> Self {
        let mut data = Vec::with_capacity(self.rows * other.rows * self.cols * other.cols);
        for i in 0..self.rows {
            for k in 0..other.rows {
                for j in 0..self.cols {
                    for l in 0..other.cols {
                        data.push(self.get(i, j) * other.get(k, l));
                    }
                }
            }
        }
        Matrix {
            data,
            rows: self.rows * other.rows,
            cols: self.cols * other.cols,
        }
    }

    pub fn transpose(&self) -> Self {
        let mut data = vec![0.0; self.rows * self.cols];
        for i in 0..self.rows {
            for j in 0..self.cols {
                data[j * self.rows + i] = self.get(i, j);
            }
        }
        Matrix {
            data,
            rows: self.cols,
            cols: self.rows,
        }
    }

    pub fn t(&self) -> Self {
        self.transpose()
    }

    pub fn trace(&self) -> Result<f64, &'static str> {
        if self.rows != self.cols {
            return Err("Trace requires square matrix");
        }
        let mut sum = 0.0;
        for i in 0..self.rows {
            sum += self.get(i, i);
        }
        Ok(sum)
    }

    pub fn diag_vec(&self) -> Vec<f64> {
        let n = self.rows.min(self.cols);
        (0..n).map(|i| self.get(i, i)).collect()
    }

    pub fn norm(&self, p: f64) -> f64 {
        if p == 0.0 {
            return self.data.iter().filter(|&&x| x != 0.0).count() as f64;
        }
        if p == 1.0 {
            return self.norm_l1();
        }
        if p == 2.0 {
            return self.norm_l2();
        }
        if p == f64::INFINITY {
            return self.norm_linf();
        }
        self.data
            .iter()
            .map(|&x| x.abs().powf(p))
            .sum::<f64>()
            .powf(1.0 / p)
    }

    pub fn norm_l1(&self) -> f64 {
        self.data.iter().map(|&x| x.abs()).sum()
    }

    pub fn norm_l2(&self) -> f64 {
        self.data.iter().map(|&x| x * x).sum::<f64>().sqrt()
    }

    pub fn norm_linf(&self) -> f64 {
        self.data.iter().map(|&x| x.abs()).fold(0.0f64, f64::max)
    }

    pub fn normalize(&self) -> Self {
        let n = self.norm_l2();
        if n == 0.0 {
            return self.clone();
        }
        let data: Vec<f64> = self.data.iter().map(|&x| x / n).collect();
        Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        }
    }

    pub fn normalize_rows(&self) -> Self {
        let mut result = self.clone();
        for i in 0..self.rows {
            let n = (0..self.cols)
                .map(|j| result.get(i, j).powi(2))
                .sum::<f64>()
                .sqrt();
            if n > 0.0 {
                for j in 0..self.cols {
                    result.set(i, j, result.get(i, j) / n);
                }
            }
        }
        result
    }

    pub fn normalize_cols(&self) -> Self {
        let mut result = self.clone();
        for j in 0..self.cols {
            let n = (0..self.rows)
                .map(|i| result.get(i, j).powi(2))
                .sum::<f64>()
                .sqrt();
            if n > 0.0 {
                for i in 0..self.rows {
                    result.set(i, j, result.get(i, j) / n);
                }
            }
        }
        result
    }

    pub fn abs(&self) -> Self {
        let data: Vec<f64> = self.data.iter().map(|&x| x.abs()).collect();
        Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        }
    }

    pub fn neg(&self) -> Self {
        let data: Vec<f64> = self.data.iter().map(|&x| -x).collect();
        Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        }
    }

    pub fn sqrt(&self) -> Self {
        let data: Vec<f64> = self.data.iter().map(|&x| x.sqrt()).collect();
        Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        }
    }

    pub fn sum(&self) -> f64 {
        self.data.iter().sum()
    }

    pub fn mean(&self) -> f64 {
        self.sum() / (self.rows * self.cols) as f64
    }

    pub fn std(&self) -> f64 {
        let m = self.mean();
        let variance = self.data.iter().map(|&x| (x - m).powi(2)).sum::<f64>()
            / (self.rows * self.cols) as f64;
        variance.sqrt()
    }
}

// ============================================================================
// Matrix Stacking
// ============================================================================

impl Matrix {
    pub fn hstack(a: &Matrix, b: &Matrix) -> Result<Self, &'static str> {
        if a.rows != b.rows {
            return Err("Row count mismatch for horizontal stack");
        }
        let mut data = Vec::with_capacity(a.rows * (a.cols + b.cols));
        for i in 0..a.rows {
            let start_a = i * a.cols;
            let end_a = start_a + a.cols;
            data.extend_from_slice(&a.data[start_a..end_a]);
            let start_b = i * b.cols;
            let end_b = start_b + b.cols;
            data.extend_from_slice(&b.data[start_b..end_b]);
        }
        Ok(Matrix {
            data,
            rows: a.rows,
            cols: a.cols + b.cols,
        })
    }

    pub fn vstack(a: &Matrix, b: &Matrix) -> Result<Self, &'static str> {
        if a.cols != b.cols {
            return Err("Column count mismatch for vertical stack");
        }
        let mut data = Vec::with_capacity((a.rows + b.rows) * a.cols);
        data.extend_from_slice(&a.data);
        data.extend_from_slice(&b.data);
        Ok(Matrix {
            data,
            rows: a.rows + b.rows,
            cols: a.cols,
        })
    }
}

// ============================================================================
// LU Decomposition
// ============================================================================

impl Matrix {
    pub fn lu_decomp(&self) -> Result<(Matrix, Matrix, Vec<usize>), &'static str> {
        if self.rows != self.cols {
            return Err("LU decomposition requires square matrix");
        }
        let n = self.rows;
        let mut U = self.clone();
        let mut L = Matrix::eye(n);
        let mut P = (0..n).collect::<Vec<usize>>();

        for k in 0..n {
            // Partial pivoting: find the row with max abs value in column k
            let mut max_val = U.get(k, k).abs();
            let mut max_row = k;
            for i in (k + 1)..n {
                let val = U.get(i, k).abs();
                if val > max_val {
                    max_val = val;
                    max_row = i;
                }
            }

            // Check for singularity
            if max_val < 1e-15 {
                continue;
            }

            // Swap rows in U and P
            if max_row != k {
                U.swap_rows(k, max_row);
                P.swap(k, max_row);

                // Swap rows in L (only the part that's been filled)
                for j in 0..k {
                    let temp = L.get(k, j);
                    L.set(k, j, L.get(max_row, j));
                    L.set(max_row, j, temp);
                }
            }

            // Eliminate below diagonal
            for i in (k + 1)..n {
                let factor = U.get(i, k) / U.get(k, k);
                L.set(i, k, factor);
                for j in k..n {
                    let val = U.get(i, j) - factor * U.get(k, j);
                    U.set(i, j, val);
                }
            }
        }

        Ok((L, U, P))
    }

    pub fn lu_decomp_detailed(
        &self,
    ) -> Result<(Matrix, Matrix, Vec<usize>, f64, bool), &'static str> {
        let (L, U, P) = self.lu_decomp()?;
        let n = self.rows;

        // Calculate determinant from U (product of diagonal)
        let mut det = 1.0;
        let mut singular = false;
        for i in 0..n {
            if U.get(i, i).abs() < 1e-15 {
                singular = true;
                det = 0.0;
                break;
            }
            det *= U.get(i, i);
        }

        // Adjust sign based on row swaps
        let mut num_swaps = 0;
        for i in 0..n {
            if P[i] != i {
                num_swaps += 1;
            }
        }
        if num_swaps % 2 == 1 {
            det = -det;
        }

        Ok((L, U, P, det, singular))
    }
}

// ============================================================================
// Linear System Solvers
// ============================================================================

impl Matrix {
    /// Gaussian elimination with partial pivoting
    pub fn solve(&self, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        if b.len() != self.rows {
            return Err("b length must match matrix dimension");
        }

        let n = self.rows;
        let mut aug = self.clone();
        let mut b = b.to_vec();

        // Forward elimination with partial pivoting
        for k in 0..n {
            // Find pivot
            let mut max_val = aug.get(k, k).abs();
            let mut max_row = k;
            for i in (k + 1)..n {
                let val = aug.get(i, k).abs();
                if val > max_val {
                    max_val = val;
                    max_row = i;
                }
            }

            if max_val < 1e-15 {
                return Err("Matrix is singular or nearly singular");
            }

            // Swap rows
            if max_row != k {
                aug.swap_rows(k, max_row);
                b.swap(k, max_row);
            }

            // Eliminate
            for i in (k + 1)..n {
                let factor = aug.get(i, k) / aug.get(k, k);
                for j in (k + 1)..n {
                    let val = aug.get(i, j) - factor * aug.get(k, j);
                    aug.set(i, j, val);
                }
                b[i] -= factor * b[k];
            }
        }

        // Back substitution
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = b[i];
            for j in (i + 1)..n {
                sum -= aug.get(i, j) * x[j];
            }
            x[i] = sum / aug.get(i, i);
        }

        Ok(x)
    }

    /// Back substitution for upper triangular system Ux = b
    pub fn solve_upper_triangular(U: &Matrix, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        if U.rows != U.cols {
            return Err("U must be square");
        }
        let n = U.rows;
        if b.len() != n {
            return Err("b length must match matrix dimension");
        }

        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = b[i];
            for j in (i + 1)..n {
                sum -= U.get(i, j) * x[j];
            }
            let diag = U.get(i, i);
            if diag.abs() < 1e-15 {
                return Err("Zero diagonal element in upper triangular matrix");
            }
            x[i] = sum / diag;
        }
        Ok(x)
    }

    /// Forward substitution for lower triangular system Lx = b
    pub fn solve_lower_triangular(L: &Matrix, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        if L.rows != L.cols {
            return Err("L must be square");
        }
        let n = L.rows;
        if b.len() != n {
            return Err("b length must match matrix dimension");
        }

        let mut x = vec![0.0; n];
        for i in 0..n {
            let mut sum = b[i];
            for j in 0..i {
                sum -= L.get(i, j) * x[j];
            }
            let diag = L.get(i, i);
            if diag.abs() < 1e-15 {
                return Err("Zero diagonal element in lower triangular matrix");
            }
            x[i] = sum / diag;
        }
        Ok(x)
    }

    /// Solve Ax = b using LU decomposition
    pub fn solve_lu(&self, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        let (L, U, P) = self.lu_decomp()?;

        // Permute b
        let n = self.rows;
        let mut pb = vec![0.0; n];
        for i in 0..n {
            pb[i] = b[P[i]];
        }

        // Forward substitution: Ly = Pb
        let y = Self::solve_lower_triangular(&L, &pb)?;

        // Back substitution: Ux = y
        Self::solve_upper_triangular(&U, &y)
    }

    /// Solve Ax = b using Cholesky decomposition (for symmetric positive definite)
    pub fn solve_cholesky(&self, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        let L = self.cholesky()?;

        // Forward substitution: Ly = b
        let n = self.rows;
        let mut y = vec![0.0; n];
        for i in 0..n {
            let mut sum = b[i];
            for j in 0..i {
                sum -= L.get(i, j) * y[j];
            }
            y[i] = sum / L.get(i, i);
        }

        // Back substitution: L^T x = y
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = y[i];
            for j in (i + 1)..n {
                sum -= L.get(j, i) * x[j];
            }
            x[i] = sum / L.get(i, i);
        }

        Ok(x)
    }

    /// Thomas algorithm for tridiagonal systems
    pub fn solve_tridiagonal(
        a: &[f64],
        b: &[f64],
        c: &[f64],
        d: &[f64],
    ) -> Result<Vec<f64>, &'static str> {
        let n = b.len();
        if a.len() != n || c.len() != n || d.len() != n {
            return Err("All vectors must have the same length");
        }

        let mut c_prime = c.to_vec();
        let mut d_prime = d.to_vec();
        let mut x = vec![0.0; n];

        // Forward sweep
        let mut beta = b[0];
        if beta.abs() < 1e-15 {
            return Err("Zero pivot in Thomas algorithm");
        }
        d_prime[0] /= beta;

        for i in 1..n {
            let gamma = a[i] / beta;
            beta = b[i] - gamma * c_prime[i - 1];
            if beta.abs() < 1e-15 {
                return Err("Zero pivot in Thomas algorithm");
            }
            c_prime[i] = if i < n - 1 { c[i] } else { 0.0 };
            d_prime[i] = (d[i] - gamma * d_prime[i - 1]) / beta;
        }

        // Back substitution
        x[n - 1] = d_prime[n - 1];
        for i in (0..n - 1).rev() {
            x[i] = d_prime[i] - c_prime[i] * x[i + 1];
        }

        Ok(x)
    }

    /// Solve circulant system Cx = b using discrete Fourier transform approach
    pub fn solve_circulant(c: &[f64], b: &[f64]) -> Result<Vec<f64>, &'static str> {
        let n = c.len();
        if b.len() != n {
            return Err("c and b must have the same length");
        }

        // For circulant systems, we use the formula: x = (1/n) * F^H * (F(c) ^-1 * F(b))
        // where F is the DFT matrix. This is implemented via convolution.
        // For simplicity, we use the direct method via eigenvalues.

        // Compute eigenvalues of circulant matrix using DFT
        let mut lambda = vec![Complex::new(0.0, 0.0); n];
        for k in 0..n {
            let mut sum = Complex::new(0.0, 0.0);
            for j in 0..n {
                let angle = -2.0 * std::f64::consts::PI * (k as f64) * (j as f64) / (n as f64);
                sum = sum + Complex::new(c[j], 0.0) * Complex::new(angle.cos(), angle.sin());
            }
            lambda[k] = sum;
        }

        // Compute DFT of b
        let mut b_hat = vec![Complex::new(0.0, 0.0); n];
        for k in 0..n {
            let mut sum = Complex::new(0.0, 0.0);
            for j in 0..n {
                let angle = -2.0 * std::f64::consts::PI * (k as f64) * (j as f64) / (n as f64);
                sum = sum + Complex::new(b[j], 0.0) * Complex::new(angle.cos(), angle.sin());
            }
            b_hat[k] = sum;
        }

        // Compute x_hat = b_hat / lambda
        let mut x_hat = vec![Complex::new(0.0, 0.0); n];
        for k in 0..n {
            if lambda[k].abs() < 1e-15 {
                return Err("Circulant matrix is singular");
            }
            x_hat[k] = b_hat[k] / lambda[k];
        }

        // Compute inverse DFT to get x
        let n_f64 = n as f64;
        let mut x = vec![0.0; n];
        for j in 0..n {
            let mut sum = Complex::new(0.0, 0.0);
            for k in 0..n {
                let angle = 2.0 * std::f64::consts::PI * (k as f64) * (j as f64) / (n as f64);
                sum = sum + x_hat[k] * Complex::new(angle.cos(), angle.sin());
            }
            x[j] = sum.re / n_f64;
        }

        Ok(x)
    }
}

// ============================================================================
// Cholesky Decomposition
// ============================================================================

impl Matrix {
    /// Cholesky decomposition A = LL^T (for symmetric positive definite matrices)
    pub fn cholesky(&self) -> Result<Matrix, &'static str> {
        if self.rows != self.cols {
            return Err("Cholesky requires square matrix");
        }
        if !self.is_symmetric(1e-12) {
            return Err("Matrix must be symmetric for Cholesky");
        }

        let n = self.rows;
        let mut L = Matrix::zeros(n, n);

        for i in 0..n {
            for j in 0..=i {
                let mut sum = self.get(i, j);
                for k in 0..j {
                    sum -= L.get(i, k) * L.get(j, k);
                }
                if i == j {
                    if sum <= 0.0 {
                        return Err("Matrix is not positive definite");
                    }
                    L.set(i, j, sum.sqrt());
                } else {
                    L.set(i, j, sum / L.get(j, j));
                }
            }
        }

        Ok(L)
    }

    /// Inverse via Cholesky decomposition
    pub fn cholesky_inverse(&self) -> Result<Matrix, &'static str> {
        let L = self.cholesky()?;
        let n = L.rows;

        // Forward substitution for each column of identity
        let mut inv = Matrix::zeros(n, n);
        let mut e = vec![0.0; n];

        for j in 0..n {
            e[j] = 1.0;
            let col = Self::solve_lower_triangular(&L, &e)?;
            for i in 0..n {
                inv.set(i, j, col[i]);
            }
            e[j] = 0.0;
        }

        // Now solve L^T * result = inv to get A^-1
        // This is equivalent to (L^-T) * (L^-1) = A^-1
        let mut result = Matrix::zeros(n, n);
        for j in 0..n {
            // Get j-th column of L^-1
            let e = (0..n)
                .map(|i| if i == j { 1.0 } else { 0.0 })
                .collect::<Vec<_>>();
            let l_inv_col = Self::solve_lower_triangular(&L, &e)?;

            // Now solve L^T * x = l_inv_col
            for i in 0..n {
                let mut sum = l_inv_col[i];
                for k in (i + 1)..n {
                    sum -= L.get(k, i) * result.get(k, j);
                }
                result.set(i, j, sum / L.get(i, i));
            }
        }

        Ok(result)
    }
}

// ============================================================================
// QR Decomposition
// ============================================================================

impl Matrix {
    /// QR decomposition using modified Gram-Schmidt
    pub fn qr_decomp(&self) -> Result<(Matrix, Matrix), &'static str> {
        let m = self.rows;
        let n = self.cols;
        let mut Q = self.clone();
        let mut R = Matrix::zeros(n, n);

        for j in 0..n {
            // Compute norm of column j
            let mut norm_sq = 0.0;
            for i in 0..m {
                norm_sq += Q.get(i, j).powi(2);
            }
            R.set(j, j, norm_sq.sqrt());

            // Normalize column j
            let rjj = R.get(j, j);
            if rjj > 1e-15 {
                for i in 0..m {
                    Q.set(i, j, Q.get(i, j) / rjj);
                }
            }

            // Orthogonalize remaining columns
            for k in (j + 1)..n {
                let mut dot = 0.0;
                for i in 0..m {
                    dot += Q.get(i, j) * Q.get(i, k);
                }
                R.set(j, k, dot);
                for i in 0..m {
                    let val = Q.get(i, k) - dot * Q.get(i, j);
                    Q.set(i, k, val);
                }
            }
        }

        Ok((Q, R))
    }

    /// QR decomposition using Householder reflections
    pub fn qr_decomp_householder(&self) -> Result<(Matrix, Matrix), &'static str> {
        let m = self.rows;
        let n = self.cols;
        let min_mn = m.min(n);

        let mut Q = Matrix::eye(m);
        let mut R = self.clone();

        for j in 0..min_mn {
            // Extract column vector
            let mut x = Vec::with_capacity(m - j);
            for i in j..m {
                x.push(R.get(i, j));
            }

            // Compute Householder vector
            let norm_x = x.iter().map(|&v| v.powi(2)).sum::<f64>().sqrt();
            let sigma = if x[0] >= 0.0 { -norm_x } else { norm_x };

            let mut v = x.clone();
            v[0] -= sigma;

            let norm_v = v.iter().map(|&val| val.powi(2)).sum::<f64>().sqrt();
            if norm_v < 1e-15 {
                continue;
            }

            // Normalize v
            let beta = 1.0 / norm_v;
            for val in &mut v {
                *val *= beta;
            }

            // Apply Householder reflection to R
            for col in j..n {
                let mut dot = 0.0;
                for row in j..m {
                    dot += v[row - j] * R.get(row, col);
                }
                for row in j..m {
                    let val = R.get(row, col) - 2.0 * v[row - j] * dot;
                    R.set(row, col, val);
                }
            }

            // Apply Householder reflection to Q
            for col in 0..m {
                let mut dot = 0.0;
                for row in j..m {
                    dot += v[row - j] * Q.get(col, row);
                }
                for row in j..m {
                    let val = Q.get(col, row) - 2.0 * v[row - j] * dot;
                    Q.set(col, row, val);
                }
            }
        }

        // Zero out below diagonal in R
        for i in (0..min_mn).rev() {
            for j in 0..i {
                R.set(i, j, 0.0);
            }
        }

        Ok((Q, R))
    }
}

// ============================================================================
// Eigenvalue Decomposition
// ============================================================================

impl Matrix {
    /// Eigen decomposition for symmetric matrices using Jacobi iteration
    pub fn eig(&self) -> Result<(Vec<Complex>, Vec<Vec<Complex>>), &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }

        let n = self.rows;
        let mut a = self.clone();
        let mut v = Matrix::eye(n);

        // Jacobi iteration
        let max_iter = 100;
        for _iter in 0..max_iter {
            // Find largest off-diagonal element
            let mut max_val = 0.0;
            let mut p = 0;
            let mut q = 1;
            for i in 0..n {
                for j in (i + 1)..n {
                    let val = a.get(i, j).abs();
                    if val > max_val {
                        max_val = val;
                        p = i;
                        q = j;
                    }
                }
            }

            if max_val < 1e-15 {
                break;
            }

            // Compute rotation
            let app = a.get(p, p);
            let aqq = a.get(q, q);
            let apq = a.get(p, q);

            let tau = (aqq - app) / (2.0 * apq);
            let t = if tau >= 0.0 {
                1.0 / (tau + (1.0 + tau * tau).sqrt())
            } else {
                1.0 / (tau - (1.0 + tau * tau).sqrt())
            };

            let c = 1.0 / (1.0 + t * t).sqrt();
            let s = t * c;

            // Update diagonal
            a.set(p, p, app - t * apq);
            a.set(q, q, aqq + t * apq);
            a.set(p, q, 0.0);
            a.set(q, p, 0.0);

            // Update remaining elements
            for i in 0..n {
                if i != p && i != q {
                    let aip = a.get(i, p);
                    let aiq = a.get(i, q);
                    a.set(i, p, c * aip - s * aiq);
                    a.set(p, i, c * aip - s * aiq);
                    a.set(i, q, s * aip + c * aiq);
                    a.set(q, i, s * aip + c * aiq);
                }
            }

            // Update eigenvectors
            for i in 0..n {
                let vip = v.get(i, p);
                let viq = v.get(i, q);
                v.set(i, p, c * vip - s * viq);
                v.set(i, q, s * vip + c * viq);
            }
        }

        // Extract eigenvalues and eigenvectors
        let mut eigenvalues = Vec::with_capacity(n);
        let mut eigenvectors: Vec<Vec<Complex>> = Vec::with_capacity(n);

        for i in 0..n {
            eigenvalues.push(Complex::real(a.get(i, i)));
            eigenvectors.push(v.get_col(i).into_iter().map(Complex::real).collect());
        }

        Ok((eigenvalues, eigenvectors))
    }

    /// Eigen decomposition for symmetric matrices (real-valued output)
    pub fn eig_sym(&self) -> Result<(Vec<f64>, Vec<Vec<f64>>), &'static str> {
        let (eigenvalues, eigenvectors) = self.eig()?;

        let eigenvalues: Vec<f64> = eigenvalues.into_iter().map(|c| c.re).collect();
        let eigenvectors: Vec<Vec<f64>> = eigenvectors
            .into_iter()
            .map(|v| v.into_iter().map(|c| c.re).collect())
            .collect();

        Ok((eigenvalues, eigenvectors))
    }

    /// Power iteration to find dominant eigenvalue and eigenvector
    pub fn power_iteration(
        &self,
        max_iter: usize,
        tol: f64,
    ) -> Result<(f64, Vec<f64>), &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;

        // Initialize with random vector
        let mut v: Vec<f64> = (0..n).map(|_| 1.0 / (n as f64).sqrt()).collect();

        let mut eigenvalue = 0.0;
        for _iter in 0..max_iter {
            // Multiply
            let mut new_v = vec![0.0; n];
            for i in 0..n {
                for j in 0..n {
                    new_v[i] += self.get(i, j) * v[j];
                }
            }

            // Normalize
            let norm = new_v.iter().map(|&x| x.powi(2)).sum::<f64>().sqrt();
            if norm < 1e-15 {
                return Err("Zero vector produced");
            }
            for val in &mut new_v {
                *val /= norm;
            }

            // Rayleigh quotient
            let mut new_eig = 0.0;
            for i in 0..n {
                new_eig += new_v[i] * v[i];
            }

            // Check convergence
            if (new_eig - eigenvalue).abs() < tol && _iter > 0 {
                eigenvalue = new_eig;
                v = new_v;
                break;
            }

            eigenvalue = new_eig;
            v = new_v;
        }

        Ok((eigenvalue, v))
    }

    /// Inverse power iteration with shift
    pub fn inverse_power_iteration(
        &self,
        mu: f64,
        max_iter: usize,
        tol: f64,
    ) -> Result<(f64, Vec<f64>), &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;

        // Shifted matrix A - mu*I
        let shifted = {
            let mut m = self.clone();
            for i in 0..n {
                m.set(i, i, m.get(i, i) - mu);
            }
            m
        };

        // Initial vector
        let mut v: Vec<f64> = (0..n).map(|_| 1.0 / (n as f64).sqrt()).collect();

        for _iter in 0..max_iter {
            // Solve (A - mu*I)v = old_v
            let new_v = match shifted.solve_lu(&v) {
                Ok(x) => x,
                Err(_) => return Err("Singular matrix during iteration"),
            };

            // Normalize
            let norm = new_v.iter().map(|&x| x.powi(2)).sum::<f64>().sqrt();
            if norm < 1e-15 {
                return Err("Zero vector produced");
            }
            let v_new: Vec<f64> = new_v.iter().map(|&x| x / norm).collect();

            // Compute eigenvalue estimate
            let mut av = vec![0.0; n];
            for i in 0..n {
                for j in 0..n {
                    av[i] += self.get(i, j) * v_new[j];
                }
            }

            let mut dot = 0.0;
            for i in 0..n {
                dot += av[i] * v_new[i];
            }

            if (dot - mu).abs() < tol {
                return Ok((dot, v_new));
            }

            v = v_new;
        }

        // Final eigenvalue
        let mut av = vec![0.0; n];
        for i in 0..n {
            for j in 0..n {
                av[i] += self.get(i, j) * v[j];
            }
        }
        let eigenvalue = (0..n).map(|i| av[i] * v[i]).sum::<f64>();

        Ok((eigenvalue, v))
    }

    /// Rayleigh quotient iteration
    pub fn rayleigh_quotient_iteration(
        &self,
        max_iter: usize,
        tol: f64,
    ) -> Result<(f64, Vec<f64>), &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;

        let mut v: Vec<f64> = (0..n).map(|_| 1.0 / (n as f64).sqrt()).collect();
        let mut mu = 0.0;

        for _iter in 0..max_iter {
            // Shifted matrix
            let shifted = {
                let mut m = self.clone();
                for i in 0..n {
                    m.set(i, i, m.get(i, i) - mu);
                }
                m
            };

            // Solve
            match shifted.solve_lu(&v) {
                Ok(new_v) => {
                    let norm = new_v.iter().map(|&x| x.powi(2)).sum::<f64>().sqrt();
                    if norm < 1e-15 {
                        return Err("Zero vector");
                    }
                    v = new_v.iter().map(|&x| x / norm).collect();
                }
                Err(e) => return Err(e),
            }

            // Update Rayleigh quotient
            let mut av = vec![0.0; n];
            for i in 0..n {
                for j in 0..n {
                    av[i] += self.get(i, j) * v[j];
                }
            }
            let new_mu = (0..n).map(|i| av[i] * v[i]).sum::<f64>();

            if (new_mu - mu).abs() < tol {
                return Ok((new_mu, v));
            }

            mu = new_mu;
        }

        Ok((mu, v))
    }
}

// ============================================================================
// Hessenberg Reduction
// ============================================================================

impl Matrix {
    /// Reduce to Hessenberg form using Householder reflections
    pub fn hessenberg(&self) -> Result<(Matrix, Matrix), &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }

        let n = self.rows;
        let mut H = self.clone();
        let mut Q = Matrix::eye(n);

        for j in 0..n - 2 {
            // Compute Householder vector for column j, rows j+1..n-1
            let mut x = Vec::with_capacity(n - j - 1);
            for i in (j + 1)..n {
                x.push(H.get(i, j));
            }

            let norm_x = x.iter().map(|&v| v.powi(2)).sum::<f64>().sqrt();
            if norm_x < 1e-15 {
                continue;
            }

            let sigma = if x[0] >= 0.0 { -norm_x } else { norm_x };

            let mut v = x.clone();
            v[0] -= sigma;
            let norm_v = v.iter().map(|&val| val.powi(2)).sum::<f64>().sqrt();

            if norm_v < 1e-15 {
                continue;
            }

            let beta = 1.0 / norm_v;
            for val in &mut v {
                *val *= beta;
            }

            // Apply to H (from left)
            for col in j..n {
                let mut dot = 0.0;
                for row in (j + 1)..n {
                    dot += v[row - j - 1] * H.get(row, col);
                }
                for row in (j + 1)..n {
                    let val = H.get(row, col) - 2.0 * v[row - j - 1] * dot;
                    H.set(row, col, val);
                }
            }

            // Apply to H (from right)
            for row in 0..=j + 1 {
                let mut dot = 0.0;
                for col in (j + 1)..n {
                    dot += H.get(row, col) * v[col - j - 1];
                }
                for col in (j + 1)..n {
                    let val = H.get(row, col) - 2.0 * v[col - j - 1] * dot;
                    H.set(row, col, val);
                }
            }

            // Accumulate in Q
            for row in 0..n {
                let mut dot = 0.0;
                for col in (j + 1)..n {
                    dot += Q.get(row, col) * v[col - j - 1];
                }
                for col in (j + 1)..n {
                    let val = Q.get(row, col) - 2.0 * v[col - j - 1] * dot;
                    Q.set(row, col, val);
                }
            }
        }

        Ok((Q, H))
    }
}

// ============================================================================
// Schur Decomposition (for symmetric matrices)
// ============================================================================

impl Matrix {
    /// Schur decomposition for symmetric matrices
    /// Returns Q (orthogonal) and T (tridiagonal) such that A = Q * T * Q^T
    pub fn schur(&self) -> Result<(Matrix, Matrix), &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        if !self.is_symmetric(1e-12) {
            return Err("Schur decomposition requires symmetric matrix");
        }

        let n = self.rows;

        // First reduce to tridiagonal form
        let (Q1, H) = self.hessenberg()?;

        // Then use QR iteration to get tridiagonal Schur form
        let mut Q = Q1;
        let mut T = H;

        for _iter in 0..100 {
            // Check if T is effectively tridiagonal
            let mut off_diag_sum = 0.0;
            for i in 0..n {
                for j in 0..i.saturating_sub(1) {
                    off_diag_sum += T.get(i, j).abs();
                }
            }
            if off_diag_sum < 1e-12 {
                break;
            }

            // Shift using bottom-right corner
            let shift = T.get(n - 1, n - 1);

            let mut T_shifted = T.clone();
            for i in 0..n {
                T_shifted.set(i, i, T_shifted.get(i, i) - shift);
            }

            // QR step
            let (Q_step, R) = T_shifted.qr_decomp()?;

            T = R.matmul(&Q_step)?;
            for i in 0..n {
                T.set(i, i, T.get(i, i) + shift);
            }

            Q = Q.matmul(&Q_step)?;
        }

        // Zero out strict lower triangle
        for i in 0..n {
            for j in 0..i {
                if i > j + 1 {
                    T.set(i, j, 0.0);
                    T.set(j, i, 0.0);
                }
            }
        }

        Ok((Q, T))
    }
}

// ============================================================================
// SVD - Singular Value Decomposition
// ============================================================================

impl Matrix {
    /// SVD using one-sided Jacobi algorithm
    pub fn svd(&self) -> Result<(Matrix, Vec<f64>, Matrix), &'static str> {
        let m = self.rows;
        let n = self.cols;

        // Work on A^T * A using Jacobi iteration to get V and singular values
        let ata = self.transpose().matmul(self)?;

        let n = ata.rows;
        let mut v = Matrix::eye(n);
        let mut a = ata;

        let max_iter = 100;
        for _iter in 0..max_iter {
            let mut max_off: f64 = 0.0;
            for i in 0..n {
                for j in (i + 1)..n {
                    max_off = max_off.max(a.get(i, j).abs());
                }
            }
            if max_off < 1e-12 {
                break;
            }

            for i in 0..n - 1 {
                for j in (i + 1)..n {
                    if a.get(i, j).abs() < 1e-15 {
                        continue;
                    }

                    let app = a.get(i, i);
                    let aqq = a.get(j, j);
                    let apq = a.get(i, j);

                    let tau = (aqq - app) / (2.0 * apq);
                    let t = if tau >= 0.0 {
                        1.0 / (tau + (1.0 + tau * tau).sqrt())
                    } else {
                        1.0 / (tau - (1.0 + tau * tau).sqrt())
                    };

                    let c = 1.0 / (1.0 + t * t).sqrt();
                    let s = t * c;

                    // Update a
                    a.set(i, i, c * c * app + s * s * aqq - 2.0 * c * s * apq);
                    a.set(j, j, s * s * app + c * c * aqq + 2.0 * c * s * apq);
                    a.set(i, j, 0.0);
                    a.set(j, i, 0.0);

                    // Update columns i and j
                    for k in 0..n {
                        if k != i && k != j {
                            let aki = a.get(k, i);
                            let akj = a.get(k, j);
                            a.set(k, i, c * aki - s * akj);
                            a.set(i, k, c * aki - s * akj);
                            a.set(k, j, s * aki + c * akj);
                            a.set(j, k, s * aki + c * akj);
                        }
                    }

                    // Update V
                    for k in 0..n {
                        let vki = v.get(k, i);
                        let vkj = v.get(k, j);
                        v.set(k, i, c * vki - s * vkj);
                        v.set(k, j, s * vki + c * vkj);
                    }
                }
            }
        }

        // Singular values are sqrt of eigenvalues
        let mut s: Vec<f64> = (0..n).map(|i| a.get(i, i).max(0.0).sqrt()).collect();

        // Compute U = A * V * S^(-1)
        let mut u = Matrix::zeros(m, m.min(n));
        for j in 0..m.min(n) {
            if s[j] < 1e-15 {
                continue;
            }
            // Column j of U = (1/s[j]) * A * V[:, j]
            for i in 0..m {
                let mut sum = 0.0;
                for k in 0..n {
                    sum += self.get(i, k) * v.get(k, j);
                }
                u.set(i, j, sum / s[j]);
            }
        }

        // Truncate V to match
        let v_trunc = Matrix::zeros(n, m.min(n));
        for i in 0..n {
            for j in 0..m.min(n) {
                // V is already truncated conceptually
            }
        }

        // Sort singular values in descending order
        let mut indices: Vec<usize> = (0..s.len()).collect();
        indices.sort_by(|a, b| s[*b].partial_cmp(&s[*a]).unwrap());

        let s_sorted: Vec<f64> = indices.iter().map(|&i| s[i]).collect();

        let mut u_sorted = Matrix::zeros(m, m.min(n));
        let mut v_sorted = Matrix::zeros(n, m.min(n));
        for (j, &i) in indices.iter().enumerate() {
            for k in 0..m.min(n) {
                u_sorted.set(k, j, u.get(k, i));
                v_sorted.set(k, j, v.get(k, i));
            }
        }

        Ok((u_sorted, s_sorted, v_sorted.transpose()))
    }

    /// Just the singular values
    pub fn svd_vals(&self) -> Result<Vec<f64>, &'static str> {
        let (_, s, _) = self.svd()?;
        Ok(s)
    }

    /// Bidiagonalization via Householder reflections
    pub fn bidiag(&self) -> Result<(Matrix, Matrix, Matrix), &'static str> {
        let m = self.rows;
        let n = self.cols;
        let min_mn = m.min(n);

        let mut A = self.clone();
        let mut U = Matrix::eye(m);
        let mut V = Matrix::eye(n);

        for j in 0..min_mn {
            // Left Householder for column j
            let mut x = Vec::with_capacity(m - j);
            for i in j..m {
                x.push(A.get(i, j));
            }

            let norm_x = x.iter().map(|&v| v.powi(2)).sum::<f64>().sqrt();
            if norm_x < 1e-15 {
                break;
            }

            let sigma = if x[0] >= 0.0 { -norm_x } else { norm_x };

            let mut v = x.clone();
            v[0] -= sigma;
            let norm_v = v.iter().map(|&val| val.powi(2)).sum::<f64>().sqrt();

            if norm_v > 1e-15 {
                let beta = 1.0 / norm_v;
                for val in &mut v {
                    *val *= beta;
                }

                // Apply to A
                for col in j..n {
                    let mut dot = 0.0;
                    for row in j..m {
                        dot += v[row - j] * A.get(row, col);
                    }
                    for row in j..m {
                        let val = A.get(row, col) - 2.0 * v[row - j] * dot;
                        A.set(row, col, val);
                    }
                }

                // Apply to U
                for row in 0..m {
                    let mut dot = 0.0;
                    for k in j..m {
                        dot += U.get(row, k) * v[k - j];
                    }
                    for k in j..m {
                        let val = U.get(row, k) - 2.0 * v[k - j] * dot;
                        U.set(row, k, val);
                    }
                }
            }

            // Right Householder for row j (if not last)
            if j < n - 1 && j < m {
                let mut x = Vec::with_capacity(n - j - 1);
                for i in (j + 1)..n {
                    x.push(A.get(j, i));
                }

                let norm_x = x.iter().map(|&v| v.powi(2)).sum::<f64>().sqrt();
                if norm_x < 1e-15 {
                    continue;
                }

                let sigma = if x[0] >= 0.0 { -norm_x } else { norm_x };

                let mut v = x.clone();
                v[0] -= sigma;
                let norm_v = v.iter().map(|&val| val.powi(2)).sum::<f64>().sqrt();

                if norm_v > 1e-15 {
                    let beta = 1.0 / norm_v;
                    for val in &mut v {
                        *val *= beta;
                    }

                    // Apply to A
                    for row in j..m {
                        let mut dot = 0.0;
                        for k in (j + 1)..n {
                            dot += A.get(row, k) * v[k - j - 1];
                        }
                        for k in (j + 1)..n {
                            let val = A.get(row, k) - 2.0 * v[k - j - 1] * dot;
                            A.set(row, k, val);
                        }
                    }

                    // Apply to V
                    for col in 0..n {
                        let mut dot = 0.0;
                        for k in (j + 1)..n {
                            dot += V.get(k, col) * v[k - j - 1];
                        }
                        for k in (j + 1)..n {
                            let val = V.get(k, col) - 2.0 * v[k - j - 1] * dot;
                            V.set(k, col, val);
                        }
                    }
                }
            }
        }

        // Extract bidiagonal B
        let mut B = Matrix::zeros(m, n);
        for i in 0..min_mn {
            B.set(i, i, A.get(i, i));
            if i < min_mn - 1 {
                B.set(i, i + 1, A.get(i, i + 1));
            }
        }

        Ok((U, B, V))
    }
}

// ============================================================================
// Matrix Properties
// ============================================================================

impl Matrix {
    pub fn det(&self) -> Result<f64, &'static str> {
        let (_, U, _, det, singular) = self.lu_decomp_detailed()?;
        if singular {
            return Ok(0.0);
        }
        Ok(det)
    }

    pub fn rank(&self) -> Result<usize, &'static str> {
        let s = self.svd_vals()?;
        let tol = s[0] * self.rows.max(self.cols) as f64 * f64::EPSILON;
        Ok(s.iter().filter(|&&x| x > tol).count())
    }

    pub fn cond(&self) -> Result<f64, &'static str> {
        let s = self.svd_vals()?;
        let s_max = s[0];
        let s_min = s.last().unwrap_or(&0.0);
        if *s_min < 1e-15 {
            return Ok(f64::INFINITY);
        }
        Ok(s_max / s_min)
    }

    pub fn inv(&self) -> Result<Matrix, &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }

        let n = self.rows;
        let mut result = Matrix::zeros(n, n);
        let mut e = vec![0.0; n];

        for j in 0..n {
            e[j] = 1.0;
            let col = self.solve(&e)?;
            for i in 0..n {
                result.set(i, j, col[i]);
            }
            e[j] = 0.0;
        }

        Ok(result)
    }

    pub fn pinv(&self) -> Result<Matrix, &'static str> {
        let (u, s, vt) = self.svd()?;
        let m = self.rows;
        let n = self.cols;

        let tol = s[0] * n as f64 * f64::EPSILON;

        let mut result = Matrix::zeros(n, m);
        for i in 0..s.len() {
            if s[i] > tol {
                let sigma_inv = 1.0 / s[i];
                for j in 0..m {
                    for k in 0..n {
                        let val = result.get(j, k) + vt.get(k, i) * u.get(j, i) * sigma_inv;
                        result.set(j, k, val);
                    }
                }
            }
        }

        Ok(result)
    }

    pub fn is_symmetric(&self, tol: f64) -> bool {
        if self.rows != self.cols {
            return false;
        }
        for i in 0..self.rows {
            for j in (i + 1)..self.cols {
                if (self.get(i, j) - self.get(j, i)).abs() > tol {
                    return false;
                }
            }
        }
        true
    }

    pub fn is_hermitian(&self) -> bool {
        self.is_symmetric(1e-12)
    }

    pub fn is_positive_definite(&self) -> Result<bool, &'static str> {
        match self.cholesky() {
            Ok(_) => Ok(true),
            Err(_) => Ok(false),
        }
    }

    pub fn is_orthogonal(&self, tol: f64) -> bool {
        if self.rows != self.cols {
            return false;
        }
        let I = Matrix::eye(self.rows);
        let t = self.transpose();
        match t.matmul(self) {
            Ok(p) => {
                let diff = p.sub(&I).unwrap();
                diff.data.iter().all(|&x| x.abs() < tol)
            }
            Err(_) => false,
        }
    }

    pub fn is_unitary(&self) -> bool {
        self.is_orthogonal(1e-12)
    }

    pub fn off_diag_norm(&self) -> f64 {
        let mut sum = 0.0;
        for i in 0..self.rows {
            for j in 0..self.cols {
                if i != j {
                    sum += self.get(i, j).powi(2);
                }
            }
        }
        sum.sqrt()
    }
}

// ============================================================================
// Least Squares
// ============================================================================

impl Matrix {
    /// Solve least squares problem min ||Ax - b||^2
    pub fn lstsq(&self, b: &[f64]) -> Result<(Vec<f64>, f64, usize, Vec<f64>), &'static str> {
        if b.len() != self.rows {
            return Err("b length must match matrix rows");
        }

        // Use QR decomposition
        let (q, r) = self.qr_decomp()?;

        // Compute Q^T * b
        let qtb: Vec<f64> = (0..r.cols)
            .map(|j| (0..self.rows).map(|i| q.get(i, j) * b[i]).sum::<f64>())
            .collect();

        // Solve R * x = Q^T * b (upper triangular part)
        let n = r.cols;
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = qtb[i];
            for j in (i + 1)..n {
                sum -= r.get(i, j) * x[j];
            }
            x[i] = sum / r.get(i, i);
        }

        // Compute residual
        let ax: Vec<f64> = (0..self.rows)
            .map(|i| (0..n).map(|j| self.get(i, j) * x[j]).sum::<f64>())
            .collect();
        let residual = ax
            .iter()
            .zip(b.iter())
            .map(|(a, b)| a - b)
            .map(|d| d.powi(2))
            .sum::<f64>()
            .sqrt();

        // Rank
        let rank = r.diag_vec().iter().filter(|&&x| x.abs() > 1e-12).count();

        // Singular values (from SVD)
        let s = self.svd_vals()?;

        Ok((x, residual, rank, s))
    }

    /// Solve least squares via SVD (most numerically stable)
    pub fn lstsq_svd(&self, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        let (u, s, vt) = self.svd()?;
        let n = self.cols;
        let m = self.rows;

        // Compute U^T * b
        let mut utb = vec![0.0; s.len()];
        for i in 0..s.len() {
            utb[i] = (0..m).map(|j| u.get(j, i) * b[j]).sum::<f64>();
        }

        // Divide by singular values
        let tol = s[0] * m as f64 * f64::EPSILON;
        for i in 0..s.len() {
            if s[i] > tol {
                utb[i] /= s[i];
            }
        }

        // Compute V * (S^+ * U^T * b)
        let mut x = vec![0.0; n];
        for i in 0..n {
            for j in 0..s.len() {
                x[i] += vt.get(j, i) * utb[j];
            }
        }

        Ok(x)
    }

    /// Solve least squares via QR
    pub fn lstsq_qr(&self, b: &[f64]) -> Result<Vec<f64>, &'static str> {
        let (x, _, _, _) = self.lstsq(b)?;
        Ok(x)
    }
}

// ============================================================================
// Iterative Solvers
// ============================================================================

impl Matrix {
    /// Jacobi iteration for solving Ax = b
    pub fn jacobi(
        &self,
        b: &[f64],
        x0: Option<&[f64]>,
        max_iter: usize,
        tol: f64,
    ) -> Result<Vec<f64>, &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;
        let x0 = x0.map(|x| x.to_vec()).unwrap_or_else(|| vec![0.0; n]);
        let mut x = x0;

        for _iter in 0..max_iter {
            let mut x_new = vec![0.0; n];

            for i in 0..n {
                let mut sum = b[i];
                for j in 0..n {
                    if i != j {
                        sum -= self.get(i, j) * x[j];
                    }
                }
                let diag = self.get(i, i);
                if diag.abs() < 1e-15 {
                    return Err("Zero diagonal element");
                }
                x_new[i] = sum / diag;
            }

            // Check convergence
            let diff: f64 = x
                .iter()
                .zip(x_new.iter())
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt();
            x = x_new;

            if diff < tol {
                break;
            }
        }

        Ok(x)
    }

    /// Gauss-Seidel iteration
    pub fn gauss_seidel(
        &self,
        b: &[f64],
        x0: Option<&[f64]>,
        max_iter: usize,
        tol: f64,
    ) -> Result<Vec<f64>, &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;
        let x0 = x0.map(|x| x.to_vec()).unwrap_or_else(|| vec![0.0; n]);
        let mut x = x0;

        for _iter in 0..max_iter {
            let mut x_old = x.clone();

            for i in 0..n {
                let mut sum = b[i];
                for j in 0..i {
                    sum -= self.get(i, j) * x[j];
                }
                for j in (i + 1)..n {
                    sum -= self.get(i, j) * x_old[j];
                }
                let diag = self.get(i, i);
                if diag.abs() < 1e-15 {
                    return Err("Zero diagonal element");
                }
                x[i] = sum / diag;
            }

            // Check convergence
            let diff: f64 = x
                .iter()
                .zip(x_old.iter())
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt();
            if diff < tol {
                break;
            }
        }

        Ok(x)
    }

    /// Successive Over-Relaxation (SOR)
    pub fn sor(
        &self,
        b: &[f64],
        omega: f64,
        x0: Option<&[f64]>,
        max_iter: usize,
        tol: f64,
    ) -> Result<Vec<f64>, &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;
        let x0 = x0.map(|x| x.to_vec()).unwrap_or_else(|| vec![0.0; n]);
        let mut x = x0;

        for _iter in 0..max_iter {
            let mut x_old = x.clone();

            for i in 0..n {
                let mut sum = b[i];
                for j in 0..i {
                    sum -= self.get(i, j) * x[j];
                }
                for j in (i + 1)..n {
                    sum -= self.get(i, j) * x_old[j];
                }
                let diag = self.get(i, i);
                if diag.abs() < 1e-15 {
                    return Err("Zero diagonal element");
                }
                let x_gs = sum / diag;
                x[i] = (1.0 - omega) * x_old[i] + omega * x_gs;
            }

            // Check convergence
            let diff: f64 = x
                .iter()
                .zip(x_old.iter())
                .map(|(a, b)| (a - b).powi(2))
                .sum::<f64>()
                .sqrt();
            if diff < tol {
                break;
            }
        }

        Ok(x)
    }

    /// Conjugate Gradient method (for symmetric positive definite systems)
    pub fn conjugate_gradient(
        &self,
        b: &[f64],
        x0: Option<&[f64]>,
        max_iter: usize,
        tol: f64,
    ) -> Result<Vec<f64>, &'static str> {
        if self.rows != self.cols {
            return Err("Matrix must be square");
        }
        let n = self.rows;
        let x0 = x0.map(|x| x.to_vec()).unwrap_or_else(|| vec![0.0; n]);
        let mut x = x0;

        // Compute initial residual r = b - Ax
        let mut r: Vec<f64> = b.to_vec();
        for i in 0..n {
            let axi: f64 = (0..n).map(|j| self.get(i, j) * x[j]).sum();
            r[i] -= axi;
        }

        let mut p = r.clone();
        let mut rs_old = r.iter().map(|&x| x.powi(2)).sum::<f64>();

        for _iter in 0..max_iter {
            // Compute Ap
            let ap: Vec<f64> = (0..n)
                .map(|i| (0..n).map(|j| self.get(i, j) * p[j]).sum::<f64>())
                .collect();

            // Compute step size
            let pap: f64 = p.iter().zip(ap.iter()).map(|(p, ap)| p * ap).sum();
            if pap.abs() < 1e-15 {
                break;
            }
            let alpha = rs_old / pap;

            // Update x and r
            for i in 0..n {
                x[i] += alpha * p[i];
                r[i] -= alpha * ap[i];
            }

            // Check convergence
            let rs_new = r.iter().map(|&x| x.powi(2)).sum::<f64>();
            if rs_new.sqrt() < tol {
                break;
            }

            // Compute beta
            let beta = rs_new / rs_old;

            // Update search direction
            for i in 0..n {
                p[i] = r[i] + beta * p[i];
            }

            rs_old = rs_new;
        }

        Ok(x)
    }

    /// BiCGSTAB (Biconjugate Gradient Stabilized) for general matrices
    pub fn bicgstab(
        &self,
        b: &[f64],
        x0: Option<&[f64]>,
        max_iter: usize,
        tol: f64,
    ) -> Result<Vec<f64>, &'static str> {
        let n = self.rows;
        let x0 = x0.map(|x| x.to_vec()).unwrap_or_else(|| vec![0.0; n]);
        let mut x = x0;

        // Initial residual
        let mut r = vec![0.0; n];
        for i in 0..n {
            let axi: f64 = (0..n).map(|j| self.get(i, j) * x[j]).sum();
            r[i] = b[i] - axi;
        }

        let r0 = r.clone();
        let mut p = vec![0.0; n];
        let mut v = vec![0.0; n];
        let mut s = vec![0.0; n];
        let mut t = vec![0.0; n];

        let mut rs_old = r.iter().map(|&x| x.powi(2)).sum::<f64>();

        for _iter in 0..max_iter {
            // Check convergence
            let residual = r.iter().map(|&x| x.powi(2)).sum::<f64>().sqrt();
            if residual < tol {
                break;
            }

            let beta =
                rs_old / (r0.iter().zip(r.iter()).map(|(r0, r)| r0 * r).sum::<f64>() + 1e-30);

            for i in 0..n {
                p[i] = r[i] + beta * p[i];
            }

            // Compute p_hat via preconditioning (use identity here)
            let p_hat = p.clone();

            // Compute v = A * p_hat
            for i in 0..n {
                v[i] = (0..n).map(|j| self.get(i, j) * p_hat[j]).sum();
            }

            let alpha =
                rs_old / (r0.iter().zip(v.iter()).map(|(r0, v)| r0 * v).sum::<f64>() + 1e-30);

            for i in 0..n {
                s[i] = r[i] - alpha * v[i];
            }

            // Compute t = A * s
            for i in 0..n {
                t[i] = (0..n).map(|j| self.get(i, j) * s[j]).sum();
            }

            let omega = t.iter().zip(s.iter()).map(|(t, s)| t * s).sum::<f64>()
                / (t.iter().map(|x| x.powi(2)).sum::<f64>() + 1e-30);

            for i in 0..n {
                x[i] += alpha * p_hat[i] + omega * s[i];
                r[i] = s[i] - omega * t[i];
            }

            let rs_new = r.iter().map(|x| x.powi(2)).sum::<f64>();
            if rs_new.sqrt() < tol {
                break;
            }

            if omega.abs() < 1e-30 {
                break;
            }

            rs_old = rs_new;
        }

        Ok(x)
    }

    /// GMRES (Generalized Minimal Residual)
    pub fn gmres(
        &self,
        b: &[f64],
        x0: Option<&[f64]>,
        k: usize,
        max_iter: usize,
        tol: f64,
    ) -> Result<Vec<f64>, &'static str> {
        let n = self.rows;
        let x0 = x0.map(|x| x.to_vec()).unwrap_or_else(|| vec![0.0; n]);
        let mut x = x0;

        // Initial residual
        let mut r = vec![0.0; n];
        for i in 0..n {
            let axi: f64 = (0..n).map(|j| self.get(i, j) * x[j]).sum();
            r[i] = b[i] - axi;
        }

        let beta = r.iter().map(|x| x.powi(2)).sum::<f64>().sqrt();

        if beta < tol {
            return Ok(x);
        }

        // Arnoldi iteration
        let mut Q = vec![vec![0.0; n]; k + 1];
        Q[0] = r.iter().map(|&x| x / beta).collect();

        let mut H = vec![vec![0.0; k + 1]; k + 1];

        for j in 0..k {
            // Compute w = A * Q[j]
            let mut w = vec![0.0; n];
            for i in 0..n {
                w[i] = (0..n).map(|l| self.get(i, l) * Q[j][l]).sum();
            }

            for i in 0..=j {
                H[i][j] = (0..n).map(|l| Q[i][l] * w[l]).sum();
                for l in 0..n {
                    w[l] -= H[i][j] * Q[i][l];
                }
            }

            H[j + 1][j] = w.iter().map(|x| x.powi(2)).sum::<f64>().sqrt();

            if H[j + 1][j] < 1e-15 {
                break;
            }

            Q[j + 1] = w.iter().map(|&x| x / H[j + 1][j]).collect();

            // Givens rotation to upper Hessenberg
            for i in 0..j {
                let cs = H[i][j] / (H[i][j].powi(2) + H[i + 1][j].powi(2)).sqrt();
                let sn = -H[i + 1][j] / (H[i][j].powi(2) + H[i + 1][j].powi(2)).sqrt();
                let hi = H[i][j];
                H[i][j] = cs * hi - sn * H[i + 1][j];
                H[i + 1][j] = cs * H[i + 1][j] + sn * hi;
            }

            let r_norm = H[j + 1][j];
            let cs = H[j][j] / (H[j][j].powi(2) + r_norm.powi(2)).sqrt();
            let sn = -r_norm / (H[j][j].powi(2) + r_norm.powi(2)).sqrt();
            H[j][j] = cs * H[j][j] - sn * r_norm;
            H[j + 1][j] = 0.0;

            let e1_beta = vec![beta; j + 2];
            let rotated = e1_beta
                .iter()
                .enumerate()
                .map(|(i, &val)| if i == j + 1 { cs * val } else { val })
                .collect::<Vec<_>>();
            let g = rotated;

            // Check convergence
            let residual = g[j + 1].abs();
            if residual < tol {
                // Solve small system
                let y = Self::solve_upper_triangular_hesse(&H, &g[..j + 1])?;
                for i in 0..n {
                    for jj in 0..=j {
                        x[i] += Q[jj][i] * y[jj];
                    }
                }
                return Ok(x);
            }
        }

        Ok(x)
    }

    fn solve_upper_triangular_hesse(H: &[Vec<f64>], g: &[f64]) -> Result<Vec<f64>, &'static str> {
        let n = g.len();
        let mut y = vec![0.0; n];
        for i in (0..n).rev() {
            let mut sum = g[i];
            for j in (i + 1)..n {
                sum -= H[i][j] * y[j];
            }
            if H[i][i].abs() < 1e-15 {
                y[i] = 0.0;
            } else {
                y[i] = sum / H[i][i];
            }
        }
        Ok(y)
    }
}

// ============================================================================
// Sparse Matrix (COO format)
// ============================================================================

#[derive(Clone, Debug)]
pub struct SparseMatrix {
    pub rows: Vec<usize>,
    pub cols: Vec<usize>,
    pub data: Vec<f64>,
    pub shape: (usize, usize),
}

impl SparseMatrix {
    pub fn sparse_from_coo(
        rows: Vec<usize>,
        cols: Vec<usize>,
        data: Vec<f64>,
        shape: (usize, usize),
    ) -> Self {
        SparseMatrix {
            rows,
            cols,
            data,
            shape,
        }
    }

    pub fn sparse_to_dense(&self) -> Matrix {
        let mut result = Matrix::zeros(self.shape.0, self.shape.1);
        for i in 0..self.data.len() {
            result.set(
                self.rows[i],
                self.cols[i],
                result.get(self.rows[i], self.cols[i]) + self.data[i],
            );
        }
        result
    }

    pub fn sparse_matmul(&self, b: &Matrix) -> Result<Matrix, &'static str> {
        if self.shape.1 != b.rows {
            return Err("Dimension mismatch");
        }

        let mut result = Matrix::zeros(self.shape.0, b.cols);

        for i in 0..self.data.len() {
            let r = self.rows[i];
            let c = self.cols[i];
            let val = self.data[i];
            for j in 0..b.cols {
                let new_val = result.get(r, j) + val * b.get(c, j);
                result.set(r, j, new_val);
            }
        }

        Ok(result)
    }

    pub fn nnz(&self) -> usize {
        self.data.len()
    }
}

// ============================================================================
// Tridiagonal Matrix
// ============================================================================

#[derive(Clone, Debug)]
pub struct Tridiagonal {
    pub a: Vec<f64>, // Lower diagonal (a[0] is unused, a[1] through a[n-1])
    pub b: Vec<f64>, // Main diagonal
    pub c: Vec<f64>, // Upper diagonal (c[0] through c[n-2])
}

impl Tridiagonal {
    pub fn new(a: Vec<f64>, b: Vec<f64>, c: Vec<f64>) -> Self {
        Tridiagonal { a, b, c }
    }

    pub fn from_matrix(m: &Matrix) -> Result<Self, &'static str> {
        if m.rows != m.cols {
            return Err("Matrix must be square");
        }
        let n = m.rows;
        let mut a = vec![0.0; n];
        let mut b = vec![0.0; n];
        let mut c = vec![0.0; n];

        for i in 0..n {
            b[i] = m.get(i, i);
            if i > 0 {
                a[i] = m.get(i, i - 1);
            }
            if i < n - 1 {
                c[i] = m.get(i, i + 1);
            }
        }

        Ok(Tridiagonal { a, b, c })
    }

    pub fn solve(&self, d: &[f64]) -> Result<Vec<f64>, &'static str> {
        Matrix::solve_tridiagonal(&self.a[1..], &self.b, &self.c[..self.c.len() - 1], d)
    }

    pub fn to_dense(&self) -> Matrix {
        let n = self.b.len();
        let mut m = Matrix::zeros(n, n);
        for i in 0..n {
            m.set(i, i, self.b[i]);
            if i > 0 {
                m.set(i, i - 1, self.a[i]);
            }
            if i < n - 1 {
                m.set(i, i + 1, self.c[i]);
            }
        }
        m
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

impl Matrix {
    /// Display matrix with formatting
    pub fn display(&self) -> String {
        if self.data.is_empty() {
            return "[]".to_string();
        }

        let max_widths: Vec<usize> = (0..self.cols)
            .map(|j| {
                (0..self.rows)
                    .map(|i| format!("{:.4}", self.get(i, j)).len())
                    .max()
                    .unwrap_or(0)
            })
            .collect();

        let lines: Vec<String> = (0..self.rows)
            .map(|i| {
                let cells: Vec<String> = (0..self.cols)
                    .map(|j| {
                        format!(
                            "{:>width$}",
                            format!("{:.4}", self.get(i, j)),
                            width = max_widths[j]
                        )
                    })
                    .collect();
                format!("[{}]", cells.join(" "))
            })
            .collect();

        lines.join("\n")
    }

    /// Read matrix from CSV file
    pub fn from_csv(path: &str) -> Result<Self, &'static str> {
        let file = File::open(path).map_err(|_| "Failed to open file")?;
        let reader = BufReader::new(file);

        let mut data = Vec::new();
        let mut rows = 0;
        let mut cols = 0;

        for line in reader.lines() {
            let line = line.map_err(|_| "Failed to read line")?;
            let values: Result<Vec<f64>, _> = line
                .split(',')
                .map(|s| s.trim().parse::<f64>().map_err(|_| "Parse error"))
                .collect();

            match values {
                Ok(row_data) => {
                    if cols == 0 {
                        cols = row_data.len();
                    } else if row_data.len() != cols {
                        return Err("Inconsistent row lengths");
                    }
                    data.extend(row_data);
                    rows += 1;
                }
                Err(_) => return Err("Failed to parse line"),
            }
        }

        Ok(Matrix { data, rows, cols })
    }

    /// Write matrix to CSV file
    pub fn to_csv(&self, path: &str) -> Result<(), &'static str> {
        let mut file = File::create(path).map_err(|_| "Failed to create file")?;

        for i in 0..self.rows {
            let row: Vec<String> = (0..self.cols)
                .map(|j| format!("{}", self.get(i, j)))
                .collect();
            writeln!(file, "{}", row.join(",")).map_err(|_| "Failed to write")?;
        }

        Ok(())
    }

    /// Check equality within tolerance
    pub fn equals(&self, other: &Matrix, tol: f64) -> bool {
        if self.rows != other.rows || self.cols != other.cols {
            return false;
        }
        self.data
            .iter()
            .zip(other.data.iter())
            .all(|(a, b)| (a - b).abs() <= tol)
    }

    /// Create identity matrix
    pub fn identity(n: usize) -> Self {
        Matrix::eye(n)
    }

    /// Create diagonal matrix from vector
    pub fn diagonal(v: &[f64]) -> Self {
        Matrix::diag(v)
    }

    /// Extract upper triangular part
    pub fn triu(&self, k: isize) -> Self {
        let mut result = self.clone();
        for i in 0..self.rows {
            for j in 0..self.cols {
                if j as isize - i as isize <= k {
                    result.set(i, j, 0.0);
                }
            }
        }
        result
    }

    /// Extract lower triangular part
    pub fn tril(&self, k: isize) -> Self {
        let mut result = self.clone();
        for i in 0..self.rows {
            for j in 0..self.cols {
                if j as isize - i as isize >= k {
                    result.set(i, j, 0.0);
                }
            }
        }
        result
    }

    /// Frobenius norm (same as L2 norm)
    pub fn frobenius(&self) -> f64 {
        self.norm_l2()
    }

    /// Matrix with ones on diagonal
    pub fn hadamard_div(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        if self.rows != other.rows || self.cols != other.cols {
            return Err("Dimension mismatch");
        }
        let data: Vec<f64> = self
            .data
            .iter()
            .zip(other.data.iter())
            .map(|(a, b)| a / b)
            .collect();
        Ok(Matrix {
            data,
            rows: self.rows,
            cols: self.cols,
        })
    }

    /// Hadamard product (element-wise)
    pub fn hadamard_mul(&self, other: &Matrix) -> Result<Matrix, &'static str> {
        self.mul(other)
    }
}

impl fmt::Display for Matrix {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}", self.display())
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matrix_creation() {
        let m = Matrix::eye(3);
        assert_eq!(m.get(0, 0), 1.0);
        assert_eq!(m.get(1, 1), 1.0);
        assert_eq!(m.get(0, 1), 0.0);

        let zeros = Matrix::zeros(2, 3);
        assert_eq!(zeros.rows, 2);
        assert_eq!(zeros.cols, 3);
        assert_eq!(zeros.data.iter().all(|&x| x == 0.0), true);
    }

    #[test]
    fn test_matrix_operations() {
        let a = Matrix::from_nested(&[&[1.0, 2.0], &[3.0, 4.0]]).unwrap();
        let b = Matrix::from_nested(&[&[5.0, 6.0], &[7.0, 8.0]]).unwrap();

        let sum = a.add(&b).unwrap();
        assert_eq!(sum.get(0, 0), 6.0);
        assert_eq!(sum.get(1, 1), 12.0);

        let product = a.matmul(&b).unwrap();
        assert_eq!(product.get(0, 0), 19.0);
        assert_eq!(product.get(0, 1), 22.0);
    }

    #[test]
    fn test_lu_decomp() {
        let a = Matrix::from_nested(&[&[4.0, 3.0], &[6.0, 3.0]]).unwrap();
        let (l, u, p) = a.lu_decomp().unwrap();

        // Verify A = P^T * L * U
        let lu = l.matmul(&u).unwrap();
        let mut perm = Matrix::eye(3);
        for i in 0..2 {
            perm.set(p[i], i, 1.0);
        }
        let reconstructed = perm.transpose().matmul(&lu).unwrap();

        for i in 0..2 {
            for j in 0..2 {
                assert!((reconstructed.get(i, j) - a.get(i, j)).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_cholesky() {
        let a = Matrix::from_nested(&[&[4.0, 2.0], &[2.0, 5.0]]).unwrap();
        let l = a.cholesky().unwrap();

        // Verify A = L * L^T
        let lt = l.transpose();
        let reconstructed = l.matmul(&lt).unwrap();

        for i in 0..2 {
            for j in 0..2 {
                assert!((reconstructed.get(i, j) - a.get(i, j)).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_solve() {
        let a = Matrix::from_nested(&[&[4.0, 3.0], &[6.0, 3.0]]).unwrap();
        let b = vec![10.0, 12.0];
        let x = a.solve(&b).unwrap();

        // Verify Ax = b
        let ax = vec![
            a.get(0, 0) * x[0] + a.get(0, 1) * x[1],
            a.get(1, 0) * x[0] + a.get(1, 1) * x[1],
        ];

        assert!((ax[0] - b[0]).abs() < 1e-8);
        assert!((ax[1] - b[1]).abs() < 1e-8);
    }

    #[test]
    fn test_determinant() {
        let m = Matrix::from_nested(&[&[1.0, 2.0], &[3.0, 4.0]]).unwrap();
        let det = m.det().unwrap();
        assert!((det - (-2.0)).abs() < 1e-10);
    }

    #[test]
    fn test_inverse() {
        let a = Matrix::from_nested(&[&[4.0, 7.0], &[2.0, 6.0]]).unwrap();
        let a_inv = a.inv().unwrap();

        // Verify A * A^-1 = I
        let product = a.matmul(&a_inv).unwrap();
        let identity = Matrix::eye(2);

        for i in 0..2 {
            for j in 0..2 {
                assert!((product.get(i, j) - identity.get(i, j)).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn test_svd() {
        let a = Matrix::from_nested(&[&[1.0, 2.0], &[3.0, 4.0], &[5.0, 6.0]]).unwrap();
        let (u, s, vt) = a.svd().unwrap();

        // Verify A = U * S * V^T
        let s_diag = Matrix::diag(&s);
        let reconstructed = u.matmul(&s_diag).unwrap().matmul(&vt).unwrap();

        for i in 0..3 {
            for j in 0..2 {
                assert!((reconstructed.get(i, j) - a.get(i, j)).abs() < 1e-8);
            }
        }
    }

    #[test]
    fn test_qr() {
        let a = Matrix::from_nested(&[&[1.0, 1.0], &[1.0, 2.0], &[1.0, 3.0]]).unwrap();
        let (q, r) = a.qr_decomp().unwrap();

        // Verify Q is orthogonal
        let qqt = q.matmul(&q.transpose()).unwrap();
        let identity = Matrix::eye(3);
        for i in 0..3 {
            for j in 0..3 {
                assert!((qqt.get(i, j) - identity.get(i, j)).abs() < 1e-10);
            }
        }

        // Verify A = QR
        let reconstructed = q.matmul(&r).unwrap();
        for i in 0..3 {
            for j in 0..2 {
                assert!((reconstructed.get(i, j) - a.get(i, j)).abs() < 1e-10);
            }
        }
    }

    #[test]
    fn test_tridiagonal_solve() {
        let a = vec![1.0, 1.0];
        let b = vec![4.0, 4.0, 4.0];
        let c = vec![1.0, 1.0];
        let d = vec![2.0, 5.0, 6.0];

        let x = Matrix::solve_tridiagonal(&a, &b, &c, &d).unwrap();

        // Verify solution
        assert!((4.0 * x[0] + 1.0 * x[1] - 2.0).abs() < 1e-8);
        assert!((1.0 * x[0] + 4.0 * x[1] + 1.0 * x[2] - 5.0).abs() < 1e-8);
        assert!((1.0 * x[1] + 4.0 * x[2] - 6.0).abs() < 1e-8);
    }

    #[test]
    fn test_conjugate_gradient() {
        // SPD matrix
        let a = Matrix::from_nested(&[&[4.0, 1.0], &[1.0, 3.0]]).unwrap();
        let b = vec![1.0, 2.0];

        let x = a.conjugate_gradient(&b, None, 100, 1e-10).unwrap();

        // Verify solution
        let ax = vec![
            a.get(0, 0) * x[0] + a.get(0, 1) * x[1],
            a.get(1, 0) * x[0] + a.get(1, 1) * x[1],
        ];

        assert!((ax[0] - b[0]).abs() < 1e-6);
        assert!((ax[1] - b[1]).abs() < 1e-6);
    }

    #[test]
    fn test_eig_sym() {
        let a = Matrix::from_nested(&[&[4.0, 1.0], &[1.0, 3.0]]).unwrap();
        let (eigenvalues, _) = a.eig_sym().unwrap();

        // For a 2x2 symmetric matrix, eigenvalues should sum to trace
        let trace = a.trace().unwrap();
        let eig_sum: f64 = eigenvalues.iter().sum();
        assert!((eig_sum - trace).abs() < 1e-8);
    }
}
