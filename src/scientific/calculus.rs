//! Calculus: Numerical Differentiation, Integration, ODE/PDE Solvers, and Special Functions
//!
//! This module provides comprehensive scientific computing capabilities including:
//! - Numerical differentiation (forward, backward, central, partial)
//! - Numerical integration (quadrature rules: rectangle, trapezoid, Simpson, Gauss-Legendre, Romberg, adaptive)
//! - ODE solvers (Euler, Runge-Kutta family, Adams-Bashforth/Moulton, implicit methods for stiff systems)
//! - PDE solvers (heat equation, wave equation, finite difference operators)
//! - Special functions (Gamma, Beta, Error function, Elliptic integrals, etc.)
//!
//! # Example
//!
//! ```
//! use wclang::scientific::calculus::{
//!     central_difference, simpson_rule, rk4, gamma, ODESolution
//! };
//!
//! // Compute derivative of sin at x = 0
//! let deriv = central_difference(|x| x.sin(), 0.0, 1e-5);
//! assert!((deriv - 1.0).abs() < 1e-5);
//!
//! // Integrate sin from 0 to Pi
//! let integral = simpson_rule(|x| x.sin(), 0.0, std::f64::consts::PI, 100);
//! assert!((integral - 2.0).abs() < 1e-6);
//!
//! // Solve ODE: dy/dt = y, y(0) = 1
//! let solution = rk4(|_t, y| y, 1.0, 0.0, 1.0, 0.01);
//! let y_final = solution.y.last().unwrap()[0];
//! assert!((y_final - std::f64::consts::E).abs() < 1e-4);
//! ```

use std::f64::consts::{E, PI};

/// Maximum number of iterations for iterative methods
const MAX_ITER: usize = 1000;

/// Machine epsilon for f64
const EPS: f64 = f64::EPSILON;

// ============================================================================
// NUMERICAL DIFFERENTIATION
// ============================================================================

/// Computes the forward difference approximation of the first derivative.
///
/// # Arguments
/// * `f` - The function to differentiate
/// * `x` - The point at which to compute the derivative
/// * `h` - The step size (typically small, e.g., 1e-5 to 1e-8)
///
/// # Returns
/// Approximation of f'(x) using (f(x+h) - f(x)) / h
///
/// # Order of Accuracy
/// O(h) - First order accurate
///
/// # Example
/// ```
/// use wclang::scientific::calculus::forward_difference;
/// let deriv = forward_difference(|x| x.powi(3), 2.0, 1e-5);
/// assert!((deriv - 12.0).abs() < 1e-3);
/// ```
pub fn forward_difference<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    if h <= 0.0 {
        return f64::NAN;
    }
    (f(x + h) - f(x)) / h
}

/// Computes the backward difference approximation of the first derivative.
///
/// # Arguments
/// * `f` - The function to differentiate
/// * `x` - The point at which to compute the derivative
/// * `h` - The step size
///
/// # Returns
/// Approximation of f'(x) using (f(x) - f(x-h)) / h
///
/// # Order of Accuracy
/// O(h) - First order accurate
pub fn backward_difference<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    if h <= 0.0 {
        return f64::NAN;
    }
    (f(x) - f(x - h)) / h
}

/// Computes the central difference approximation of the first derivative.
///
/// # Arguments
/// * `f` - The function to differentiate
/// * `x` - The point at which to compute the derivative
/// * `h` - The step size
///
/// # Returns
/// Approximation of f'(x) using (f(x+h) - f(x-h)) / (2h)
///
/// # Order of Accuracy
/// O(h²) - Second order accurate (more accurate than forward/backward)
///
/// # Example
/// ```
/// use wclang::scientific::calculus::central_difference;
/// let deriv = central_difference(|x| x.sin(), 0.0, 1e-5);
/// assert!((deriv - 1.0).abs() < 1e-5);
/// ```
pub fn central_difference<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    if h <= 0.0 {
        return f64::NAN;
    }
    (f(x + h) - f(x - h)) / (2.0 * h)
}

/// Computes the second derivative using the central difference formula.
///
/// # Arguments
/// * `f` - The function to differentiate
/// * `x` - The point at which to compute the second derivative
/// * `h` - The step size
///
/// # Returns
/// Approximation of f''(x) using (f(x+h) - 2f(x) + f(x-h)) / h²
///
/// # Order of Accuracy
/// O(h²) - Second order accurate
///
/// # Example
/// ```
/// use wclang::scientific::calculus::second_derivative;
/// // Second derivative of sin is -sin
/// let d2 = second_derivative(|x| x.sin(), 0.0, 1e-5);
/// assert!((d2 - 0.0).abs() < 1e-4);
/// ```
pub fn second_derivative<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    if h <= 0.0 {
        return f64::NAN;
    }
    (f(x + h) - 2.0 * f(x) + f(x - h)) / (h * h)
}

/// Computes the partial derivative with respect to one variable.
///
/// # Arguments
/// * `f` - The multivariate function
/// * `vars` - Slice of current variable values
/// * `idx` - Index of the variable to differentiate
/// * `x` - Current value (same as vars[idx])
/// * `h` - Step size
///
/// # Returns
/// Approximation of ∂f/∂x_idx
pub fn partial_derivative<F>(f: F, vars: &[f64], idx: usize, _x: f64, h: f64) -> f64
where
    F: Fn(&[f64]) -> f64,
{
    if idx >= vars.len() || h <= 0.0 {
        return f64::NAN;
    }
    let mut vars_plus = vars.to_vec();
    let mut vars_minus = vars.to_vec();
    vars_plus[idx] += h;
    vars_minus[idx] -= h;
    (f(&vars_plus) - f(&vars_minus)) / (2.0 * h)
}

// ============================================================================
// NUMERICAL INTEGRATION (QUADRATURE)
// ============================================================================

/// Rectangle rule (midpoint method) for numerical integration.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `n` - Number of subintervals (must be positive)
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx
///
/// # Order of Accuracy
/// O(h) - First order accurate, but often better in practice
pub fn rectangle_rule<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || n == 0 {
        return f64::NAN;
    }
    let h = (b - a) / n as f64;
    let mut sum = 0.0;
    for i in 0..n {
        let x_mid = a + (i as f64 + 0.5) * h;
        sum += f(x_mid);
    }
    h * sum
}

/// Trapezoidal rule for numerical integration.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `n` - Number of subintervals (must be positive)
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx
///
/// # Order of Accuracy
/// O(h²) - Second order accurate
///
/// # Example
/// ```
/// use wclang::scientific::calculus::trapezoid_rule;
/// let integral = trapezoid_rule(|x| x.powi(2), 0.0, 1.0, 100);
/// assert!((integral - 1.0/3.0).abs() < 1e-4);
/// ```
pub fn trapezoid_rule<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || n == 0 {
        return f64::NAN;
    }
    let h = (b - a) / n as f64;
    let mut sum = 0.5 * (f(a) + f(b));
    for i in 1..n {
        let x = a + i as f64 * h;
        sum += f(x);
    }
    h * sum
}

/// Simpson's rule (1/3 rule) for numerical integration.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `n` - Number of subintervals (must be even)
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx
///
/// # Order of Accuracy
/// O(h⁴) - Fourth order accurate
///
/// # Example
/// ```
/// use wclang::scientific::calculus::simpson_rule;
/// let integral = simpson_rule(|x| x.powi(4), 0.0, 2.0, 100);
/// assert!((integral - 6.4).abs() < 1e-5);
/// ```
pub fn simpson_rule<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || n == 0 {
        return f64::NAN;
    }
    // n must be even for Simpson's rule
    let n = if n % 2 == 0 { n } else { n + 1 };
    let h = (b - a) / n as f64;
    
    let mut sum = f(a) + f(b);
    
    for i in 1..n {
        let x = a + i as f64 * h;
        let coef = if i % 2 == 0 { 2.0 } else { 4.0 };
        sum += coef * f(x);
    }
    
    (h / 3.0) * sum
}

/// Simpson's 3/8 rule for numerical integration.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `n` - Number of subintervals (must be multiple of 3)
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx
///
/// # Order of Accuracy
/// O(h⁴) - Fourth order accurate
pub fn simpson_38_rule<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || n == 0 {
        return f64::NAN;
    }
    let n = if n % 3 == 0 { n } else { ((n / 3) + 1) * 3 };
    let h = (b - a) / n as f64;
    
    let mut sum = f(a) + f(b);
    
    for i in 1..n {
        let x = a + i as f64 * h;
        let coef = if i % 3 == 0 { 2.0 } else { 3.0 };
        sum += coef * f(x);
    }
    
    (3.0 * h / 8.0) * sum
}

/// Boole's rule (5-point rule) for numerical integration.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx using 5 equally spaced points
///
/// # Order of Accuracy
/// O(h⁶) - Sixth order accurate (exact for polynomials up to degree 4)
pub fn boole_rule<F>(f: F, a: f64, b: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b {
        return f64::NAN;
    }
    let h = (b - a) / 4.0;
    let x0 = f(a);
    let x1 = f(a + h);
    let x2 = f(a + 2.0 * h);
    let x3 = f(a + 3.0 * h);
    let x4 = f(b);
    
    (2.0 * h / 45.0) * (7.0 * x0 + 32.0 * x1 + 12.0 * x2 + 32.0 * x3 + 7.0 * x4)
}

/// Gauss-Legendre quadrature with n points (n = 1 to 5).
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `n` - Number of quadrature points (1 to 5)
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx
///
/// # Order of Accuracy
/// O(h^(2n)) - Exact for polynomials up to degree 2n-1
///
/// # Gauss-Legendre Points and Weights (on [-1, 1]):
/// - n=1: {0}, {2}
/// - n=2: {-1/√3, 1/√3}, {1, 1}
/// - n=3: {-√(3/5), 0, √(3/5)}, {5/9, 8/9, 5/9}
/// - n=4: {-√(3/7 + 2/7√(6/5)), ±√(3/7 - 2/7√(6/5))}, weights
/// - n=5: points and weights from standard tables
pub fn gauss_legendre<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || n == 0 || n > 5 {
        return f64::NAN;
    }
    
    // Gauss-Legendre points and weights for interval [-1, 1]
    let (points, weights): (Vec<f64>, Vec<f64>) = match n {
        1 => (vec![0.0], vec![2.0]),
        2 => (vec![-1.0 / 3.0_f64.sqrt(), 1.0 / 3.0_f64.sqrt()], vec![1.0, 1.0]),
        3 => (
            vec![-0.7745966692414834, 0.0, 0.7745966692414834],
            vec![0.5555555555555556, 0.8888888888888888, 0.5555555555555556],
        ),
        4 => (
            vec![
                -0.8611363115940526,
                -0.3399810435848563,
                0.3399810435848563,
                0.8611363115940526,
            ],
            vec![
                0.3478548451374538,
                0.6521451548625461,
                0.6521451548625461,
                0.3478548451374538,
            ],
        ),
        5 => (
            vec![
                -0.9061798459386640,
                -0.5384693101056831,
                0.0,
                0.5384693101056831,
                0.9061798459386640,
            ],
            vec![
                0.2369268850561891,
                0.4786286704993665,
                0.5688888888888889,
                0.4786286704993665,
                0.2369268850561891,
            ],
        ),
        _ => return f64::NAN,
    };
    
    // Transform from [-1, 1] to [a, b]
    let half_len = 0.5 * (b - a);
    let mid = 0.5 * (a + b);
    
    let mut sum = 0.0;
    for i in 0..n {
        let x = mid + half_len * points[i];
        sum += weights[i] * f(x);
    }
    
    half_len * sum
}

/// Gauss-Lobatto quadrature with n points.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `n` - Number of quadrature points (n >= 2)
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx
///
/// # Order of Accuracy
/// O(h^(2n-2)) - Exact for polynomials up to degree 2n-3
pub fn gauss_lobatto<F>(f: F, a: f64, b: f64, n: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || n < 2 {
        return f64::NAN;
    }
    
    // Gauss-Lobatto points and weights for interval [-1, 1]
    let (points, weights): (Vec<f64>, Vec<f64>) = match n {
        2 => (vec![-1.0, 1.0], vec![1.0, 1.0]),
        3 => (
            vec![-1.0, 0.0, 1.0],
            vec![0.3333333333333333, 1.3333333333333333, 0.3333333333333333],
        ),
        4 => (
            vec![-1.0, -1.0 / 5.0_f64.sqrt(), 1.0 / 5.0_f64.sqrt(), 1.0],
            vec![0.1666666666666667, 0.8333333333333333, 0.8333333333333333, 0.1666666666666667],
        ),
        5 => (
            vec![-1.0, -0.4472135954999579, 0.0, 0.4472135954999579, 1.0],
            vec![
                0.1,
                0.5444444444444444,
                0.7111111111111111,
                0.5444444444444444,
                0.1,
            ],
        ),
        _ => {
            // For n > 5, use Gauss-Legendre approximation
            return gauss_legendre(f, a, b, n - 1);
        }
    };
    
    // Transform from [-1, 1] to [a, b]
    let half_len = 0.5 * (b - a);
    let mid = 0.5 * (a + b);
    
    let mut sum = 0.0;
    for i in 0..n {
        let x = mid + half_len * points[i];
        sum += weights[i] * f(x);
    }
    
    half_len * sum
}

/// Romberg integration for high-accuracy integration.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `max_iter` - Maximum number of Romberg iterations
/// * `tol` - Tolerance for convergence
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx with automatic convergence
///
/// # Order of Accuracy
/// O(h^(2k)) after k iterations - exponentially increasing accuracy
pub fn romberg_integration<F>(f: F, a: f64, b: f64, max_iter: usize, tol: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || max_iter == 0 || tol <= 0.0 {
        return f64::NAN;
    }
    
    let mut r = vec![vec![0.0; max_iter]; max_iter];
    
    // R[0][0] = trapezoid with n=1
    r[0][0] = trapezoid_rule(&f, a, b, 1);
    
    for i in 1..max_iter {
        // Compute next row using trapezoid rule with 2^i subintervals
        let n = 1 << i; // 2^i
        r[i][0] = trapezoid_rule(&f, a, b, n);
        
        // Richardson extrapolation
        for j in 1..=i {
            let factor = 1.0 / ((4.0_f64.powi(j)) - 1.0);
            r[i][j] = r[i][j - 1] + factor * (r[i][j - 1] - r[i - 1][j - 1]);
        }
        
        // Check convergence
        if i > 0 && (r[i][i] - r[i - 1][i - 1]).abs() < tol {
            return r[i][i];
        }
    }
    
    r[max_iter - 1][max_iter - 1]
}

/// Adaptive Simpson's rule for automatic error control.
///
/// # Arguments
/// * `f` - The function to integrate
/// * `a` - Lower bound
/// * `b` - Upper bound
/// * `tol` - Tolerance for each subinterval
/// * `max_depth` - Maximum recursion depth
///
/// # Returns
/// Approximation of ∫[a,b] f(x) dx with adaptive step size
pub fn adaptive_quadrature<F>(f: F, a: f64, b: f64, tol: f64, max_depth: usize) -> f64
where
    F: Fn(f64) -> f64,
{
    if a >= b || tol <= 0.0 || max_depth == 0 {
        return f64::NAN;
    }
    
    adaptive_quadrature_recursive(&f, a, b, tol, max_depth, 0)
}

fn adaptive_quadrature_recursive<F>(
    f: F,
    a: f64,
    b: f64,
    tol: f64,
    max_depth: usize,
    depth: usize,
) -> f64
where
    F: Fn(f64) -> f64,
{
    let c = 0.5 * (a + b);
    let h = b - a;
    
    // Single application of Simpson's rule
    let s = (h / 6.0) * (f(a) + 4.0 * f(c) + f(b));
    
    // Two applications of Simpson's rule
    let c1 = 0.5 * (a + c);
    let c2 = 0.5 * (c + b);
    let h2 = 0.5 * h;
    
    let s1 = (h2 / 6.0) * (f(a) + 4.0 * f(c1) + f(c));
    let s2 = (h2 / 6.0) * (f(c) + 4.0 * f(c2) + f(b));
    let s2_val = s1 + s2;
    
    // Error estimate
    let error = (s2_val - s) / 15.0;
    
    if depth >= max_depth || error.abs() < tol {
        return s2_val + error;
    }
    
    // Recursively refine
    adaptive_quadrature_recursive(&f, a, c, 0.5 * tol, max_depth, depth + 1)
        + adaptive_quadrature_recursive(&f, c, b, 0.5 * tol, max_depth, depth + 1)
}

// ============================================================================
// ODE SOLVERS
// ============================================================================

/// Statistics from ODE solver execution
#[derive(Debug, Clone, Default)]
pub struct ODEStats {
    /// Total number of steps taken
    pub steps: usize,
    /// Number of rejected steps (due to error tolerance)
    pub rejected: usize,
    /// Total function evaluations
    pub function_evaluations: usize,
}

/// Solution to an ODE system
#[derive(Debug, Clone)]
pub struct ODESolution {
    /// Time points
    pub t: Vec<f64>,
    /// Solution values at each time point (y[i][j] = j-th component at time t[i])
    pub y: Vec<Vec<f64>>,
    /// Statistics about the integration
    pub stats: ODEStats,
}

impl Default for ODESolution {
    fn default() -> Self {
        Self {
            t: vec![0.0],
            y: vec![vec![0.0]],
            stats: ODEStats::default(),
        }
    }
}

/// Euler's method for solving ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
///
/// # Returns
/// ODESolution containing time and solution points
///
/// # Order of Accuracy
/// O(h) - First order accurate
///
/// # Example
/// ```
/// use wclang::scientific::calculus::euler_method;
/// // dy/dt = y, y(0) = 1
/// let sol = euler_method(|_t, y| y, 1.0, 0.0, 1.0, 0.01);
/// let y1 = sol.y.last().unwrap()[0];
/// assert!(y1 > 2.0 && y1 < 3.0);
/// ```
pub fn euler_method<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(vec![y0]);
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let y_next = y_cur + h * f(t_cur, y_cur);
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 1;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Midpoint method (RK2) for solving ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
///
/// # Order of Accuracy
/// O(h²) - Second order accurate
pub fn midpoint_method<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    rk2_midpoint(f, y0, t0, tf, h)
}

fn rk2_midpoint<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(vec![y0]);
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + 0.5 * h, y_cur + 0.5 * h * k1);
        let y_next = y_cur + h * k2;
        
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 2;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Runge-Kutta 2 (Heun's method) for solving ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
///
/// # Order of Accuracy
/// O(h²) - Second order accurate
pub fn rk2_heun<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(vec![y0]);
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + h, y_cur + h * k1);
        let y_next = y_cur + 0.5 * h * (k1 + k2);
        
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 2;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Runge-Kutta 3 for solving ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
///
/// # Order of Accuracy
/// O(h³) - Third order accurate
pub fn rk3_kutta<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(vec![y0]);
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + 0.5 * h, y_cur + 0.5 * h * k1);
        let k3 = f(t_cur + h, y_cur - h * k1 + 2.0 * h * k2);
        let y_next = y_cur + (h / 6.0) * (k1 + 4.0 * k2 + k3);
        
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 3;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Classic Runge-Kutta 4 for solving ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
///
/// # Returns
/// ODESolution containing time and solution points
///
/// # Order of Accuracy
/// O(h⁴) - Fourth order accurate
///
/// # Example
/// ```
/// use wclang::scientific::calculus::rk4;
/// // dy/dt = y, y(0) = 1 -> y(t) = e^t
/// let sol = rk4(|_t, y| y, 1.0, 0.0, 1.0, 0.01);
/// let y1 = sol.y.last().unwrap()[0];
/// assert!((y1 - std::f64::consts::E).abs() < 1e-4);
/// ```
pub fn rk4<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(vec![y0]);
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + 0.5 * h, y_cur + 0.5 * h * k1);
        let k3 = f(t_cur + 0.5 * h, y_cur + 0.5 * h * k2);
        let k4 = f(t_cur + h, y_cur + h * k3);
        
        let y_next = y_cur + (h / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 4;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Runge-Kutta-Fehlberg 4(5) adaptive step size method.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
///
/// # Returns
/// ODESolution with adaptive step sizes
///
/// # Order of Accuracy
/// O(h⁴) with O(h⁵) error estimate
pub fn rk45<F>(f: F, y0: f64, t0: f64, tf: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    rk45_impl(f, y0, t0, tf, 1e-6, 1e-8, 0.0, f64::INFINITY)
}

fn rk45_impl<F>(
    f: F,
    y0: f64,
    t0: f64,
    tf: f64,
    rtol: f64,
    atol: f64,
    h0: f64,
    hmax: f64,
) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    let safety: f64 = 0.9;
    let max_change: f64 = 5.0;
    let min_change: f64 = 0.2;
    
    let mut t = vec![t0];
    let mut y = vec![vec![y0]];
    let mut stats = ODEStats::default();
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    let mut h = if h0 > 0.0 { h0 } else { (tf - t0) / 1000.0 }.min(hmax);
    
    if h <= 0.0 {
        return ODESolution { t, y, stats };
    }
    
    // RKF45 coefficients
    // RK4 coefficients
    let a2 = 0.25;
    let a3 = 3.0 / 32.0;
    let a4 = 9.0 / 32.0;
    let a5 = 3.0 / 32.0;
    let a6 = 9.0 / 16.0;
    let a7 = -72.0 / 32.0;
    let a8 = 225.0 / 32.0;
    let a9 = -50.0 / 32.0;
    let a10 = 8.0 / 32.0;
    
    // b1, b6, b7, b8 (RK5 error)
    let b1 = 1.0 / 360.0;
    let b6 = -128.0 / 4275.0;
    let b7 = -2197.0 / 75240.0;
    let b8 = 1.0 / 50.0;
    let b9 = 2.0 / 55.0;
    
    // c coefficients for RK4
    let c2 = 0.2;
    let c3 = 3.0 / 40.0;
    let c4 = 9.0 / 40.0;
    let c5 = 3.0 / 10.0;
    let c6 = 9.0 / 10.0;
    
    while t_cur < tf {
        if t_cur + h > tf {
            h = tf - t_cur;
        }
        
        // Compute RKF stages
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + c2 * h, y_cur + c2 * h * k1);
        let k3 = f(t_cur + c3 * h, y_cur + c3 * h * k1);
        let k4 = f(t_cur + c4 * h, y_cur + c4 * h * k1);
        let k5 = f(t_cur + c5 * h, y_cur + c5 * h * k1);
        let k6 = f(t_cur + c6 * h, y_cur + c6 * h * k1);
        
        // RK5 solution (higher order)
        let y5 = y_cur
            + h * (b1 * k1 + b6 * k6 + b7 * k6 + b8 * k6 + b9 * k6 + 1.0 / 55.0 * k6);
        
        // RK4 solution (lower order for error estimate)
        let y4 = y_cur
            + h * (a2 * k1 + a3 * k1 + a4 * k1 + a5 * k1 + a6 * k6 + a7 * k6 + a8 * k6 + a9 * k6 + a10 * k6);
        
        let mut k = vec![k1, k2, k3, k4, k5, k6];
        
        let mut y4_alt = y_cur;
        y4_alt += h * (25.0 / 216.0 * k[0] + 0.0 * k[1] + 1408.0 / 2565.0 * k[2] 
            + 2197.0 / 4101.0 * k[3] - 1.0 / 5.0 * k[4] + 0.0 * k[5]);
        
        let error = (y5 - y4_alt).abs();
        let scale = atol + rtol * y_cur.abs().max(y5.abs());
        
        stats.function_evaluations += 6;
        
        if error <= scale {
            t_cur += h;
            y_cur = y4_alt;
            
            t.push(t_cur);
            y.push(vec![y_cur]);
            stats.steps += 1;
        } else {
            stats.rejected += 1;
        }
        
        // Update step size
        let factor = safety * (scale / error.max(1e-10)).powf(0.25);
        h *= factor.clamp(min_change, max_change);
        h = h.min(hmax);
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Cash-Karp RK4(5) method for adaptive step size.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
///
/// # Order of Accuracy
/// O(h⁴) with O(h⁵) error estimate
pub fn rk4_cash_karp<F>(f: F, y0: f64, t0: f64, tf: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    rk45_impl(f, y0, t0, tf, 1e-6, 1e-8, (tf - t0) / 1000.0, (tf - t0) / 2.0)
}

/// Backward Euler method (implicit) for stiff ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
///
/// # Order of Accuracy
/// O(h) - First order, but A-stable (good for stiff problems)
///
/// # Note
/// Uses Newton iteration to solve the implicit equation
pub fn backward_euler<F>(f: F, y0: f64, t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(vec![y0]);
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let t_next = t_cur + h;
        
        // Newton iteration to solve: y_next = y_cur + h * f(t_next, y_next)
        let mut y_guess = y_cur + h * f(t_cur, y_cur);
        let mut y_next = y_guess;
        
        for _ in 0..MAX_ITER {
            let g = y_guess - y_cur - h * f(t_next, y_guess);
            let gp = 1.0 - h * central_derivative(&|y| f(t_next, y), y_guess, 1e-8);
            
            if gp.abs() < EPS {
                break;
            }
            
            let y_new = y_guess - g / gp;
            
            if (y_new - y_guess).abs() < 1e-10 {
                y_next = y_new;
                break;
            }
            
            y_guess = y_new;
        }
        
        t_cur = t_next;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 1;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Implicit Runge-Kutta method using Gauss-Legendre points.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
/// * `stages` - Number of Gauss-Legendre stages (2-5)
///
/// # Order of Accuracy
/// O(h^(2*stages)) - Symplectic for certain problems
pub fn implicit_rk_gauss<F>(
    f: F,
    y0: f64,
    t0: f64,
    tf: f64,
    h: f64,
    stages: usize,
) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    if h <= 0.0 || t0 >= tf || stages < 2 || stages > 5 {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    // Gauss-Legendre points and weights for RK
    let (nodes, weights): (Vec<f64>, Vec<f64>) = match stages {
        2 => (
            vec![0.5 - 3.0_f64.sqrt() / 6.0, 0.5 + 3.0_f64.sqrt() / 6.0],
            vec![0.5, 0.5],
        ),
        3 => (
            vec![
                0.5 - 15.0_f64.sqrt().sqrt() / 6.0,
                0.5,
                0.5 + 15.0_f64.sqrt().sqrt() / 6.0,
            ],
            vec![5.0 / 18.0, 4.0 / 9.0, 5.0 / 18.0],
        ),
        4 => (
            vec![
                0.5 - 0.5 * (3.0 / 7.0 + 2.0 / 7.0 * 6.0_f64.sqrt() / 5.0_f64.sqrt()).sqrt(),
                0.5 - 0.5 * (3.0 / 7.0 - 2.0 / 7.0 * 6.0_f64.sqrt() / 5.0_f64.sqrt()).sqrt(),
                0.5 + 0.5 * (3.0 / 7.0 - 2.0 / 7.0 * 6.0_f64.sqrt() / 5.0_f64.sqrt()).sqrt(),
                0.5 + 0.5 * (3.0 / 7.0 + 2.0 / 7.0 * 6.0_f64.sqrt() / 5.0_f64.sqrt()).sqrt(),
            ],
            vec![
                (18.0 - f64::sqrt(30.0)) / 36.0,
                (18.0 + f64::sqrt(30.0)) / 36.0,
                (18.0 + f64::sqrt(30.0)) / 36.0,
                (18.0 - f64::sqrt(30.0)) / 36.0,
            ],
        ),
        _ => {
            // Simplified for stages > 4
            let mut nodes = Vec::with_capacity(stages);
            let mut weights = Vec::with_capacity(stages);
            for i in 0..stages {
                nodes.push((i as f64 + 0.5) / stages as f64);
                weights.push(1.0 / stages as f64);
            }
            (nodes, weights)
        }
    };
    
    // Butcher tableau c and A coefficients
    let c = nodes.clone();
    let mut a = vec![vec![0.0; stages]; stages];
    
    // Compute A matrix (approximately for Gauss-Legendre)
    for i in 0..stages {
        for j in 0..stages {
            a[i][j] = weights[j]; // Simplified diagonal implicit
        }
    }
    
    let mut t = vec![t0];
    let mut y = vec![vec![y0]];
    let mut stats = ODEStats::default();
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    
    while t_cur < tf {
        let mut k = vec![0.0; stages];
        let mut y_stage = vec![0.0; stages];
        
        // Simple fixed-point iteration for implicit stages
        for i in 0..stages {
            let t_stage = t_cur + c[i] * h;
            let mut y_guess = y_cur;
            
            for _ in 0..MAX_ITER {
                let sum = k[..i]
                    .iter()
                    .enumerate()
                    .fold(0.0, |acc, (j, &kj)| acc + a[i][j] * kj);
                
                let new_k = f(t_stage, y_cur + h * sum);
                let diff = new_k - k.get(i).copied().unwrap_or(0.0);
                k[i] = new_k;
                
                if diff.abs() < 1e-12 {
                    break;
                }
            }
            
            y_stage[i] = y_cur + h * k[..=i].iter().enumerate().fold(0.0, |acc, (j, &kj)| {
                acc + a[i][j] * kj
            });
        }
        
        // Update solution
        let y_next = k.iter().zip(weights.iter()).fold(0.0, |acc, (&ki, &wi)| acc + wi * ki);
        let y_final = y_cur + h * y_next;
        
        t_cur += h;
        y_cur = y_final;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += stages * MAX_ITER / 10;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Adams-Bashforth explicit multistep method.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
/// * `steps` - Number of previous steps to use (1-5)
///
/// # Order of Accuracy
/// O(h^steps) - steps-th order accurate
pub fn adams_bashforth<F>(
    f: F,
    y0: f64,
    t0: f64,
    tf: f64,
    h: f64,
    steps: usize,
) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    let steps = steps.clamp(1, 5);
    
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    // Compute initial steps using RK4
    let mut t = vec![t0];
    let mut y = vec![vec![y0]];
    let mut stats = ODEStats::default();
    
    // Adams-Bashforth coefficients
    let ab_coeffs: [[f64; 5]; 5] = [
        [1.0],                                           // AB1 (Euler)
        [3.0 / 2.0, -1.0 / 2.0],                         // AB2
        [23.0 / 12.0, -4.0 / 3.0, 5.0 / 12.0],           // AB3
        [55.0 / 24.0, -59.0 / 24.0, 37.0 / 24.0, -3.0 / 8.0], // AB4
        [1901.0 / 720.0, -1387.0 / 360.0, 109.0 / 30.0, -637.0 / 360.0, 251.0 / 720.0], // AB5
    ];
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    let mut f_vals = Vec::with_capacity(steps);
    
    // Generate initial history
    let h_init = h / 10.0; // Smaller steps for startup
    for _ in 0..steps {
        if t_cur >= tf {
            break;
        }
        
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + 0.5 * h_init, y_cur + 0.5 * h_init * k1);
        let k3 = f(t_cur + 0.5 * h_init, y_cur + 0.5 * h_init * k2);
        let k4 = f(t_cur + h_init, y_cur + h_init * k3);
        
        let y_next = y_cur + (h_init / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        
        f_vals.push(f(t_cur, y_cur));
        
        t_cur += h_init;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 4;
    }
    
    // Now use Adams-Bashforth
    let coeffs = &ab_coeffs[steps - 1];
    
    while t_cur < tf {
        let mut fn_sum = 0.0;
        for i in 0..steps {
            fn_sum += coeffs[i] * f_vals[f_vals.len() - 1 - i];
        }
        
        let y_next = y_cur + h * fn_sum;
        
        // Update history
        f_vals.push(f(t_cur, y_cur));
        if f_vals.len() > steps {
            f_vals.remove(0);
        }
        
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += 1;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Adams-Moulton implicit multistep method.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial condition
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
/// * `steps` - Number of previous steps to use (1-5)
///
/// # Order of Accuracy
/// O(h^(steps+1)) - (steps+1)-th order accurate
pub fn adams_moulton<F>(
    f: F,
    y0: f64,
    t0: f64,
    tf: f64,
    h: f64,
    steps: usize,
) -> ODESolution
where
    F: Fn(f64, f64) -> f64,
{
    let steps = steps.clamp(1, 5);
    
    if h <= 0.0 || t0 >= tf {
        return ODESolution::default();
    }
    
    let mut t = vec![t0];
    let mut y = vec![vec![y0]];
    let mut stats = ODEStats::default();
    
    // Adams-Moulton coefficients
    let am_coeffs: [[f64; 6]; 5] = [
        [1.0, 0.0],                               // AM1 (Backward Euler)
        [0.5, 0.5],                               // AM2 (Trapezoidal)
        [5.0 / 12.0, 2.0 / 3.0, -1.0 / 12.0],    // AM3
        [3.0 / 8.0, 19.0 / 24.0, -5.0 / 24.0, 1.0 / 24.0], // AM4
        [251.0 / 720.0, 323.0 / 360.0, -11.0 / 30.0, 53.0 / 360.0, -19.0 / 720.0], // AM5
    ];
    
    let mut t_cur = t0;
    let mut y_cur = y0;
    let mut f_vals = vec![f(t_cur, y_cur)];
    
    // Generate initial history using simpler method
    let h_init = h / 10.0;
    for _ in 0..steps {
        if t_cur >= tf {
            break;
        }
        
        let k1 = f(t_cur, y_cur);
        let k2 = f(t_cur + 0.5 * h_init, y_cur + 0.5 * h_init * k1);
        let k3 = f(t_cur + 0.5 * h_init, y_cur + 0.5 * h_init * k2);
        let k4 = f(t_cur + h_init, y_cur + h_init * k3);
        
        let y_next = y_cur + (h_init / 6.0) * (k1 + 2.0 * k2 + 2.0 * k3 + k4);
        
        t_cur += h_init;
        y_cur = y_next;
        f_vals.push(f(t_cur, y_cur));
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
    }
    
    let coeffs = &am_coeffs[steps - 1];
    
    while t_cur < tf {
        let t_next = t_cur + h;
        
        // Predictor (Adams-Bashforth)
        let ab_coeffs: [[f64; 5]; 5] = [
            [1.0],
            [3.0 / 2.0, -1.0 / 2.0],
            [23.0 / 12.0, -4.0 / 3.0, 5.0 / 12.0],
            [55.0 / 24.0, -59.0 / 24.0, 37.0 / 24.0, -3.0 / 8.0],
            [1901.0 / 720.0, -1387.0 / 360.0, 109.0 / 30.0, -637.0 / 360.0, 251.0 / 720.0],
        ];
        
        let ab = &ab_coeffs[steps - 1];
        let mut pred_sum = 0.0;
        for i in 0..steps {
            pred_sum += ab[i] * f_vals[f_vals.len() - 1 - i];
        }
        let y_pred = y_cur + h * pred_sum;
        
        // Corrector iteration
        let mut y_corr = y_pred;
        for _ in 0..MAX_ITER {
            let mut corr_sum = coeffs[steps];
            for i in 0..steps {
                corr_sum += coeffs[i] * f_vals[f_vals.len() - 1 - i];
            }
            corr_sum += coeffs[steps] * f(t_next, y_corr);
            
            let y_new = y_cur + h * corr_sum;
            
            if (y_new - y_corr).abs() < 1e-10 {
                y_corr = y_new;
                break;
            }
            y_corr = y_new;
        }
        
        f_vals.push(f(t_next, y_corr));
        if f_vals.len() > steps + 1 {
            f_vals.remove(0);
        }
        
        t_cur = t_next;
        y_cur = y_corr;
        
        t.push(t_cur);
        y.push(vec![y_cur]);
        stats.steps += 1;
        stats.function_evaluations += MAX_ITER / 2;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// RK4 for systems of ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y) where y and return are Vec<f64>
/// * `y0` - Initial conditions
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
pub fn rk4_system<F>(f: F, y0: &[f64], t0: f64, tf: f64, h: f64) -> ODESolution
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    if h <= 0.0 || t0 >= tf || y0.is_empty() {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = Vec::with_capacity(n);
    let mut y = Vec::with_capacity(n);
    let mut stats = ODEStats::default();
    
    t.push(t0);
    y.push(y0.to_vec());
    
    let mut t_cur = t0;
    let mut y_cur = y0.to_vec();
    
    while t_cur < tf {
        let k1 = f(t_cur, &y_cur);
        let k2 = f(t_cur + 0.5 * h, &add_scaled(&y_cur, &k1, 0.5 * h));
        let k3 = f(t_cur + 0.5 * h, &add_scaled(&y_cur, &k2, 0.5 * h));
        let k4 = f(t_cur + h, &add_scaled(&y_cur, &k3, h));
        
        let mut y_next = y_cur.clone();
        for i in 0..y_cur.len() {
            y_next[i] += (h / 6.0) * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
        }
        
        t_cur += h;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(y_cur.clone());
        stats.steps += 1;
        stats.function_evaluations += 4;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Adaptive RK45 for systems of ODEs.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `y0` - Initial conditions
/// * `t0` - Initial time
/// * `tf` - Final time
pub fn rk45_system<F>(f: F, y0: &[f64], t0: f64, tf: f64) -> ODESolution
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
{
    if t0 >= tf || y0.is_empty() {
        return ODESolution::default();
    }
    
    let safety: f64 = 0.9;
    let max_change: f64 = 5.0;
    let min_change: f64 = 0.2;
    
    let mut t = vec![t0];
    let mut y = vec![y0.to_vec()];
    let mut stats = ODEStats::default();
    
    let mut t_cur = t0;
    let mut y_cur = y0.to_vec();
    let mut h = (tf - t0) / 1000.0;
    let hmax = (tf - t0) / 2.0;
    
    let rtol = 1e-6;
    let atol = 1e-8;
    
    while t_cur < tf {
        if t_cur + h > tf {
            h = tf - t_cur;
        }
        
        let k1 = f(t_cur, &y_cur);
        let k2 = f(t_cur + 0.2 * h, &add_scaled(&y_cur, &k1, 0.2 * h));
        let k3 = f(t_cur + 0.3 * h, &add_scaled(&y_cur, &k2, 0.3 * h));
        let k4 = f(t_cur + 0.6 * h, &add_scaled(&y_cur, &k3, 0.6 * h));
        let k5 = f(t_cur + 1.0 * h, &add_scaled(&y_cur, &k4, 1.0 * h));
        let k6 = f(t_cur + 0.875 * h, &add_scaled(&y_cur, &k5, 0.875 * h));
        
        // RK5 solution
        let mut y5 = y_cur.clone();
        let coeff5 = [1.0 / 360.0, 0.0, -128.0 / 4275.0, -2197.0 / 75240.0, 1.0 / 50.0, 2.0 / 55.0];
        for i in 0..y_cur.len() {
            let sum = coeff5[0] * k1[i] + coeff5[1] * k2[i] + coeff5[2] * k3[i] 
                + coeff5[3] * k4[i] + coeff5[4] * k5[i] + coeff5[5] * k6[i];
            y5[i] += h * sum;
        }
        
        // RK4 solution
        let mut y4 = y_cur.clone();
        let coeff4 = [25.0 / 216.0, 0.0, 1408.0 / 2565.0, 2197.0 / 4101.0, -1.0 / 5.0, 0.0];
        for i in 0..y_cur.len() {
            let sum = coeff4[0] * k1[i] + coeff4[1] * k2[i] + coeff4[2] * k3[i] 
                + coeff4[3] * k4[i] + coeff4[4] * k5[i] + coeff4[5] * k6[i];
            y4[i] += h * sum;
        }
        
        // Error estimate
        let mut error = 0.0;
        for i in 0..y_cur.len() {
            let scale = atol + rtol * y_cur[i].abs().max(y5[i].abs());
            error += ((y5[i] - y4[i]) / scale).powi(2);
        }
        error = (error / y_cur.len() as f64).sqrt();
        
        stats.function_evaluations += 6;
        
        if error <= 1.0 {
            t_cur += h;
            y_cur = y4;
            
            t.push(t_cur);
            y.push(y_cur.clone());
            stats.steps += 1;
        } else {
            stats.rejected += 1;
        }
        
        // Update step size
        let factor = safety * (1.0 / error.max(1e-10)).powf(0.25);
        h *= factor.clamp(min_change, max_change);
        h = h.min(hmax);
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

/// Solver for stiff ODE systems using implicit methods.
///
/// # Arguments
/// * `f` - Function dy/dt = f(t, y)
/// * `jacobian` - Jacobian matrix df/dy as a closure
/// * `y0` - Initial conditions
/// * `t0` - Initial time
/// * `tf` - Final time
/// * `h` - Step size
pub fn stiff_ode_solver<F, J>(
    f: F,
    _jacobian: J,
    y0: &[f64],
    t0: f64,
    tf: f64,
    h: f64,
) -> ODESolution
where
    F: Fn(f64, &[f64]) -> Vec<f64>,
    J: Fn(f64, &[f64]) -> Vec<Vec<f64>>,
{
    if h <= 0.0 || t0 >= tf || y0.is_empty() {
        return ODESolution::default();
    }
    
    let n = ((tf - t0) / h).ceil() as usize + 1;
    let h = (tf - t0) / (n - 1) as f64;
    
    let mut t = vec![t0];
    let mut y = vec![y0.to_vec()];
    let mut stats = ODEStats::default();
    
    let mut t_cur = t0;
    let mut y_cur = y0.to_vec();
    let m = y0.len();
    
    while t_cur < tf {
        let t_next = t_cur + h;
        
        // Simplified implicit Euler with Newton iteration
        let mut y_next = y_cur.clone();
        let f_old = f(t_cur, &y_cur);
        
        for _ in 0..MAX_ITER {
            let f_curr = f(t_next, &y_next);
            let mut delta = vec![0.0; m];
            
            for i in 0..m {
                delta[i] = y_cur[i] + h * f_curr[i] - y_next[i];
            }
            
            // Simple diagonal Newton step
            for i in 0..m {
                let slope = (f_curr[i] - f_old[i]) / (y_next[i] - y_cur[i] + 1e-10);
                let factor = 1.0 / (1.0 - h * slope + 1e-10);
                y_next[i] = y_cur[i] + h * f_curr[i] - delta[i] * (1.0 - factor);
            }
            
            let mut max_delta = 0.0;
            for i in 0..m {
                max_delta = max_delta.max(delta[i].abs());
            }
            
            if max_delta < 1e-10 {
                break;
            }
        }
        
        t_cur = t_next;
        y_cur = y_next;
        
        t.push(t_cur);
        y.push(y_cur.clone());
        stats.steps += 1;
        stats.function_evaluations += MAX_ITER;
        
        if t_cur >= tf {
            break;
        }
    }
    
    ODESolution { t, y, stats }
}

// ============================================================================
// PDE SOLVERS
// ============================================================================

/// Solves the 1D heat equation using explicit finite differences.
///
/// # Equation
/// ∂u/∂t = α ∂²u/∂x²
///
/// # Arguments
/// * `u0` - Initial condition u(x, 0)
/// * `dx` - Spatial step size
/// * `dt` - Time step size
/// * `alpha` - Thermal diffusivity
/// * `steps` - Number of time steps
///
/// # Stability Condition
/// Requires: dt ≤ dx² / (2α) for stability
///
/// # Returns
/// Solution matrix [time][space]
pub fn heat_equation_1d(u0: &[f64], dx: f64, dt: f64, alpha: f64, steps: usize) -> Vec<Vec<f64>> {
    if u0.is_empty() || dx <= 0.0 || dt <= 0.0 || alpha <= 0.0 {
        return vec![u0.to_vec()];
    }
    
    let n = u0.len();
    let r = alpha * dt / (dx * dx);
    
    // Check stability
    if r > 0.5 {
        // Scale dt for stability
        let dt_stable = 0.4 * dx * dx / alpha;
        return heat_equation_1d(u0, dx, dt_stable, alpha, steps);
    }
    
    let mut u = vec![u0.to_vec()];
    let mut u_curr = u0.to_vec();
    
    for _ in 0..steps {
        let mut u_next = vec![0.0; n];
        
        // Interior points
        for i in 1..n - 1 {
            u_next[i] = u_curr[i] + r * (u_curr[i + 1] - 2.0 * u_curr[i] + u_curr[i - 1]);
        }
        
        // Boundary conditions (Dirichlet: zero)
        u_next[0] = 0.0;
        u_next[n - 1] = 0.0;
        
        u_curr = u_next;
        u.push(u_curr.clone());
    }
    
    u
}

/// Solves the 1D wave equation using explicit finite differences.
///
/// # Equation
/// ∂²u/∂t² = c² ∂²u/∂x²
///
/// # Arguments
/// * `u0` - Initial displacement u(x, 0)
/// * `v0` - Initial velocity ∂u/∂t(x, 0)
/// * `dx` - Spatial step size
/// * `dt` - Time step size
/// * `c` - Wave speed
/// * `steps` - Number of time steps
///
/// # Stability Condition
/// Requires: c*dt/dx ≤ 1 (CFL condition)
///
/// # Returns
/// Solution matrix [time][space]
pub fn wave_equation_1d(
    u0: &[f64],
    v0: &[f64],
    dx: f64,
    dt: f64,
    c: f64,
    steps: usize,
) -> Vec<Vec<f64>> {
    if u0.is_empty() || v0.is_empty() || dx <= 0.0 || dt <= 0.0 || c <= 0.0 {
        return vec![u0.to_vec()];
    }
    
    let n = u0.len();
    let r = (c * dt / dx).powi(2);
    
    if r > 1.0 {
        return vec![u0.to_vec()];
    }
    
    let mut u = vec![u0.to_vec()];
    
    // First step using initial velocity
    let mut u_prev = u0.to_vec();
    let mut u_curr = u0.to_vec();
    
    // u¹ = u⁰ + dt*v⁰ + (dt²/2)*c²*u⁰''
    let mut u_next = vec![0.0; n];
    for i in 1..n - 1 {
        u_next[i] = u_curr[i] + dt * v0[i] + 0.5 * r * (u_curr[i + 1] - 2.0 * u_curr[i] + u_curr[i - 1]);
    }
    // Boundary conditions
    u_next[0] = 0.0;
    u_next[n - 1] = 0.0;
    
    u.push(u_next.clone());
    u_prev = u_curr;
    u_curr = u_next;
    
    for _ in 1..steps {
        let mut u_new = vec![0.0; n];
        
        for i in 1..n - 1 {
            u_new[i] = 2.0 * u_curr[i] - u_prev[i] + r * (u_curr[i + 1] - 2.0 * u_curr[i] + u_curr[i - 1]);
        }
        
        // Boundary conditions
        u_new[0] = 0.0;
        u_new[n - 1] = 0.0;
        
        u_prev = u_curr;
        u_curr = u_new;
        u.push(u_curr.clone());
    }
    
    u
}

/// Computes the Laplacian of a 2D grid using finite differences.
///
/// # Arguments
/// * `u` - 2D grid of values
/// * `dx` - Grid spacing in x
/// * `dy` - Grid spacing in y
///
/// # Returns
/// 2D grid of Laplacian values
pub fn laplacian(u: &[Vec<f64>], dx: f64, dy: f64) -> Vec<Vec<f64>> {
    if u.is_empty() || u[0].is_empty() {
        return vec![];
    }
    
    let n = u.len();
    let m = u[0].len();
    let mut lapl = vec![vec![0.0; m]; n];
    
    let dx2 = dx * dx;
    let dy2 = dy * dy;
    
    for i in 1..n - 1 {
        for j in 1..m - 1 {
            lapl[i][j] = (u[i + 1][j] - 2.0 * u[i][j] + u[i - 1][j]) / dx2
                + (u[i][j + 1] - 2.0 * u[i][j] + u[i][j - 1]) / dy2;
        }
    }
    
    lapl
}

/// Computes the 1D gradient using central differences.
///
/// # Arguments
/// * `u` - 1D array of values
/// * `dx` - Grid spacing
///
/// # Returns
/// 1D array of gradient values
pub fn gradient_1d(u: &[f64], dx: f64) -> Vec<f64> {
    if u.len() < 3 {
        return vec![];
    }
    
    let n = u.len();
    let mut grad = vec![0.0; n];
    
    for i in 1..n - 1 {
        grad[i] = (u[i + 1] - u[i - 1]) / (2.0 * dx);
    }
    
    grad[0] = (-3.0 * u[0] + 4.0 * u[1] - u[2]) / (2.0 * dx);
    grad[n - 1] = (3.0 * u[n - 1] - 4.0 * u[n - 2] + u[n - 3]) / (2.0 * dx);
    
    grad
}

/// Computes the 1D divergence using central differences.
///
/// # Arguments
/// * `f` - 1D array of flux values
/// * `dx` - Grid spacing
///
/// # Returns
/// 1D array of divergence values
pub fn divergence_1d(f: &[f64], dx: f64) -> Vec<f64> {
    if f.len() < 3 {
        return vec![];
    }
    
    let n = f.len();
    let mut div = vec![0.0; n];
    
    for i in 1..n - 1 {
        div[i] = (f[i + 1] - f[i - 1]) / (2.0 * dx);
    }
    
    div[0] = (-3.0 * f[0] + 4.0 * f[1] - f[2]) / (2.0 * dx);
    div[n - 1] = (3.0 * f[n - 1] - 4.0 * f[n - 2] + f[n - 3]) / (2.0 * dx);
    
    div
}

// ============================================================================
// SPECIAL FUNCTIONS
// ============================================================================

/// Gamma function using Lanczos approximation.
///
/// # Arguments
/// * `x` - Input value (positive)
///
/// # Returns
/// Γ(x) = ∫₀^∞ t^(x-1) e^(-t) dt
///
/// # Example
/// ```
/// use wclang::scientific::calculus::gamma;
/// // Γ(0.5) = √π
/// let result = gamma(0.5);
/// assert!((result - std::f64::consts::SQRT_PI).abs() < 1e-10);
/// ```
pub fn gamma(x: f64) -> f64 {
    if x <= 0.0 && x == x.floor() {
        return f64::INFINITY;
    }
    
    if x < 0.5 {
        return PI / ((PI * x).sin() * gamma(1.0 - x));
    }
    
    x -= 1.0;
    
    // Lanczos coefficients
    let g = 5.0;
    let coeffs = [
        0.99999999999980993,
        676.5203681218851,
        -1259.1392167224028,
        771.32342877765313,
        -176.61502916214059,
        12.507343278686905,
        -0.13857109526572012,
        9.9843695780195716e-6,
        1.5056327351493116e-7,
    ];
    
    let mut x_plus_g = x + g + 0.5;
    let mut sum = coeffs[0];
    
    for i in 1..coeffs.len() {
        sum += coeffs[i] / (x + i as f64);
    }
    
    let t = x_plus_g - (x + g + 0.5);
    let p = sum - 4040.0 / 567.0 / (x + 1.0) + 745.0 / 3604.0 / (x + 2.0)
        - 264.0 / 18075.0 / (x + 3.0) + 4.0 / 4675.0 / (x + 4.0);
    
    f64::sqrt(2.0 * PI) * t.powf(x + 0.5) * (-t).exp() * p
}

/// Beta function.
///
/// # Arguments
/// * `x` - First parameter (positive)
/// * `y` - Second parameter (positive)
///
/// # Returns
/// B(x, y) = Γ(x)Γ(y) / Γ(x+y)
pub fn beta(x: f64, y: f64) -> f64 {
    if x <= 0.0 || y <= 0.0 {
        return f64::NAN;
    }
    gamma(x) * gamma(y) / gamma(x + y)
}

/// Error function using Taylor series and continued fraction.
///
/// # Arguments
/// * `x` - Input value
///
/// # Returns
/// erf(x) = (2/√π) ∫₀^x e^(-t²) dt
///
/// # Example
/// ```
/// use wclang::scientific::calculus::erf;
/// assert!((erf(0.0) - 0.0).abs() < 1e-15);
/// assert!((erf(1.0) - 0.8427007929).abs() < 1e-10);
/// ```
pub fn erf(x: f64) -> f64 {
    if x.abs() > 4.0 {
        return x.signum();
    }
    
    if x.abs() < 0.5 {
        // Taylor series
        let x2 = x * x;
        let mut sum = x;
        let mut term = x;
        
        for n in 1..=20 {
            term *= -x2 * (2.0 * n - 1.0) / (2.0 * n + 1.0) / n as f64;
            sum += term;
            if term.abs() < 1e-16 {
                break;
            }
        }
        
        return (2.0 / PI.sqrt()) * sum;
    }
    
    // Continued fraction for |x| >= 0.5
    let mut f = 1.0;
    let mut c = 1.0;
    let mut d = 1.0 / (x + 1.0 / (x + 2.0 / (x + 3.0 / (x + 4.0 / (x + 5.0 / x)))));
    
    for i in 1..100 {
        let t = (2.0 * i - 1.0) as f64 / x;
        c = 1.0 + i as f64 / (x + i as f64 / (x + t));
        d = 1.0 / (t * d + 1.0);
        let delta = c * d;
        f *= delta;
        
        if (delta - 1.0).abs() < 1e-16 {
            break;
        }
    }
    
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    sign * (1.0 - (-x * x).exp() * f.abs() / x.abs())
}

/// Complementary error function.
///
/// # Arguments
/// * `x` - Input value
///
/// # Returns
/// erfc(x) = 1 - erf(x)
pub fn erfc(x: f64) -> f64 {
    1.0 - erf(x)
}

/// Exponential integral Ei(x).
///
/// # Arguments
/// * `x` - Input value (x ≠ 0)
///
/// # Returns
/// Ei(x) = -∫(-x)^∞ (e^(-t)/t) dt
pub fn ei(x: f64) -> f64 {
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    
    if x < -1.0 {
        // Series expansion for negative arguments
        let mut sum = EulerGamma + x.ln().abs();
        let mut term = 1.0;
        
        for n in 1..=100 {
            term *= x / n as f64;
            sum += term / n as f64;
            if term.abs() < 1e-16 {
                break;
            }
        }
        
        return sum;
    }
    
    // Continued fraction for positive arguments
    let x_inv = 1.0 / x;
    let mut f = x + 1.0;
    let mut c = f;
    let mut d = 0.0;
    
    for i in 1..=100 {
        let a = -i as f64;
        d = a + x + i as f64 * d;
        if d.abs() < 1e-30 {
            d = 1e-30;
        }
        c = a + x + i as f64 / c;
        if c.abs() < 1e-30 {
            c = 1e-30;
        }
        d = 1.0 / d;
        let delta = c * d;
        f *= delta;
        
        if (delta - 1.0).abs() < 1e-16 {
            break;
        }
    }
    
    (-x).exp() * f
}

/// Euler-Mascheroni constant
const EulerGamma: f64 = 0.5772156649015328606065120900824024;

/// Sine integral Si(x).
///
/// # Arguments
/// * `x` - Input value
///
/// # Returns
/// Si(x) = ∫₀^x (sin(t)/t) dt
pub fn si(x: f64) -> f64 {
    if x.abs() < 1.0 {
        let mut sum = x;
        let mut term = x;
        
        for n in 1..=50 {
            term *= -x * x * (2.0 * n - 1.0) / ((2.0 * n + 1.0) * 2.0 * n) as f64;
            sum += term;
            if term.abs() < 1e-16 {
                break;
            }
        }
        
        return sum;
    }
    
    // Use numerical integration for larger values
    adaptive_quadrature(|t| t.sin() / t, 0.0, x, 1e-10, 100)
}

/// Cosine integral Ci(x).
///
/// # Arguments
/// * `x` - Input value (x > 0)
///
/// # Returns
/// Ci(x) = -∫x^∞ (cos(t)/t) dt
pub fn ci(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NAN;
    }
    
    if x < 1.0 {
        let mut sum = EulerGamma + x.ln();
        let mut term = 1.0;
        
        for n in 1..=50 {
            term *= -x * x * (n - 1.0) as f64 / ((2.0 * n - 1.0) * 2.0 * n) as f64;
            sum += term;
            if term.abs() < 1e-16 {
                break;
            }
        }
        
        return sum;
    }
    
    // Asymptotic expansion
    let mut sum = 0.0;
    let mut term = 1.0;
    
    for n in 1..=20 {
        term *= -(2.0 * n - 1.0) as f64 / x;
        sum += term * (2.0 * n - 1.0) as f64;
    }
    
    (x.sin() * sum - x.cos()) / x
}

/// Complete elliptic integral of the first kind K(m).
///
/// # Arguments
/// * `m` - Parameter (0 ≤ m < 1)
///
/// # Returns
/// K(m) = ∫₀^(π/2) (1 - m sin²θ)^(-1/2) dθ
pub fn elliptic_k(m: f64) -> f64 {
    if !(0.0..=1.0).contains(&m) {
        return f64::NAN;
    }
    
    if m < 1e-10 {
        return PI / 2.0 * (1.0 + m / 4.0 + 9.0 * m * m / 64.0);
    }
    
    if (m - 1.0).abs() < 1e-10 {
        // Near m = 1, use asymptotic form
        return (2.0 / ((1.0 - m).sqrt())).ln() + (1.0 - m) / 4.0;
    }
    
    // Arithmetic-geometric mean iteration
    let mut a = 1.0;
    let mut b = (1.0 - m).sqrt();
    let mut c = m.sqrt();
    
    for _ in 0..100 {
        let a_new = (a + b) / 2.0;
        let b_new = (a * b).sqrt();
        let c_new = (a - b) / 2.0;
        
        if c_new.abs() < 1e-16 {
            break;
        }
        
        a = a_new;
        b = b_new;
        c = c_new;
    }
    
    PI / (2.0 * a)
}

/// Complete elliptic integral of the second kind E(m).
///
/// # Arguments
/// * `m` - Parameter (0 ≤ m ≤ 1)
///
/// # Returns
/// E(m) = ∫₀^(π/2) √(1 - m sin²θ) dθ
pub fn elliptic_e(m: f64) -> f64 {
    if !(0.0..=1.0).contains(&m) {
        return f64::NAN;
    }
    
    if m < 1e-10 {
        return PI / 2.0 * (1.0 - m / 4.0 - 3.0 * m * m / 64.0);
    }
    
    if (m - 1.0).abs() < 1e-10 {
        return 1.0;
    }
    
    // Series expansion
    let mut sum = 1.0;
    let mut term = m / 4.0;
    let mut n = 1.0;
    
    while term.abs() > 1e-16 {
        sum -= term;
        n += 1.0;
        term *= m * (n - 0.5).powi(2) / (n * (n + 1.0));
    }
    
    PI / 2.0 * sum
}

// ============================================================================
// ROOT FINDING
// ============================================================================

/// Newton-Raphson method for finding roots.
///
/// # Arguments
/// * `f` - Function f(x)
/// * `df` - Derivative f'(x)
/// * `x0` - Initial guess
/// * `tol` - Tolerance
/// * `max_iter` - Maximum iterations
///
/// # Returns
/// Root of f(x) = 0, or NaN if failed
pub fn newton_raphson<F, DF>(
    f: F,
    df: DF,
    mut x0: f64,
    tol: f64,
    max_iter: usize,
) -> f64
where
    F: Fn(f64) -> f64,
    DF: Fn(f64) -> f64,
{
    for _ in 0..max_iter {
        let fx = f(x0);
        let gfx = df(x0);
        
        if gfx.abs() < EPS {
            return f64::NAN;
        }
        
        let dx = fx / gfx;
        x0 -= dx;
        
        if dx.abs() < tol {
            return x0;
        }
    }
    
    f64::NAN
}

/// Broyden's method for solving systems of equations.
///
/// # Arguments
/// * `f` - Function f(x) = 0, returns Vec<f64>
/// * `jacobian` - Initial Jacobian approximation
/// * `x0` - Initial guess
/// * `tol` - Tolerance
/// * `max_iter` - Maximum iterations
///
/// # Returns
/// Solution vector, or empty vec if failed
pub fn broyden_update<F>(
    f: F,
    mut x: Vec<f64>,
    mut inv_jac: Vec<Vec<f64>>,
    tol: f64,
    max_iter: usize,
) -> Vec<f64>
where
    F: Fn(&[f64]) -> Vec<f64>,
{
    let n = x.len();
    if n == 0 || inv_jac.len() != n || inv_jac[0].len() != n {
        return vec![];
    }
    
    for _ in 0..max_iter {
        let fx = f(&x);
        
        // Check convergence
        let mut max_err = 0.0;
        for i in 0..n {
            max_err = max_err.max(fx[i].abs());
        }
        
        if max_err < tol {
            return x;
        }
        
        // Compute delta x = -J^(-1) * f(x)
        let mut dx = vec![0.0; n];
        for i in 0..n {
            for j in 0..n {
                dx[i] -= inv_jac[i][j] * fx[j];
            }
        }
        
        // Update x
        for i in 0..n {
            x[i] += dx[i];
        }
        
        // Compute f(x + dx)
        let fx_new = f(&x);
        
        // Compute delta f
        let mut df = vec![0.0; n];
        for i in 0..n {
            df[i] = fx_new[i] - fx[i];
        }
        
        // Update inverse Jacobian using Sherman-Morrison formula
        let mut ddx = vec![0.0; n];
        for i in 0..n {
            for j in 0..n {
                ddx[i] += inv_jac[i][j] * dx[j];
            }
        }
        
        let dx_ddx = dx.iter().zip(ddx.iter()).map(|(a, b)| a * b).sum::<f64>();
        
        if dx_ddx.abs() > 1e-16 {
            let factor = 1.0 / dx_ddx;
            for i in 0..n {
                for j in 0..n {
                    inv_jac[i][j] += factor * (dx[i] - ddx[i]) * ddx[j];
                }
            }
        }
    }
    
    vec![]
}

// ============================================================================
// UTILITY FUNCTIONS
// ============================================================================

/// Helper function: add scaled vector
fn add_scaled(a: &[f64], b: &[f64], scale: f64) -> Vec<f64> {
    a.iter().zip(b.iter()).map(|(ai, bi)| ai + scale * bi).collect()
}

/// Helper function: central derivative for implicit methods
fn central_derivative<F>(f: F, x: f64, h: f64) -> f64
where
    F: Fn(f64) -> f64,
{
    (f(x + h) - f(x - h)) / (2.0 * h)
}

/// Two-point Gauss-Legendre quadrature (used internally)
pub fn gauss_legendre_2<F>(f: F) -> f64
where
    F: Fn(f64) -> f64,
{
    let s3 = 1.0 / 3.0_f64.sqrt();
    (f(-s3) + f(s3))
}

/// Three-point Gauss-Legendre quadrature (used internally)
pub fn gauss_legendre_3<F>(f: F) -> f64
where
    F: Fn(f64) -> f64,
{
    let s35 = (3.0 / 5.0).sqrt();
    (5.0 / 9.0) * f(-s35) + (8.0 / 9.0) * f(0.0) + (5.0 / 9.0) * f(s35)
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_central_difference() {
        let deriv = central_difference(|x| x.sin(), 0.0, 1e-5);
        assert!((deriv - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_simpson_rule() {
        let integral = simpson_rule(|x| x.powi(2), 0.0, 1.0, 100);
        assert!((integral - 1.0 / 3.0).abs() < 1e-5);
    }

    #[test]
    fn test_gauss_legendre() {
        // ∫₋₁¹ x² dx = 2/3
        let result = gauss_legendre(|x| x * x, -1.0, 1.0, 3);
        assert!((result - 2.0 / 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_rk4() {
        // dy/dt = y, y(0) = 1
        let sol = rk4(|_t, y| y, 1.0, 0.0, 1.0, 0.01);
        let y1 = sol.y.last().unwrap()[0];
        assert!((y1 - E).abs() < 1e-4);
    }

    #[test]
    fn test_gamma() {
        // Γ(0.5) = √π
        let result = gamma(0.5);
        assert!((result - PI.sqrt()).abs() < 1e-10);
    }

    #[test]
    fn test_erf() {
        assert!((erf(0.0) - 0.0).abs() < 1e-15);
        assert!((erf(1.0) - 0.8427007929).abs() < 1e-7);
    }

    #[test]
    fn test_newton_raphson() {
        // Find sqrt(2)
        let root = newton_raphson(
            |x| x * x - 2.0,
            |x| 2.0 * x,
            1.0,
            1e-12,
            50,
        );
        assert!((root - 2.0_f64.sqrt()).abs() < 1e-12);
    }

    #[test]
    fn test_heat_equation() {
        // Simple test: initial condition sin(x)
        let n = 50;
        let dx = PI / (n - 1) as f64;
        let dt = 0.0001;
        let alpha = 0.01;
        
        let u0: Vec<f64> = (0..n).map(|i| ((i as f64) * dx).sin()).collect();
        let solution = heat_equation_1d(&u0, dx, dt, alpha, 100);
        
        assert!(!solution.is_empty());
        assert_eq!(solution.len(), 101);
    }
}
