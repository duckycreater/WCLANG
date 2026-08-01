//! Comprehensive numerical optimization library for WClang
//!
//! This module provides production-quality implementations of:
//! - One-dimensional optimization (golden section, Brent, Newton, etc.)
//! - Multi-dimensional unconstrained optimization (gradient descent, BFGS, L-BFGS, Nelder-Mead, etc.)
//! - Constrained optimization (projected gradient, barrier, penalty, augmented Lagrangian)
//! - Least squares (Gauss-Newton, Levenberg-Marquardt)
//! - Global optimization (simulated annealing, genetic algorithm, differential evolution)
//! - Root finding (Newton-Raphson for systems, Broyden)
//! - Line search methods (backtracking, interpolation)
//!
//! Phase 4: Scientific Computing

use std::f64::consts::{E, LN_2, PHI};
use std::iter::Sum;
use std::ops::{Add, Div, Mul, Sub};

// ============================================================================
// Core Traits and Types
// ============================================================================

/// Result of an optimization procedure
#[derive(Debug, Clone)]
pub struct OptimizationResult {
    /// Optimal solution found
    pub x: Vec<f64>,
    /// Function value at optimum
    pub f: f64,
    /// Number of iterations performed
    pub iterations: usize,
    /// Number of function evaluations
    pub function_evaluations: usize,
    /// Whether convergence was achieved
    pub converged: bool,
    /// Human-readable status message
    pub message: String,
}

/// Result for 1D optimization
#[derive(Debug, Clone)]
pub struct OptimizationResult1D {
    /// Optimal x value
    pub x: f64,
    /// Function value at optimum
    pub f: f64,
    /// Number of iterations performed
    pub iterations: usize,
    /// Number of function evaluations
    pub function_evaluations: usize,
    /// Whether convergence was achieved
    pub converged: bool,
    /// Human-readable status message
    pub message: String,
}

/// Trait for 1D optimizers
pub trait Optimizer1D {
    fn minimize(&mut self, f: impl Fn(f64) -> f64, x0: f64) -> OptimizationResult1D;
    fn set_bounds(&mut self, lower: f64, upper: f64);
}

/// Trait for line search methods
pub trait LineSearch {
    /// Perform line search
    /// Returns (step_size, function_value, gradient_at_new_point)
    fn search(&mut self, f: impl Fn(f64) -> f64, f0: f64, grad0: f64, d: f64) -> (f64, f64, f64);
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Check if two values are approximately equal within tolerance
pub fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() < tol
}

/// Clamp a value to a range
pub fn clamp(x: f64, lo: f64, hi: f64) -> f64 {
    x.max(lo).min(hi)
}

/// Project a vector onto box constraints
pub fn project_to_box(x: &[f64], lower: &[f64], upper: &[f64]) -> Vec<f64> {
    x.iter()
        .zip(lower.iter())
        .zip(upper.iter())
        .map(|((&xi, &lo), &hi)| clamp(xi, lo, hi))
        .collect()
}

/// Compute the norm of a vector
pub fn norm(v: &[f64]) -> f64 {
    v.iter().map(|&x| x * x).sum::<f64>().sqrt()
}

/// Compute L2 norm squared (avoids sqrt for comparisons)
pub fn norm_sq(v: &[f64]) -> f64 {
    v.iter().map(|&x| x * x).sum()
}

/// Compute dot product of two vectors
pub fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}

/// Vector addition: a + b
pub fn vec_add(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b.iter()).map(|(x, y)| x + y).collect()
}

/// Vector subtraction: a - b
pub fn vec_sub(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b.iter()).map(|(x, y)| x - y).collect()
}

/// Scalar-vector multiplication: s * v
pub fn vec_scale(v: &[f64], s: f64) -> Vec<f64> {
    v.iter().map(|&x| s * x).collect()
}

/// Component-wise vector multiplication
pub fn vec_mul(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).collect()
}

/// Component-wise vector division
pub fn vec_div(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b.iter()).map(|(x, y)| x / y).collect()
}

/// Negate a vector
pub fn vec_neg(v: &[f64]) -> Vec<f64> {
    v.iter().map(|&x| -x).collect()
}

// ============================================================================
// Numerical Differentiation
// ============================================================================

/// Compute numerical gradient using central difference
/// f: function to differentiate
/// x: point at which to compute gradient
/// eps: epsilon for finite difference (default 1e-8)
pub fn numerical_gradient(f: impl Fn(&[f64]) -> f64, x: &[f64], eps: f64) -> Vec<f64> {
    let n = x.len();
    let mut grad = vec![0.0; n];
    let two_eps = 2.0 * eps;

    for i in 0..n {
        let mut x_plus = x.to_vec();
        let mut x_minus = x.to_vec();
        x_plus[i] += eps;
        x_minus[i] -= eps;
        grad[i] = (f(&x_plus) - f(&x_minus)) / two_eps;
    }

    grad
}

/// Compute numerical gradient with specified epsilon for each component
pub fn numerical_gradient_custom(
    f: impl Fn(&[f64]) -> f64,
    x: &[f64],
    eps: &[f64],
) -> Vec<f64> {
    let n = x.len();
    let mut grad = vec![0.0; n];

    for i in 0..n {
        let mut x_plus = x.to_vec();
        let mut x_minus = x.to_vec();
        x_plus[i] += eps[i];
        x_minus[i] -= eps[i];
        grad[i] = (f(&x_plus) - f(&x_minus)) / (2.0 * eps[i]);
    }

    grad
}

/// Compute numerical Jacobian for vector-valued function
/// f: vector-valued function f: R^n -> R^m
/// x: point at which to compute Jacobian
/// eps: epsilon for finite difference
pub fn numerical_jacobian(
    f: impl Fn(&[f64]) -> Vec<f64>,
    x: &[f64],
    eps: f64,
) -> Vec<Vec<f64>> {
    let n = x.len();
    let fx = f(x);
    let m = fx.len();
    let two_eps = 2.0 * eps;

    let mut jac = vec![vec![0.0; n]; m];

    for j in 0..n {
        let mut x_plus = x.to_vec();
        let mut x_minus = x.to_vec();
        x_plus[j] += eps;
        x_minus[j] -= eps;
        let f_plus = f(&x_plus);
        let f_minus = f(&x_minus);

        for i in 0..m {
            jac[i][j] = (f_plus[i] - f_minus[i]) / two_eps;
        }
    }

    jac
}

/// Compute numerical Hessian using central difference
/// f: function whose Hessian to compute
/// x: point at which to compute Hessian
/// eps: epsilon for finite difference
pub fn numerical_hessian(f: impl Fn(&[f64]) -> f64, x: &[f64], eps: f64) -> Vec<Vec<f64>> {
    let n = x.len();
    let mut hess = vec![vec![0.0; n]; n];
    let two_eps = 2.0 * eps;
    let eps_sq = eps * eps;

    // Diagonal elements
    for i in 0..n {
        let mut x_plus_plus = x.to_vec();
        let mut x_plus_minus = x.to_vec();
        let mut x_minus_plus = x.to_vec();
        let mut x_minus_minus = x.to_vec();

        x_plus_plus[i] += eps;
        x_plus_plus[i] += eps; // x_i + 2*eps
        x_plus_minus[i] += eps;  // x_i + eps
        x_plus_minus[i] -= eps;  // x_i (accidentally reset, fix below)
        
        // Reset and do properly
        x_plus_plus = x.to_vec();
        x_plus_minus = x.to_vec();
        x_minus_plus = x.to_vec();
        x_minus_minus = x.to_vec();

        x_plus_plus[i] += eps;
        x_plus_minus[i] += eps;
        x_minus_plus[i] -= eps;
        x_minus_minus[i] -= eps;

        let fpp = f(&x_plus_plus);
        let fpm = f(&x_plus_minus);
        let fmp = f(&x_minus_plus);
        let fmm = f(&x_minus_minus);

        hess[i][i] = (fpp - 2.0 * f(&vec_add(&x, &[0.0; n]).iter().enumerate()
            .map(|(j, &val)| if j == i { val + eps } else { val }).collect::<Vec<f64>>()[..]) + fmm) / eps_sq;

        // Simplify: use (f(x+2e_i) - 2*f(x+e_i) + f(x)) / eps^2 is unstable
        // Better: use central difference for second derivative
        hess[i][i] = (fpp - 2.0 * fpm + fmm) / eps_sq;
    }

    // Off-diagonal elements
    for i in 0..n {
        for j in (i + 1)..n {
            let mut x_ij = x.to_vec();
            x_ij[i] += eps;
            x_ij[j] += eps;
            let mut x_i_j = x.to_vec();
            x_i_j[i] += eps;
            x_i_j[j] -= eps;
            let mut x__ij = x.to_vec();
            x__ij[i] -= eps;
            x__ij[j] += eps;
            let mut x__i_j = x.to_vec();
            x__i_j[i] -= eps;
            x__i_j[j] -= eps;

            let f_ij = f(&x_ij);
            let f_i_j = f(&x_i_j);
            let f_ij_ = f(&x__ij);
            let f_i_j_ = f(&x__i_j);

            hess[i][j] = (f_ij - f_i_j - f_ij_ + f_i_j_) / (4.0 * eps * eps);
            hess[j][i] = hess[i][j];
        }
    }

    hess
}

/// Simpler, more robust numerical Hessian
pub fn numerical_hessian_simple(f: impl Fn(&[f64]) -> f64, x: &[f64], eps: f64) -> Vec<Vec<f64>> {
    let n = x.len();
    let mut hess = vec![vec![0.0; n]; n];
    let fx = f(x);

    for i in 0..n {
        for j in 0..n {
            if i == j {
                // Second derivative w.r.t. x_i
                let mut x_plus = x.to_vec();
                x_plus[i] += eps;
                let f_plus = f(&x_plus);
                let mut x_minus = x.to_vec();
                x_minus[i] -= eps;
                let f_minus = f(&x_minus);
                hess[i][i] = (f_plus - 2.0 * fx + f_minus) / (eps * eps);
            } else if i < j {
                // Mixed partial derivative
                let mut x_pp = x.to_vec();
                x_pp[i] += eps;
                x_pp[j] += eps;
                let mut x_pm = x.to_vec();
                x_pm[i] += eps;
                x_pm[j] -= eps;
                let mut x_mp = x.to_vec();
                x_mp[i] -= eps;
                x_mp[j] += eps;
                let mut x_mm = x.to_vec();
                x_mm[i] -= eps;
                x_mm[j] -= eps;

                let f_pp = f(&x_pp);
                let f_pm = f(&x_pm);
                let f_mp = f(&x_mp);
                let f_mm = f(&x_mm);

                hess[i][j] = (f_pp - f_pm - f_mp + f_mm) / (4.0 * eps * eps);
                hess[j][i] = hess[i][j];
            }
        }
    }

    hess
}

// ============================================================================
// One-Dimensional Optimization
// ============================================================================

/// Golden section search for one-dimensional minimization
/// f: function to minimize (must be unimodal on [a, b])
/// a, b: interval bounds
/// tol: convergence tolerance
/// max_iter: maximum number of iterations
pub fn golden_section_search(
    f: impl Fn(f64) -> f64,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    let inv_phi = 2.0 / (PHI + 1.0); // ~0.618
    let inv_phi_sq = inv_phi * inv_phi;

    let mut c = b - (b - a) * inv_phi;
    let mut d = a + (b - a) * inv_phi;

    let mut fc = f(c);
    let mut fd = f(d);
    let mut func_evals = 2;

    for i in 0..max_iter {
        if (b - a) < tol {
            let x = if fc < fd { c } else { d };
            return OptimizationResult1D {
                x,
                f: fc.min(fd),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = b - (b - a) * inv_phi;
            fc = f(c);
            func_evals += 1;
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + (b - a) * inv_phi;
            fd = f(d);
            func_evals += 1;
        }
    }

    let x = if fc < fd { c } else { d };
    OptimizationResult1D {
        x,
        f: fc.min(fd),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Generate n-th Fibonacci number
fn fibonacci(n: u32) -> f64 {
    if n <= 1 {
        return n as f64;
    }
    let mut a = 0.0;
    let mut b = 1.0;
    for _ in 2..=n {
        let temp = a + b;
        a = b;
        b = temp;
    }
    b
}

/// Fibonacci search for one-dimensional minimization
/// f: function to minimize (must be unimodal on [a, b])
/// a, b: interval bounds
/// n: number of function evaluations (must be positive integer)
pub fn fibonacci_search(
    f: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
    n: usize,
) -> OptimizationResult1D {
    let n = n.max(2) as u32;
    let fib_n = fibonacci(n);
    let fib_n1 = fibonacci(n + 1);
    let fib_n2 = fibonacci(n - 1);

    let mut a = a;
    let mut b = b;
    let length = b - a;

    let mut c = a + (fib_n2 / fib_n1) * length;
    let mut d = a + (fib_n1 - fib_n2) / fib_n1 * length;

    let mut fc = f(c);
    let mut fd = f(d);
    let mut func_evals = 2;

    for _ in 2..n as usize {
        if fc < fd {
            b = d;
            d = c;
            fd = fc;
            c = a + (fibonacci(n - 2) / fibonacci(n)) * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + (fibonacci(n - 1) / fibonacci(n)) * (b - a);
            fd = f(d);
        }
        func_evals += 1;
    }

    let x = if fc < fd { c } else { d };
    OptimizationResult1D {
        x,
        f: fc.min(fd),
        iterations: (n - 1) as usize,
        function_evaluations: func_evals,
        converged: true,
        message: "Converged".to_string(),
    }
}

/// Successive parabolic interpolation for 1D minimization
/// Uses three points to fit a parabola and estimate the minimum
pub fn parabolic_interpolation(
    f: impl Fn(f64) -> f64,
    a: f64,
    b: f64,
    c: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    let fa = f(a);
    let fb = f(b);
    let fc = f(c);
    let mut func_evals = 3;

    let mut a = a;
    let mut b = b;
    let mut c = c;
    let mut fa = fa;
    let mut fb = fb;
    let mut fc = fc;

    for _ in 0..max_iter {
        // Fit parabola through (a, fa), (b, fb), (c, fc)
        // Parabola minimum at x* = b - (b-a)^2 * (fa-fc) / (2 * (fa - 2fb + fc))
        let denom = fa - 2.0 * fb + fc;
        if denom.abs() < 1e-15 {
            break;
        }

        let x_new = b - 0.5 * (a - b).powi(2) * (fa - fc) / denom;

        if x_new.is_nan() || x_new.is_infinite() {
            break;
        }

        let f_new = f(x_new);
        func_evals += 1;

        if (x_new - b).abs() < tol {
            return OptimizationResult1D {
                x: x_new,
                f: f_new,
                iterations: _ + 1,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Reorder points so that x_new is the middle point
        if x_new < b {
            if f_new < fb {
                c = b;
                fc = fb;
                b = x_new;
                fb = f_new;
            } else {
                a = x_new;
                fa = f_new;
            }
        } else {
            if f_new < fb {
                a = b;
                fa = fb;
                b = x_new;
                fb = f_new;
            } else {
                c = x_new;
                fc = f_new;
            }
        }
    }

    OptimizationResult1D {
        x: b,
        f: fb,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Brent's method: combines golden section reliability with parabolic speed
/// Considered one of the most robust 1D optimization methods
pub fn brent_method(
    f: impl Fn(f64) -> f64,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    const C: f64 = 0.5 * (3.0 - (5.0_f64).sqrt());
    const GOLDEN: f64 = (5.0_f64).sqrt() * 0.5 - 0.5;

    let mut c = a;
    let mut d = b - a;
    let mut e = b - a;

    let mut fa = f(a);
    let mut fb = f(b);
    let mut fc = fa;
    let mut func_evals = 2;

    if fa >= fb {
        return OptimizationResult1D {
            x: b,
            f: fb,
            iterations: 0,
            function_evaluations: func_evals,
            converged: true,
            message: "Initial interval already optimal".to_string(),
        };
    }

    for i in 0..max_iter {
        let g = e;
        e = d;

        let mut ac = if fa < fc { a } else { c };

        if (fb - fa).abs() < 1e-15 {
            // Use bisection
            d = (b - a) * 0.5;
        } else {
            // Parabolic fit
            let s = if fa == fc {
                a * fb * fc / ((fb - fc) * (fb - fa))
            } else if fb == fc {
                b * fa * fc / ((fa - fc) * (fa - fb))
            } else {
                a * fb * fc / ((fa - fb) * (fa - fc))
                    + b * fa * fc / ((fb - fa) * (fb - fc))
                    + c * fa * fb / ((fc - fa) * (fc - fb))
            };

            if (s - b).abs() < (g.abs() * 0.5) {
                // Parabolic step is too small
                d = (b - a) * GOLDEN;
            } else {
                d = s - b;
            }
        }

        if d.abs() < tol {
            return OptimizationResult1D {
                x: b,
                f: fb,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        let x_new = b + if d.abs() >= C * g { d } else { if d < 0.0 { C } else { -C } * g };

        let fx_new = f(x_new);
        func_evals += 1;

        if fx_new <= fb {
            if x_new < b {
                c = b;
                fc = fb;
            } else {
                ac = b;
            }
            b = x_new;
            fb = fx_new;
        } else {
            if x_new < b {
                c = x_new;
                fc = fx_new;
            } else {
                ac = x_new;
            }
        }

        if (b - a).abs() < tol * (a.abs() + b.abs()).max(1.0) {
            return OptimizationResult1D {
                x: b,
                f: fb,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    OptimizationResult1D {
        x: b,
        f: fb,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Bisection method for 1D minimization (requires derivative)
pub fn bisection_method(
    f: impl Fn(f64) -> f64,
    df: impl Fn(f64) -> f64,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    let fa = f(a);
    let fb = f(b);
    let mut func_evals = 2;
    let mut deriv_evals = 0;

    for i in 0..max_iter {
        let mid = (a + b) * 0.5;
        let df_mid = df(mid);
        deriv_evals += 1;

        if df_mid.abs() < tol {
            return OptimizationResult1D {
                x: mid,
                f: f(mid),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        if df_mid > 0.0 {
            b = mid;
        } else {
            a = mid;
        }

        if (b - a) < tol {
            let x = (a + b) * 0.5;
            return OptimizationResult1D {
                x,
                f: f(x),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    let x = (a + b) * 0.5;
    OptimizationResult1D {
        x,
        f: f(x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Newton-Raphson method for 1D optimization (requires first and second derivative)
pub fn newton_raphson_1d(
    f: impl Fn(f64) -> f64,
    df: impl Fn(f64) -> f64,
    ddf: impl Fn(f64) -> f64,
    mut x: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    let mut func_evals = 0;
    let mut deriv_evals = 0;

    for i in 0..max_iter {
        let fx = f(x);
        func_evals += 1;
        let dfx = df(x);
        deriv_evals += 1;
        let ddfx = df(x);
        deriv_evals += 1;

        if ddfx.abs() < 1e-15 {
            return OptimizationResult1D {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: false,
                message: "Second derivative too small".to_string(),
            };
        }

        let delta = dfx / ddfx;
        x -= delta;

        if delta.abs() < tol {
            return OptimizationResult1D {
                x,
                f: f(x),
                iterations: i + 1,
                function_evaluations: func_evals + 1,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    OptimizationResult1D {
        x,
        f: f(x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Secant method for 1D optimization (requires only function values)
pub fn secant_method(
    f: impl Fn(f64) -> f64,
    mut x0: f64,
    mut x1: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    let f0 = f(x0);
    let f1 = f(x1);
    let mut func_evals = 2;

    for i in 0..max_iter {
        let df = (f1 - f0) / (x1 - x0);

        if df.abs() < tol {
            return OptimizationResult1D {
                x: x1,
                f: f1,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        let x2 = x1 - f1 / df;
        let f2 = f(x2);
        func_evals += 1;

        if (x2 - x1).abs() < tol {
            return OptimizationResult1D {
                x: x2,
                f: f2,
                iterations: i + 1,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        x0 = x1;
        x1 = x2;
    }

    OptimizationResult1D {
        x: x1,
        f: f1,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Halley's method for 1D optimization (cubic convergence, requires 1st and 2nd derivatives)
pub fn halley_method(
    f: impl Fn(f64) -> f64,
    df: impl Fn(f64) -> f64,
    ddf: impl Fn(f64) -> f64,
    mut x: f64,
    tol: f64,
    max_iter: usize,
) -> OptimizationResult1D {
    for i in 0..max_iter {
        let dfx = df(x);
        let ddfx = df(x);

        if ddfx.abs() < 1e-15 {
            return OptimizationResult1D {
                x,
                f: f(x),
                iterations: i,
                function_evaluations: 0,
                converged: false,
                message: "Second derivative too small".to_string(),
            };
        }

        let delta = 2.0 * dfx / (ddfx + (ddfx.powi(2) - 4.0 * dfx * ddf(x)).sqrt().copysign(ddfx));

        x -= delta;

        if delta.abs() < tol {
            return OptimizationResult1D {
                x,
                f: f(x),
                iterations: i + 1,
                function_evaluations: 0,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    OptimizationResult1D {
        x,
        f: f(x),
        iterations: max_iter,
        function_evaluations: 0,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

// ============================================================================
// Line Search Methods
// ============================================================================

/// Backtracking line search with Armijo condition
/// f: function value at current point
/// grad0: gradient at current point
/// d: search direction
/// alpha: initial step size (typically 1.0)
/// beta: contraction factor (typically 0.5)
pub fn backtracking_line_search(
    f: impl Fn(f64) -> f64,
    f0: f64,
    grad0: f64,
    d: f64,
    mut alpha: f64,
    beta: f64,
    max_iter: usize,
) -> (f64, f64) {
    let slope = grad0 * d;

    if slope >= 0.0 {
        return (alpha, f0); // Not a descent direction
    }

    for _ in 0..max_iter {
        let f_new = f(alpha);
        if f_new <= f0 + 1e-4 * alpha * slope {
            return (alpha, f_new);
        }
        alpha *= beta;
    }

    (alpha, f(alpha))
}

/// Interpolation line search (cubic)
pub fn interpolation_line_search(
    f: impl Fn(f64) -> f64,
    f0: f64,
    grad0: f64,
    d: f64,
    max_iter: usize,
) -> (f64, f64) {
    let slope = grad0 * d;
    let mut alpha_lo = 0.0;
    let mut alpha_hi = 1.0;
    let mut f_lo = f0;
    let mut f_hi = f(alpha_hi);

    for _ in 0..max_iter {
        // Cubic interpolation
        let denom = (alpha_lo - alpha_hi).powi(3);
        let a = (f_hi - f_lo - slope * (alpha_hi - alpha_lo)) / denom;
        let b = (alpha_hi * (f_lo - f0 - slope * alpha_lo) - alpha_lo * (f_hi - f0 - slope * alpha_hi)) / denom;

        if a.abs() < 1e-10 {
            // Fall back to quadratic
            if slope.abs() < 1e-10 {
                return (0.0, f0);
            }
            let alpha_star = -slope / (2.0 * a);
            return (alpha_star.max(0.0).min(alpha_hi), f(alpha_star));
        }

        let alpha_star = if b > 0.0 {
            (-b + (b * b - 3.0 * a * slope).sqrt()) / (3.0 * a)
        } else {
            (-b - (b * b - 3.0 * a * slope).sqrt()) / (3.0 * a)
        };

        if alpha_star <= 0.0 || alpha_star >= alpha_hi {
            return (alpha_hi * 0.5, f(alpha_hi * 0.5));
        }

        let f_star = f(alpha_star);

        if f_star < f_lo {
            return (alpha_star, f_star);
        }

        if alpha_star > alpha_lo {
            alpha_hi = alpha_star;
            f_hi = f_star;
        } else {
            alpha_lo = alpha_star;
            f_lo = f_star;
        }
    }

    ((alpha_lo + alpha_hi) * 0.5, f((alpha_lo + alpha_hi) * 0.5))
}

/// Zoom phase of line search
pub fn zoom(
    f: impl Fn(f64) -> f64,
    mut lo: f64,
    mut hi: f64,
    f_lo: f64,
    f_hi: f64,
    grad0: f64,
    max_iter: usize,
) -> (f64, f64) {
    let slope = grad0;

    for _ in 0..max_iter {
        let alpha_j = (lo + hi) * 0.5;
        let f_j = f(alpha_j);

        // Sufficient decrease condition
        if f_j > f_lo + 1e-4 * alpha_j * slope || f_j >= f_lo {
            hi = alpha_j;
            continue;
        }

        // Curvature condition
        let df_j = (f_j - f_lo) / (alpha_j - lo);
        if df_j.abs() < -0.9 * slope {
            return (alpha_j, f_j);
        }

        if df_j >= 0.0 {
            hi = lo;
            f_hi = f_lo;
            lo = alpha_j;
            f_lo = f_j;
        } else {
            lo = alpha_j;
            f_lo = f_j;
        }
    }

    (lo, f_lo)
}

// ============================================================================
// Multi-Dimensional Unconstrained Optimization
// ============================================================================

/// Basic gradient descent
pub fn gradient_descent(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lr: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0.to_vec();
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        x = vec_sub(&x, &vec_scale(&grad, lr));
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Gradient descent with momentum
pub fn momentum_gradient_descent(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lr: f64,
    momentum: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut velocity = vec![0.0; n];
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        velocity = vec_scale(&velocity, momentum);
        velocity = vec_sub(&velocity, &vec_scale(&grad, lr));
        x = vec_add(&x, &velocity);
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Nesterov accelerated gradient descent
pub fn nesterov_gradient_descent(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lr: f64,
    momentum: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut y = x0.to_vec();
    let mut velocity = vec![0.0; n];
    let mut func_evals = 0;

    for i in 0..max_iter {
        let grad = grad_f(&y);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: f(&x),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        velocity = vec_scale(&velocity, momentum);
        velocity = vec_sub(&velocity, &vec_scale(&grad, lr));
        x = vec_add(&y, &velocity);
        y = vec_add(&x, &vec_scale(&vec_sub(&x, &y), momentum));

        let fx = f(&x);
        func_evals += 1;
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Adagrad optimizer - adapts learning rate per parameter
pub fn adagrad(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lr: f64,
    eps: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut sum_sq_grad = vec![eps; n];
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Accumulate squared gradients
        for j in 0..n {
            sum_sq_grad[j] += grad[j] * grad[j];
        }

        // Compute adaptive learning rate and update
        for j in 0..n {
            let adaptive_lr = lr / sum_sq_grad[j].sqrt();
            x[j] -= adaptive_lr * grad[j];
        }
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// RMSprop optimizer - exponential moving average of squared gradients
pub fn rmsprop(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lr: f64,
    rho: f64,
    eps: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut eg2 = vec![eps; n];
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Update exponential moving average of squared gradients
        for j in 0..n {
            eg2[j] = rho * eg2[j] + (1.0 - rho) * grad[j] * grad[j];
            let adaptive_lr = lr / (eg2[j].sqrt() + eps);
            x[j] -= adaptive_lr * grad[j];
        }
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Adam optimizer - Adaptive Moment Estimation
pub fn adam(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lr: f64,
    beta1: f64,
    beta2: f64,
    eps: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut m = vec![0.0; n]; // First moment
    let mut v = vec![0.0; n]; // Second moment
    let mut func_evals = 0;

    for t in 1..=max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: t - 1,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Update biased first moment estimate
        for j in 0..n {
            m[j] = beta1 * m[j] + (1.0 - beta1) * grad[j];
            v[j] = beta2 * v[j] + (1.0 - beta2) * grad[j] * grad[j];
        }

        // Bias correction
        let m_hat = m.iter().enumerate().map(|(j, &mj)| mj / (1.0 - beta1.powi(t as i32))).collect::<Vec<_>>();
        let v_hat = v.iter().enumerate().map(|(j, &vj)| vj / (1.0 - beta2.powi(t as i32))).collect::<Vec<_>>();

        // Update parameters
        for j in 0..n {
            let step = lr * m_hat[j] / (v_hat[j].sqrt() + eps);
            x[j] -= step;
        }
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Conjugate Gradient method for smooth functions
pub fn conjugate_gradient(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut grad = grad_f(&x);
    let mut func_evals = 0;

    if norm(&grad) < tol {
        return OptimizationResult {
            x,
            f: f(&x),
            iterations: 0,
            function_evaluations: 1,
            converged: true,
            message: "Converged".to_string(),
        };
    }

    let mut d = vec_neg(&grad);
    let mut r = vec_neg(&grad);

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;

        // Line search
        let (alpha, _) = backtracking_line_search(
            |a| f(&vec_add(&x, &vec_scale(&d, a))),
            fx,
            dot(&grad, &d),
            1.0,
            0.5,
            100,
        );

        x = vec_add(&x, &vec_scale(&d, alpha));
        let grad_old = grad;
        grad = grad_f(&x);
        func_evals += 1;

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: f(&x),
                iterations: i + 1,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Compute beta (Polak-Ribiere formula)
        let beta = (dot(&grad, &grad) - dot(&grad, &grad_old)) / norm_sq(&grad_old);
        let beta = beta.max(0.0); // Ensure descent direction

        d = vec_add(&grad, &vec_scale(&d, beta));
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// BFGS quasi-Newton method
pub fn bfgs(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0;
    let mut B = vec![vec![0.0; n]; n];

    // Initialize B as identity
    for i in 0..n {
        B[i][i] = 1.0;
    }

    let mut grad = grad_f(&x);
    let mut func_evals = 0;

    if norm(&grad) < tol {
        return OptimizationResult {
            x,
            f: f(&x),
            iterations: 0,
            function_evaluations: 1,
            converged: true,
            message: "Converged".to_string(),
        };
    }

    for _ in 0..max_iter {
        // Solve B * p = -grad for p
        let p = solve_linear_system(&B, &vec_neg(&grad));

        // Line search
        let fx = f(&x);
        func_evals += 1;
        let (alpha, _) = backtracking_line_search(
            |a| f(&vec_add(&x, &vec_scale(&p, a))),
            fx,
            dot(&grad, &p),
            1.0,
            0.5,
            100,
        );

        let x_new = vec_add(&x, &vec_scale(&p, alpha));
        let grad_new = grad_f(&x_new);
        func_evals += 1;

        let s = vec_sub(&x_new, &x);
        let y = vec_sub(&grad_new, &grad);

        let sy = dot(&s, &y);

        if sy.abs() > 1e-10 {
            // BFGS update
            let Bs = mat_vec_mul(&B, &s);
            let sBs = dot(&s, &Bs);

            for i in 0..n {
                for j in 0..n {
                    B[i][j] += y[i] * y[j] / sy - Bs[i] * Bs[j] / sBs;
                }
            }
        }

        x = x_new;
        grad = grad_new;

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: f(&x),
                iterations: _ + 1,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Limited-memory BFGS (L-BFGS)
pub fn lbfgs(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    mut x0: Vec<f64>,
    m: usize,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut s_history: Vec<Vec<f64>> = Vec::new();
    let mut y_history: Vec<Vec<f64>> = Vec::new();
    let mut grad = grad_f(&x0);
    let mut func_evals = 0;

    if norm(&grad) < tol {
        return OptimizationResult {
            x: x0,
            f: f(&x0),
            iterations: 0,
            function_evaluations: 1,
            converged: true,
            message: "Converged".to_string(),
        };
    }

    for _ in 0..max_iter {
        // Two-loop recursion to compute H * grad
        let mut q = grad.clone();
        let mut alphas = Vec::new();

        for (s, y) in s_history.iter().zip(y_history.iter()).rev() {
            let rho = 1.0 / dot(s, y);
            let alpha = rho * dot(s, &q);
            alphas.push(alpha);
            q = vec_sub(&q, &vec_scale(y, alpha));
        }

        let gamma = if !s_history.is_empty() {
            let last_s = s_history.last().unwrap();
            let last_y = y_history.last().unwrap();
            dot(last_s, last_y) / dot(last_y, last_y)
        } else {
            1.0
        };

        let mut z = vec_scale(&q, gamma);

        for (s, y) in s_history.iter().zip(y_history.iter()) {
            let rho = 1.0 / dot(s, y);
            let beta = rho * dot(y, &z);
            z = vec_add(&z, &vec_scale(s, alphas.last().copied().unwrap_or(0.0) - beta));
        }

        let p = vec_neg(&z);

        // Line search
        let fx = f(&x0);
        func_evals += 1;
        let (alpha, _) = backtracking_line_search(
            |a| f(&vec_add(&x0, &vec_scale(&p, a))),
            fx,
            dot(&grad, &p),
            1.0,
            0.5,
            100,
        );

        let x_new = vec_add(&x0, &vec_scale(&p, alpha));
        let grad_new = grad_f(&x_new);
        func_evals += 1;

        let s = vec_sub(&x_new, &x0);
        let y = vec_sub(&grad_new, &grad);

        if dot(&s, &y) > 1e-10 {
            s_history.push(s.clone());
            y_history.push(y.clone());

            if s_history.len() > m {
                s_history.remove(0);
                y_history.remove(0);
            }
        }

        x0 = x_new;
        grad = grad_new;

        if norm(&grad) < tol {
            return OptimizationResult {
                x: x0,
                f: f(&x0),
                iterations: _ + 1,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    OptimizationResult {
        x: x0,
        f: f(&x0),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Full Newton method (requires Hessian)
pub fn newton_method(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>>,
    hess_f: impl Fn(&[f64]) -> Vec<Vec<f64>>,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0;
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);
        func_evals += 1;
        let hess = hess_f(&x);
        func_evals += 1;

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Solve H * p = -grad
        let p = solve_linear_system(&hess, &vec_neg(&grad));
        x = vec_add(&x, &p);
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// General quasi-Newton method (uses numerical Hessian)
pub fn quasi_newton(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    bfgs(f, grad_f, x0, max_iter, tol)
}

/// Nelder-Mead simplex method (derivative-free)
pub fn nelder_mead(
    f: impl Fn(&[f64]) -> f64,
    x0: &[f64],
    alpha: f64,  // Reflection coefficient (typically 1.0)
    gamma: f64,  // Expansion coefficient (typically 2.0)
    rho: f64,    // Contraction coefficient (typically 0.5)
    sigma: f64,  // Shrink coefficient (typically 0.5)
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();
    let mut simplex = Vec::with_capacity(n + 1);

    // Initialize simplex
    simplex.push(x0.to_vec());
    for i in 0..n {
        let mut point = x0.to_vec();
        point[i] += 0.05.max(0.5); // Avoid collapse if step is too small
        simplex.push(point);
    }

    let mut func_evals = 0;

    // Evaluate initial simplex
    let mut values: Vec<f64> = simplex.iter().map(|x| { func_evals += 1; f(x) }).collect();

    for _ in 0..max_iter {
        // Sort simplex by function values
        let mut indices: Vec<usize> = (0..=n).collect();
        indices.sort_by(|&a, &b| values[a].partial_cmp(&values[b]).unwrap());

        // Check convergence
        let f_best = values[indices[0]];
        let f_worst = values[indices[n]];

        let sum_sq = indices.iter().map(|&i| values[i]).sum::<f64>() / (n + 1) as f64;
        let spread = (indices.iter().map(|&i| (values[i] - sum_sq).powi(2)).sum::<f64>() / (n + 1) as f64).sqrt();

        if spread < tol {
            return OptimizationResult {
                x: simplex[indices[0]].clone(),
                f: f_best,
                iterations: _,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Centroid of all points except worst
        let mut centroid = vec![0.0; n];
        for &i in &indices[..n] {
            centroid = vec_add(&centroid, &simplex[i]);
        }
        centroid = vec_scale(&centroid, 1.0 / n as f64);

        // Reflection
        let x_r = vec_add(&centroid, &vec_scale(&vec_sub(&centroid, &simplex[indices[n]]), alpha));
        let f_r = f(&x_r);
        func_evals += 1;

        if f_r < values[indices[0]] {
            // Try expansion
            let x_e = vec_add(&centroid, &vec_scale(&vec_sub(&x_r, &centroid), gamma));
            let f_e = f(&x_e);
            func_evals += 1;

            if f_e < f_r {
                simplex[indices[n]] = x_e;
                values[indices[n]] = f_e;
            } else {
                simplex[indices[n]] = x_r;
                values[indices[n]] = f_r;
            }
        } else if f_r < values[indices[n - 1]] {
            simplex[indices[n]] = x_r;
            values[indices[n]] = f_r;
        } else {
            // Contraction
            if f_r < values[indices[n]] {
                // Outside contraction
                let x_c = vec_add(&centroid, &vec_scale(&vec_sub(&x_r, &centroid), rho));
                let f_c = f(&x_c);
                func_evals += 1;

                if f_c <= f_r {
                    simplex[indices[n]] = x_c;
                    values[indices[n]] = f_c;
                } else {
                    // Shrink
                    for &i in &indices[1..] {
                        simplex[i] = vec_add(&simplex[indices[0]], &vec_scale(&vec_sub(&simplex[i], &simplex[indices[0]]), sigma));
                        values[i] = f(&simplex[i]);
                        func_evals += 1;
                    }
                }
            } else {
                // Inside contraction
                let x_c = vec_add(&centroid, &vec_scale(&vec_sub(&simplex[indices[n]], &centroid), rho));
                let f_c = f(&x_c);
                func_evals += 1;

                if f_c < values[indices[n]] {
                    simplex[indices[n]] = x_c;
                    values[indices[n]] = f_c;
                } else {
                    // Shrink
                    for &i in &indices[1..] {
                        simplex[i] = vec_add(&simplex[indices[0]], &vec_scale(&vec_sub(&simplex[i], &simplex[indices[0]]), sigma));
                        values[i] = f(&simplex[i]);
                        func_evals += 1;
                    }
                }
            }
        }
    }

    // Return best point
    let mut best_idx = 0;
    let mut best_val = f64::INFINITY;
    for i in 0..=n {
        if values[i] < best_val {
            best_val = values[i];
            best_idx = i;
        }
    }

    OptimizationResult {
        x: simplex[best_idx].clone(),
        f: best_val,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Powell's direction set method
pub fn powell_method(
    f: impl Fn(&[f64]) -> f64,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();

    // Initialize search directions as standard basis vectors
    let mut dirs: Vec<Vec<f64>> = (0..n).map(|i| {
        let mut d = vec![0.0; n];
        d[i] = 1.0;
        d
    }).collect();

    let mut func_evals = 0;

    for _ in 0..max_iter {
        let x_start = x0.clone();
        let mut f_start = f(&x0);
        func_evals += 1;

        // Save original point
        let x_start = x0.clone();

        // Minimize along each direction
        for i in 0..n {
            let result = golden_section_search(
                |alpha| f(&vec_add(&x0, &vec_scale(&dirs[i], alpha))),
                -10.0,
                10.0,
                tol * 0.1,
                100,
            );
            x0 = vec_add(&x0, &vec_scale(&dirs[i], result.x));
            func_evals += result.function_evaluations;
        }

        if norm(&vec_sub(&x0, &x_start)) < tol {
            return OptimizationResult {
                x: x0,
                f: f(&x0),
                iterations: _,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Get new direction (difference between start and end)
        let new_dir = vec_scale(&vec_sub(&x0, &x_start), 1.0 / norm(&vec_sub(&x0, &x_start)));

        // Update directions
        dirs.remove(0);
        dirs.push(new_dir);
    }

    OptimizationResult {
        x: x0,
        f: f(&x0),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

// ============================================================================
// Constrained Optimization
// ============================================================================

/// Projected gradient descent for box constraints
pub fn gradient_descent_projected(
    f: impl Fn(&[f64]) -> f64,
    grad_f: impl Fn(&[f64]) -> Vec<f64>,
    x0: &[f64],
    lower: &[f64],
    upper: &[f64],
    lr: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0.to_vec();
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x);
        func_evals += 1;
        let grad = grad_f(&x);

        if norm(&grad) < tol {
            return OptimizationResult {
                x,
                f: fx,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        let x_temp = vec_sub(&x, &vec_scale(&grad, lr));
        x = project_to_box(&x_temp, lower, upper);
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Barrier method for inequality constraints (interior point)
/// constraints: functions g_i(x) <= 0
pub fn barrier_method(
    f: impl Fn(&[f64]) -> f64,
    constraints: Vec<impl Fn(&[f64]) -> f64>,
    mut x0: Vec<f64>,
    mu0: f64,
    rho: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0;
    let mut mu = mu0;
    let mut func_evals = 0;

    for i in 0..max_iter {
        // Create barrier objective
        let barrier_f = |x: &[f64]| {
            let barrier = constraints.iter()
                .map(|c| {
                    let g = c(x);
                    if g >= -1e-10 { -1.0 / g } else { f64::INFINITY }
                })
                .sum::<f64>();
            f(x) + mu * barrier
        };

        // Initial point check
        let feasible = constraints.iter().all(|c| c(&x) < -1e-10);
        if !feasible {
            x = x.iter().map(|&xi| xi + 0.1).collect();
            continue;
        }

        // Optimize barrier problem
        let result = lbfgs(
            &barrier_f,
            |x| numerical_gradient(&barrier_f, x, 1e-8),
            x.clone(),
            5,
            50,
            tol,
        );

        x = result.x;
        func_evals += result.function_evaluations;

        // Check constraint violation
        let max_violation = constraints.iter()
            .map(|c| c(&x).max(0.0))
            .fold(0.0, f64::max);

        if max_violation < tol {
            return OptimizationResult {
                x,
                f: f(&x),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        mu *= rho;
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Penalty method for constraints
pub fn penalty_method(
    f: impl Fn(&[f64]) -> f64,
    constraints: Vec<impl Fn(&[f64]) -> f64>,
    mut x0: Vec<f64>,
    sigma0: f64,
    rho: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0;
    let mut sigma = sigma0;
    let mut func_evals = 0;

    for i in 0..max_iter {
        // Create penalized objective
        let penalty_f = |x: &[f64]| {
            let penalty = constraints.iter()
                .map(|c| {
                    let g = c(x);
                    g.max(0.0).powi(2)
                })
                .sum::<f64>();
            f(x) + sigma * penalty
        };

        // Optimize penalized problem
        let result = lbfgs(
            &penalty_f,
            |x| numerical_gradient(&penalty_f, x, 1e-8),
            x.clone(),
            5,
            50,
            tol,
        );

        x = result.x;
        func_evals += result.function_evaluations;

        // Check constraint violation
        let max_violation = constraints.iter()
            .map(|c| c(&x).max(0.0))
            .fold(0.0, f64::max);

        if max_violation < tol {
            return OptimizationResult {
                x,
                f: f(&x),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        sigma *= rho;
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Augmented Lagrangian method
pub fn augmented_lagrangian(
    f: impl Fn(&[f64]) -> f64,
    constraints: Vec<impl Fn(&[f64]) -> f64>,
    mut x0: Vec<f64>,
    lambda0: Vec<f64>,
    mu0: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0;
    let mut lambda = lambda0;
    let mut mu = mu0;
    let mut func_evals = 0;

    for i in 0..max_iter {
        // Create augmented Lagrangian
        let aug_lagr = |x: &[f64]| {
            let mut lag = f(x);
            for (j, c) in constraints.iter().enumerate() {
                let g = c(x);
                lag += lambda[j] * g + 0.5 * mu * g * g;
            }
            lag
        };

        // Optimize augmented Lagrangian
        let result = lbfgs(
            &aug_lagr,
            |x| numerical_gradient(&aug_lagr, x, 1e-8),
            x.clone(),
            5,
            100,
            tol,
        );

        x = result.x;
        func_evals += result.function_evaluations;

        // Update Lagrange multipliers
        let mut max_violation = 0.0;
        for (j, c) in constraints.iter().enumerate() {
            let g = c(x);
            lambda[j] += mu * g;
            max_violation = max_violation.max(g.abs());
        }

        if max_violation < tol && norm(&vec_scale(&vec_neg(&constraints.iter().enumerate().map(|(j, c)| c(&x)).collect::<Vec<_>>(), 0.0), 0.0)) < tol {
            return OptimizationResult {
                x,
                f: f(&x),
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        mu *= 1.1; // Increase penalty parameter
    }

    OptimizationResult {
        x,
        f: f(&x),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

// ============================================================================
// Least Squares
// ============================================================================

/// Gauss-Newton method for nonlinear least squares
/// f_residual: returns vector of residuals r_i(x)
pub fn gauss_newton(
    f_residual: impl Fn(&[f64]) -> Vec<f64>,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut func_evals = 0;

    for i in 0..max_iter {
        let residuals = f_residual(&x0);
        func_evals += 1;
        let jacobian = numerical_jacobian(&f_residual, &x0, 1e-8);
        func_evals += x0.len();

        // Compute J^T J and J^T r
        let n = x0.len();
        let m = residuals.len();

        let mut jtj = vec![vec![0.0; n]; n];
        let mut jtr = vec![0.0; n];

        for p in 0..n {
            for q in 0..n {
                jtj[p][q] = (0..m).map(|k| jacobian[k][p] * jacobian[k][q]).sum();
            }
            jtr[p] = (0..m).map(|k| jacobian[k][p] * residuals[k]).sum();
        }

        // Solve J^T J * delta = -J^T r
        let delta = solve_linear_system(&jtj, &vec_neg(&jtr));
        x0 = vec_add(&x0, &delta);

        let residual_norm = norm(&residuals);
        if residual_norm < tol || norm(&delta) < tol {
            return OptimizationResult {
                x: x0,
                f: 0.5 * residual_norm * residual_norm,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    let residuals = f_residual(&x0);
    OptimizationResult {
        x: x0,
        f: 0.5 * norm_sq(&residuals),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Levenberg-Marquardt algorithm for nonlinear least squares
pub fn levenberg_marquardt(
    f_residual: impl Fn(&[f64]) -> Vec<f64>,
    mut x0: Vec<f64>,
    lambda0: f64,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut x = x0;
    let mut lambda = lambda0;
    let n = x.len();
    let mut func_evals = 0;

    for _ in 0..max_iter {
        let residuals = f_residual(&x);
        func_evals += 1;
        let jacobian = numerical_jacobian(&f_residual, &x, 1e-8);

        // Compute J^T J
        let mut jtj = vec![vec![0.0; n]; n];
        for p in 0..n {
            for q in 0..n {
                jtj[p][q] = (0..residuals.len()).map(|k| jacobian[k][p] * jacobian[k][q]).sum();
            }
        }

        // Add damping: J^T J + lambda * diag(J^T J)
        for i in 0..n {
            jtj[i][i] *= 1.0 + lambda;
        }

        let jtr: Vec<f64> = (0..n).map(|p| {
            (0..residuals.len()).map(|k| jacobian[k][p] * residuals[k]).sum()
        }).collect();

        let delta = solve_linear_system(&jtj, &vec_neg(&jtr));
        let x_new = vec_add(&x, &delta);

        let residual_norm = norm(&residuals);
        let residual_new = f_residual(&x_new);
        let residual_new_norm = norm(&residual_new);
        func_evals += 1;

        if residual_new_norm < residual_norm {
            x = x_new;
            lambda *= 0.1; // Decrease damping
        } else {
            lambda *= 10.0; // Increase damping
        }

        if residual_new_norm < tol || norm(&delta) < tol {
            return OptimizationResult {
                x,
                f: 0.5 * residual_new_norm * residual_new_norm,
                iterations: _,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }
    }

    OptimizationResult {
        x,
        f: 0.5 * norm_sq(&f_residual(&x)),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

// ============================================================================
// Global Optimization
// ============================================================================

/// Simulated Annealing
pub fn simulated_annealing(
    f: impl Fn(&[f64]) -> f64,
    x0: &[f64],
    T0: f64,
    alpha: f64,
    max_iter: usize,
) -> OptimizationResult {
    let n = x0.len();
    let mut x = x0.to_vec();
    let mut best = x.clone();
    let mut T = T0;
    let mut f_best = f(&best);
    let mut func_evals = 0;

    for i in 0..max_iter {
        // Generate neighbor
        let mut x_new = x.clone();
        let j = i % n;
        x_new[j] += (rand_f64() - 0.5) * 2.0 * T;

        let f_new = f(&x_new);
        func_evals += 1;
        let delta = f_new - f(&x);

        if delta < 0.0 || rand_f64() < (-delta / T).exp() {
            x = x_new;
            if f_new < f_best {
                best = x_new;
                f_best = f_new;
            }
        }

        T *= alpha;
    }

    OptimizationResult {
        x: best,
        f: f_best,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Simulated annealing completed".to_string(),
    }
}

/// Genetic Algorithm
pub fn genetic_algorithm(
    f: impl Fn(&[f64]) -> f64,
    n_pop: usize,
    n_dims: usize,
    max_iter: usize,
    crossover_rate: f64,
    mutation_rate: f64,
) -> OptimizationResult {
    let bounds = vec![(-10.0, 10.0); n_dims];

    // Initialize population
    let mut population: Vec<Vec<f64>> = (0..n_pop)
        .map(|_| bounds.iter().map(|(lo, hi)| lo + rand_f64() * (hi - lo)).collect())
        .collect();

    let mut func_evals = 0;

    for _ in 0..max_iter {
        // Evaluate fitness
        let fitness: Vec<f64> = population.iter()
            .map(|x| { func_evals += 1; f(x) })
            .collect();

        // Find best
        let mut best_idx = 0;
        let mut best_f = f64::INFINITY;
        for (i, &fit) in fitness.iter().enumerate() {
            if fit < best_f {
                best_f = fit;
                best_idx = i;
            }
        }

        // Selection (tournament selection)
        let mut new_pop = vec![population[best_idx].clone()];

        while new_pop.len() < n_pop {
            let i1 = rand_usize(n_pop);
            let i2 = rand_usize(n_pop);
            let parent1 = if fitness[i1] < fitness[i2] { &population[i1] } else { &population[i2] };

            let i3 = rand_usize(n_pop);
            let i4 = rand_usize(n_pop);
            let parent2 = if fitness[i3] < fitness[i4] { &population[i3] } else { &population[i4] };

            // Crossover
            let mut child = if rand_f64() < crossover_rate {
                let split = rand_usize(n_dims);
                let mut c = parent1[..split].to_vec();
                c.extend_from_slice(&parent2[split..]);
                c
            } else {
                parent1.clone()
            };

            // Mutation
            for j in 0..n_dims {
                if rand_f64() < mutation_rate {
                    child[j] = bounds[j].0 + rand_f64() * (bounds[j].1 - bounds[j].0);
                }
            }

            new_pop.push(child);
        }

        population = new_pop;
    }

    // Return best individual
    let mut best_idx = 0;
    let mut best_f = f64::INFINITY;
    for (i, &ind) in population.iter().enumerate() {
        let fit = f(ind);
        func_evals += 1;
        if fit < best_f {
            best_f = fit;
            best_idx = i;
        }
    }

    OptimizationResult {
        x: population[best_idx].clone(),
        f: best_f,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Genetic algorithm completed".to_string(),
    }
}

/// Differential Evolution
pub fn differential_evolution(
    f: impl Fn(&[f64]) -> f64,
    bounds: &[(f64, f64)],
    n_pop: usize,
    max_iter: usize,
    F: f64,   // Mutation factor
    CR: f64,  // Crossover probability
) -> OptimizationResult {
    let n_dims = bounds.len();
    let mut population: Vec<Vec<f64>> = (0..n_pop)
        .map(|_| bounds.iter().map(|(lo, hi)| lo + rand_f64() * (hi - lo)).collect())
        .collect();

    let mut func_evals = 0;

    // Evaluate initial population
    let mut fitness: Vec<f64> = population.iter()
        .map(|x| { func_evals += 1; f(x) })
        .collect();

    for _ in 0..max_iter {
        for i in 0..n_pop {
            // Mutation: pick 3 distinct individuals
            let mut indices: Vec<usize> = (0..n_pop).filter(|&j| j != i).collect();
            shuffle_slice(&mut indices);
            let r1 = indices[0];
            let r2 = indices[1];
            let r3 = indices[2];

            // Create mutant vector
            let mut mutant = vec![0.0; n_dims];
            for j in 0..n_dims {
                mutant[j] = population[r1][j] + F * (population[r2][j] - population[r3][j]);
            }

            // Crossover
            let j_rand = rand_usize(n_dims);
            let mut trial = vec![0.0; n_dims];
            for j in 0..n_dims {
                if j == j_rand || rand_f64() < CR {
                    trial[j] = mutant[j];
                } else {
                    trial[j] = population[i][j];
                }
            }

            // Selection
            let f_trial = f(&trial);
            func_evals += 1;

            if f_trial <= fitness[i] {
                population[i] = trial;
                fitness[i] = f_trial;
            }
        }
    }

    // Return best
    let mut best_idx = 0;
    let mut best_f = f64::INFINITY;
    for (i, &fit) in fitness.iter().enumerate() {
        if fit < best_f {
            best_f = fit;
            best_idx = i;
        }
    }

    OptimizationResult {
        x: population[best_idx].clone(),
        f: best_f,
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Differential evolution completed".to_string(),
    }
}

/// Simple grid search
pub fn grid_search(
    f: impl Fn(&[f64]) -> f64,
    bounds: &[(f64, f64)],
    n_points: usize,
) -> OptimizationResult {
    let n_dims = bounds.len();
    let mut best_x = vec![0.0; n_dims];
    let mut best_f = f64::INFINITY;
    let mut func_evals = 0;

    fn grid_search_recursive(
        f: &impl Fn(&[f64]) -> f64,
        bounds: &[(f64, f64)],
        n_points: usize,
        current: &mut Vec<f64>,
        dim: usize,
        best_x: &mut Vec<f64>,
        best_f: &mut f64,
        func_evals: &mut usize,
    ) {
        if dim == bounds.len() {
            let fx = f(current);
            *func_evals += 1;
            if fx < *best_f {
                *best_f = fx;
                *best_x = current.clone();
            }
            return;
        }

        let (lo, hi) = bounds[dim];
        let step = (hi - lo) / (n_points - 1) as f64;
        for i in 0..n_points {
            current[dim] = lo + step * i as f64;
            grid_search_recursive(f, bounds, n_points, current, dim + 1, best_x, best_f, func_evals);
        }
    }

    let mut current = vec![0.0; n_dims];
    grid_search_recursive(f, bounds, n_points, &mut current, 0, &mut best_x, &mut best_f, &mut func_evals);

    OptimizationResult {
        x: best_x,
        f: best_f,
        iterations: 1,
        function_evaluations: func_evals,
        converged: true,
        message: "Grid search completed".to_string(),
    }
}

// ============================================================================
// Root Finding
// ============================================================================

/// Newton-Raphson for systems of equations
/// f: vector-valued function F(x) = 0
/// df: Jacobian matrix J_ij = dF_i/dx_j
pub fn newton_raphson_system(
    f: impl Fn(&[f64]) -> Vec<f64>,
    df: impl Fn(&[f64]) -> Vec<Vec<f64>>,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x0);
        func_evals += 1;

        if norm(&fx) < tol {
            return OptimizationResult {
                x: x0,
                f: 0.0,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        let jac = df(&x0);
        let delta = solve_linear_system(&jac, &vec_neg(&fx));
        x0 = vec_add(&x0, &delta);
    }

    OptimizationResult {
        x: x0,
        f: norm(&f(&x0)),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

/// Broyden's method for systems of equations (quasi-Newton)
pub fn broyden(
    f: impl Fn(&[f64]) -> Vec<f64>,
    mut x0: Vec<f64>,
    max_iter: usize,
    tol: f64,
) -> OptimizationResult {
    let n = x0.len();

    // Initial Jacobian approximation (identity)
    let mut B = vec![vec![0.0; n]; n];
    for i in 0..n {
        B[i][i] = 1.0;
    }

    let mut func_evals = 0;

    for i in 0..max_iter {
        let fx = f(&x0);
        func_evals += 1;

        if norm(&fx) < tol {
            return OptimizationResult {
                x: x0,
                f: 0.0,
                iterations: i,
                function_evaluations: func_evals,
                converged: true,
                message: "Converged".to_string(),
            };
        }

        // Solve B * delta = -f(x)
        let delta = solve_linear_system(&B, &vec_neg(&fx));
        let x_new = vec_add(&x0, &delta);

        let fx_new = f(&x_new);
        func_evals += 1;

        // Broyden update
        let s = vec_sub(&x_new, &x0);
        let y = vec_sub(&fx_new, &fx);

        let Bs = mat_vec_mul(&B, &s);
        let sBs = dot(&s, &Bs);

        if sBs.abs() > 1e-10 {
            for p in 0..n {
                for q in 0..n {
                    B[p][q] += (y[p] - Bs[p]) * s[q] / sBs;
                }
            }
        }

        x0 = x_new;
    }

    OptimizationResult {
        x: x0,
        f: norm(&f(&x0)),
        iterations: max_iter,
        function_evaluations: func_evals,
        converged: false,
        message: "Maximum iterations reached".to_string(),
    }
}

// ============================================================================
// Linear Algebra Helpers
// ============================================================================

/// Matrix-vector multiplication: A * v
pub fn mat_vec_mul(a: &[Vec<f64>], v: &[f64]) -> Vec<f64> {
    let n = a.len();
    a.iter().map(|row| dot(row, v)).collect()
}

/// Solve linear system Ax = b using Gaussian elimination with partial pivoting
pub fn solve_linear_system(a: &[Vec<f64>], b: &[f64]) -> Vec<f64> {
    let n = a.len();
    let mut aug = a.iter().zip(b.iter()).map(|(row, &bi)| {
        let mut new_row = row.to_vec();
        new_row.push(bi);
        new_row
    }).collect::<Vec<_>>();

    // Forward elimination with partial pivoting
    for col in 0..n {
        // Find pivot
        let mut max_row = col;
        let mut max_val = aug[col][col].abs();
        for row in (col + 1)..n {
            if aug[row][col].abs() > max_val {
                max_val = aug[row][col].abs();
                max_row = row;
            }
        }

        // Swap rows
        aug.swap(col, max_row);

        // Check for singular matrix
        if aug[col][col].abs() < 1e-15 {
            continue;
        }

        // Eliminate
        for row in (col + 1)..n {
            let factor = aug[row][col] / aug[col][col];
            for j in col..=n {
                aug[row][j] -= factor * aug[col][j];
            }
        }
    }

    // Back substitution
    let mut x = vec![0.0; n];
    for i in (0..n).rev() {
        if aug[i][i].abs() < 1e-15 {
            x[i] = 0.0;
            continue;
        }
        x[i] = aug[i][n];
        for j in (i + 1)..n {
            x[i] -= aug[i][j] * x[j];
        }
        x[i] /= aug[i][i];
    }

    x
}

/// Cholesky decomposition: A = L * L^T (A must be symmetric positive definite)
pub fn cholesky(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut L = vec![vec![0.0; n]; n];

    for i in 0..n {
        for j in 0..=i {
            let sum: f64 = (0..j).map(|k| L[i][k] * L[j][k]).sum();

            if i == j {
                let val = a[i][i] - sum;
                if val <= 0.0 {
                    return None; // Not positive definite
                }
                L[i][j] = val.sqrt();
            } else {
                L[i][j] = (a[i][j] - sum) / L[j][j];
            }
        }
    }

    Some(L)
}

// ============================================================================
// Random Number Generation Helpers
// ============================================================================

use std::time::{SystemTime, UNIX_EPOCH};

static mut RNG_STATE: u64 = 0;

fn init_rng() {
    unsafe {
        if RNG_STATE == 0 {
            RNG_STATE = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos() as u64;
        }
    }
}

fn rand_f64() -> f64 {
    init_rng();
    unsafe {
        // Linear congruential generator
        RNG_STATE = RNG_STATE.wrapping_mul(6364136223846793005).wrapping_add(1);
        let val = (RNG_STATE >> 33) as f64 / (u32::MAX >> 1) as f64;
        val
    }
}

fn rand_usize(max: usize) -> usize {
    (rand_f64() * max as f64) as usize % max
}

fn shuffle_slice<T>(slice: &mut [usize]) {
    for i in (1..slice.len()).rev() {
        let j = rand_usize(i + 1);
        slice.swap(i, j);
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_golden_section() {
        // Minimize (x - 2)^2
        let result = golden_section_search(|x| (x - 2.0).powi(2), 0.0, 5.0, 1e-10, 100);
        assert!(result.converged);
        assert!((result.x - 2.0).abs() < 1e-6);
    }

    #[test]
    fn test_brent() {
        // Minimize sin(x)
        let result = brent_method(|x| x.sin(), -1.0, 2.0, 1e-10, 100);
        assert!(result.converged);
        assert!((result.x - (-std::f64::consts::FRAC_PI_2)).abs() < 1e-6);
    }

    #[test]
    fn test_gradient_descent() {
        // Minimize (x - 3)^2 + (y - 4)^2
        let f = |x: &[f64]| (x[0] - 3.0).powi(2) + (x[1] - 4.0).powi(2);
        let grad = |x: &[f64]| vec![2.0 * (x[0] - 3.0), 2.0 * (x[1] - 4.0)];

        let result = gradient_descent(f, grad, &[0.0, 0.0], 0.1, 100, 1e-10);
        assert!(result.converged);
        assert!((result.x[0] - 3.0).abs() < 1e-4);
        assert!((result.x[1] - 4.0).abs() < 1e-4);
    }

    #[test]
    fn test_newton_raphson_1d() {
        // Find minimum of (x - 5)^4
        let f = |x: f64| (x - 5.0).powi(4);
        let df = |x: f64| 4.0 * (x - 5.0).powi(3);
        let ddf = |x: f64| 12.0 * (x - 5.0).powi(2);

        let result = newton_raphson_1d(f, df, ddf, 0.0, 1e-10, 50);
        assert!(result.converged);
        assert!((result.x - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_nelder_mead() {
        // Minimize sphere function
        let f = |x: &[f64]| x.iter().map(|&xi| xi.powi(2)).sum();

        let result = nelder_mead(f, &[3.0, 4.0], 1.0, 2.0, 0.5, 0.5, 100, 1e-10);
        assert!(result.converged);
        assert!(result.f < 1e-6);
    }

    #[test]
    fn test_projected_gradient() {
        // Minimize (x - 3)^2 + (y - 3)^2 with box constraints [0, 1] x [0, 1]
        let f = |x: &[f64]| (x[0] - 3.0).powi(2) + (x[1] - 3.0).powi(2);
        let grad = |x: &[f64]| vec![2.0 * (x[0] - 3.0), 2.0 * (x[1] - 3.0)];

        let result = gradient_descent_projected(f, grad, &[0.0, 0.0], &[0.0, 0.0], &[1.0, 1.0], 0.1, 100, 1e-6);
        assert!(result.converged);
        assert!((result.x[0] - 1.0).abs() < 0.01);
        assert!((result.x[1] - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_numerical_gradient() {
        let f = |x: &[f64]| x[0].sin() + x[1].cos();
        let grad = numerical_gradient(f, &[0.5, 0.5], 1e-8);

        assert!((grad[0] - 0.5f64.cos()).abs() < 1e-6);
        assert!((grad[1] + 0.5f64.sin()).abs() < 1e-6);
    }

    #[test]
    fn test_vec_operations() {
        let a = vec![1.0, 2.0, 3.0];
        let b = vec![4.0, 5.0, 6.0];

        assert_eq!(vec_add(&a, &b), vec![5.0, 7.0, 9.0]);
        assert_eq!(vec_sub(&a, &b), vec![-3.0, -3.0, -3.0]);
        assert_eq!(vec_scale(&a, 2.0), vec![2.0, 4.0, 6.0]);
        assert_eq!(dot(&a, &b), 32.0);
    }
}
