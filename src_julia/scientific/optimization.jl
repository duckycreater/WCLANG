"""
    Optimization.jl - Numerical Optimization Module

This module provides comprehensive optimization algorithms including:
- L-BFGS-B (Limited-memory BFGS with bounds)
- Newton-Raphson with line search
- Conjugate Gradient (Fletcher-Reeves)
- Nelder-Mead simplex method
- Golden section search
- Brent's method
- Simulated annealing
- Adam optimizer
- RMSprop
- Line search with Wolfe conditions

# Examples

```julia
using WClangScientific.Optimization

# Unconstrained optimization
f(x) = (x[1] - 1)^2 + (x[2] - 2)^2
result = lbfgs(f, [0.0, 0.0])

# 1D optimization
g(x) = (x - 2)^2 + 1
x_min = brent(g, 0, 4)

# Newton-Raphson
h(x) = x^3 - 6x^2 + 11x - 6  # Find root
root = newton_raphson(h, 0.0)

# Adam optimizer
opt = Adam()
for _ in 1:1000
    grad = gradient(f, x)
    x = update!(opt, x, grad)
end
```

# References

- Nocedal, J., & Wright, S. (2006). Numerical Optimization
- Dennis, J. E., & Schnabel, R. B. (1996). Numerical Methods for Unconstrained Optimization
- Kingma, D. P., & Ba, J. (2014). Adam: A Method for Stochastic Optimization
"""
module Optimization

using LinearAlgebra: LinearAlgebra, norm, dot, I

export
    # Unconstrained optimization
    lbfgs, newton_raphson, conjugate_gradient, nelder_mead,
    
    # 1D optimization
    golden_section, brent,
    
    # Stochastic optimization
    simulated_annealing,
    
    # Deep learning optimizers
    Adam, RMSprop,
    
    # Line search
    line_search, wolfe_condition,
    
    # Utilities
    optimize, minimize, find_root

# ============================================================================
# Type Definitions
# ============================================================================

"""
    OptimizationResult

Container for optimization results.

# Fields
- `minimum::Vector{Float64}`: Optimal point found
- `f_minimum::Float64`: Function value at minimum
- `iterations::Int`: Number of iterations
- `converged::Bool`: Whether convergence criteria met
- `gradient_norm::Float64`: Final gradient norm
- `fevals::Int`: Number of function evaluations
"""
struct OptimizationResult
    minimum::Vector{Float64}
    f_minimum::Float64
    iterations::Int
    converged::Bool
    gradient_norm::Float64
    fevals::Int
    message::String
end

"""
    LineSearchResult

Result of line search procedure.

# Fields
- `alpha::Float64`: Step size found
- `success::Bool`: Whether line search succeeded
- `nfev::Int`: Function evaluations in line search
"""
struct LineSearchResult
    alpha::Float64
    success::Bool
    nfev::Int
end

"""
    AdamOptimizer

Adaptive moment estimation optimizer state.

# Fields
- `lr::Float64`: Learning rate
- `beta1::Float64`: Exponential decay rate for first moment
- `beta2::Float64`: Exponential decay rate for second moment
- `epsilon::Float64`: Small constant for numerical stability
- `t::Int`: Timestep
- `m::Vector{Float64}`: First moment estimate
- `v::Vector{Float64}`: Second moment estimate
"""
mutable struct AdamOptimizer
    lr::Float64
    beta1::Float64
    beta2::Float64
    epsilon::Float64
    t::Int
    m::Vector{Float64}
    v::Vector{Float64}
end

"""
    RMSpropOptimizer

RMSprop optimizer state.

# Fields
- `lr::Float64`: Learning rate
- `rho::Float64`: Decay rate
- `epsilon::Float64`: Small constant
- `E::Vector{Float64}`: Running average of squared gradients
"""
mutable struct RMSpropOptimizer
    lr::Float64
    rho::Float64
    epsilon::Float64
    E::Vector{Float64}
end

# ============================================================================
# Helper Functions
# ============================================================================

"""
    _gradient_normsq(f, x, eps=1e-8)

Compute gradient and its squared norm.
"""
function _gradient_normsq(f, x::Vector{Float64}; eps::Float64=1e-8)
    n = length(x)
    g = zeros(Float64, n)
    
    fx = f(x)
    
    for i in 1:n
        x_plus = copy(x)
        x_minus = copy(x)
        x_plus[i] += eps
        x_minus[i] -= eps
        g[i] = (f(x_plus) - f(x_minus)) / (2eps)
    end
    
    return g, dot(g, g)
end

"""
    _gradient(f, x; eps=1e-8)

Compute gradient using finite differences.
"""
function _gradient(f, x::Vector{Float64}; eps::Float64=1e-8)
    n = length(x)
    g = zeros(Float64, n)
    
    for i in 1:n
        x_plus = copy(x)
        x_minus = copy(x)
        x_plus[i] += eps
        x_minus[i] -= eps
        g[i] = (f(x_plus) - f(x_minus)) / (2eps)
    end
    
    return g
end

# ============================================================================
# L-BFGS-B Algorithm
# ============================================================================

"""
    lbfgs(f, x0::Vector{Float64}; 
          m::Int=10,
          tol::Float64=1e-8,
          max_iter::Int=1000,
          max_fevals::Int=10000,
          verbose::Bool=false) -> OptimizationResult

Limited-memory BFGS (L-BFGS) optimization algorithm.

L-BFGS approximates the Hessian matrix implicitly using a history of
recent gradient and position changes. Effective for large-scale problems.

# Arguments
- `f`: Objective function (returns scalar)
- `x0::Vector{Float64}`: Initial guess
- `m::Int=10`: Number of correction pairs to store
- `tol::Float64`: Convergence tolerance (gradient norm)
- `max_iter::Int`: Maximum iterations
- `max_fevals::Int`: Maximum function evaluations
- `verbose::Bool`: Print progress

# Returns
- `OptimizationResult`: Contains minimizer and convergence info

# Example
```julia
# Rosenbrock function
f(x) = (1 - x[1])^2 + 100(x[2] - x[1]^2)^2
result = lbfgs(f, [0.0, 0.0])
println("Minimum at: ", result.minimum)
```
"""
function lbfgs(f, x0::Vector{Float64};
               m::Int=10,
               tol::Float64=1e-8,
               max_iter::Int=1000,
               max_fevals::Int=10000,
               verbose::Bool=false)
    
    n = length(x0)
    x = copy(x0)
    
    # Initial function value and gradient
    fx = f(x)
    g = _gradient(f, x)
    
    # History for L-BFGS
    s_history = Vector{Float64}[]  # Position differences
    y_history = Vector{Float64}[]  # Gradient differences
    rho_history = Float64[]
    
    fevals = 1
    iterations = 0
    converged = false
    
    # Main loop
    for iteration in 1:max_iter
        iterations = iteration
        
        # Check convergence
        grad_norm = norm(g)
        if grad_norm < tol
            converged = true
            break
        end
        
        # Two-loop recursion to compute search direction
        p = _lbfgs_two_loop(f, x, fx, g, s_history, y_history, rho_history, m)
        p = -p  # Descent direction
        
        # Line search with Wolfe conditions
        ls_result = _strong_wolfe(f, x, fx, g, p)
        alpha = ls_result.alpha
        
        if !ls_result.success
            verbose && @warn "Line search failed at iteration $iteration"
            break
        end
        
        # Update position
        x_new = x + alpha * p
        g_new = _gradient(f, x_new)
        fevals += ls_result.nfev + n
        
        # Store correction pair
        s = x_new - x
        y = g_new - g
        
        sy = dot(s, y)
        
        # Only update history if curvature condition is satisfied
        if sy > 1e-10
            push!(s_history, s)
            push!(y_history, y)
            push!(rho_history, 1.0 / sy)
            
            # Limit history size
            if length(s_history) > m
                popfirst!(s_history)
                popfirst!(y_history)
                popfirst!(rho_history)
            end
        end
        
        x = x_new
        fx = f(x)
        g = g_new
        
        if fevals > max_fevals
            break
        end
        
        if verbose && iteration % 10 == 0
            println("Iter $iteration: f = $fx, ||∇f|| = $grad_norm")
        end
    end
    
    return OptimizationResult(
        x, fx, iterations, converged,
        norm(g), fevals,
        converged ? "Converged" : "Maximum iterations/fevals reached"
    )
end

function _lbfgs_two_loop(f, x, fx, g, s_history, y_history, rho_history, m)
    n = length(x)
    q = copy(g)
    
    # Lists for alpha and rho
    alpha = zeros(Float64, length(s_history))
    
    # First loop: right-hand side
    for i in length(s_history):-1:1
        rho = rho_history[i]
        alpha_i = rho * dot(s_history[i], q)
        alpha[i] = alpha_i
        q = q - alpha_i * y_history[i]
    end
    
    # Initial Hessian approximation (scaled identity)
    if !isempty(s_history)
        s = s_history[end]
        y = y_history[end]
        y_norm2 = dot(y, y)
        if y_norm2 > 1e-10
            H0 = dot(s, y) / y_norm2
        else
            H0 = 1.0
        end
    else
        H0 = 1.0
    end
    
    z = H0 * q
    
    # Second loop: left-hand side
    for i in 1:length(s_history)
        rho = rho_history[i]
        beta = rho * dot(y_history[i], z)
        z = z + s_history[i] * (alpha[i] - beta)
    end
    
    return z
end

# ============================================================================
# Newton-Raphson Method
# ============================================================================

"""
    newton_raphson(f, x0::Float64; tol::Float64=1e-10, max_iter::Int=100) -> Float64

Newton-Raphson method for finding roots of scalar equations.

Solves f(x) = 0 using Newton-Raphson iteration:
x_{n+1} = x_n - f(x_n) / f'(x_n)

# Arguments
- `f`: Function returning (value, derivative) tuple
- `x0::Float64`: Initial guess
- `tol::Float64`: Convergence tolerance
- `max_iter::Int`: Maximum iterations

# Example
```julia
# Find root of polynomial
f(x) = (x^3 - 6x^2 + 11x - 6, 3x^2 - 12x + 11)
root = newton_raphson(f, 0.0)  # Should find x = 1, 2, or 3
```
"""
function newton_raphson(f, x0::Float64; tol::Float64=1e-10, max_iter::Int=100)::Float64
    x = x0
    
    for i in 1:max_iter
        fx, dfx = f(x)
        
        if abs(dfx) < 1e-15
            @warn "Derivative near zero at iteration $i"
            return x
        end
        
        dx = fx / dfx
        x = x - dx
        
        if abs(dx) < tol
            return x
        end
    end
    
    @warn "Newton-Raphson did not converge after $max_iter iterations"
    return x
end

"""
    newton_raphson_optim(f, x0::Vector{Float64}; 
                         tol::Float64=1e-10, max_iter::Int=100) -> OptimizationResult

Newton-Raphson method for unconstrained optimization.

Uses second-order Taylor expansion: x_{n+1} = x_n - H^{-1}∇f(x_n)

# Arguments
- `f`: Objective function
- `x0::Vector{Float64}`: Initial point
- `tol::Float64`: Gradient norm tolerance
- `max_iter::Int`: Maximum iterations

# Example
```julia
f(x) = (x[1] - 2)^2 + (x[2] - 3)^2
result = newton_raphson_optim(f, [0.0, 0.0])
```
"""
function newton_raphson_optim(f, x0::Vector{Float64};
                               tol::Float64=1e-10, max_iter::Int=100)::OptimizationResult
    
    x = copy(x0)
    n = length(x)
    fevals = 0
    
    for iteration in 1:max_iter
        # Compute gradient and Hessian
        g = _gradient(f, x)
        H = _hessian(f, x)
        
        grad_norm = norm(g)
        if grad_norm < tol
            return OptimizationResult(x, f(x), iteration, true, grad_norm, fevals, "Converged")
        end
        
        # Add small regularization for numerical stability
        H_reg = H + 1e-8 * I(n)
        
        # Solve H * p = -g for search direction
        p = -H_reg \ g
        
        # Line search
        alpha = _line_search_simple(f, x, p, g)
        if alpha <= 0
            alpha = 0.1  # Fallback
        end
        
        x = x + alpha * p
        fevals += n + 1  # gradient + Hessian evals
    end
    
    return OptimizationResult(x, f(x), max_iter, false, norm(_gradient(f, x)), fevals, 
                            "Max iterations reached")
end

function _hessian(f, x::Vector{Float64}; eps::Float64=1e-6)
    n = length(x)
    H = zeros(Float64, n, n)
    
    # Second derivative via finite differences
    for i in 1:n
        for j in i:n
            x_pp = copy(x)
            x_pm = copy(x)
            x_mp = copy(x)
            x_mm = copy(x)
            
            x_pp[i] += eps; x_pp[j] += eps
            x_pm[i] += eps; x_pm[j] -= eps
            x_mp[i] -= eps; x_mp[j] += eps
            x_mm[i] -= eps; x_mm[j] -= eps
            
            H[i, j] = (f(x_pp) - f(x_pm) - f(x_mp) + f(x_mm)) / (4 * eps^2)
            if i != j
                H[j, i] = H[i, j]
            end
        end
    end
    
    return H
end

function _line_search_simple(f, x, p, g; c1::Float64=1e-4, max_iter::Int=20)
    alpha = 1.0
    fx = f(x)
    
    for _ in 1:max_iter
        x_new = x + alpha * p
        fx_new = f(x_new)
        
        # Armijo condition
        if fx_new <= fx + c1 * alpha * dot(g, p)
            return alpha
        end
        
        alpha *= 0.5
        if alpha < 1e-10
            return alpha
        end
    end
    
    return alpha
end

# ============================================================================
# Conjugate Gradient
# ============================================================================

"""
    conjugate_gradient(f, x0::Vector{Float64};
                       tol::Float64=1e-8, max_iter::Int=1000,
                       verbose::Bool=false) -> OptimizationResult

Conjugate Gradient method for unconstrained optimization (Fletcher-Reeves variant).

Effective for large-scale sparse problems. Uses Fletcher-Reeves formula for beta.

# Arguments
- `f`: Objective function
- `x0::Vector{Float64}`: Initial point
- `tol::Float64`: Convergence tolerance
- `max_iter::Int`: Maximum iterations
- `verbose::Bool`: Print progress

# Example
```julia
# Quadratic function
f(x) = (x[1] - 1)^2 + 4*(x[2] - 2)^2
result = conjugate_gradient(f, [0.0, 0.0])
```
"""
function conjugate_gradient(f, x0::Vector{Float64};
                            tol::Float64=1e-8, max_iter::Int=1000,
                            verbose::Bool=false)::OptimizationResult
    
    x = copy(x0)
    n = length(x)
    
    # Initial gradient
    g = _gradient(f, x)
    d = -g  # Initial search direction
    g_norm_sq = dot(g, g)
    
    fevals = n  # gradient evaluation
    
    for iteration in 1:max_iter
        grad_norm = sqrt(g_norm_sq)
        
        if grad_norm < tol
            return OptimizationResult(x, f(x), iteration, true, grad_norm, fevals, "Converged")
        end
        
        # Line search in direction d
        alpha = _line_search_cg(f, x, d, g)
        
        if alpha <= 0
            verbose && @warn "Line search failed at iteration $iteration"
            break
        end
        
        # Update position
        x_new = x + alpha * d
        
        # New gradient
        g_new = _gradient(f, x_new)
        g_new_norm_sq = dot(g_new, g_new)
        fevals += n + 1
        
        # Fletcher-Reeves beta
        beta = g_new_norm_sq / g_norm_sq
        
        # New search direction
        d = -g_new + beta * d
        
        x = x_new
        g = g_new
        g_norm_sq = g_new_norm_sq
        
        if verbose && iteration % 50 == 0
            println("Iter $iteration: f = $(f(x)), ||∇f|| = $grad_norm")
        end
    end
    
    return OptimizationResult(x, f(x), max_iter, false, sqrt(g_norm_sq), fevals,
                            "Max iterations reached")
end

function _line_search_cg(f, x, d, g; c1::Float64=1e-4, max_iter::Int=20)
    alpha = 1.0
    fx = f(x)
    dphi0 = dot(g, d)
    
    for _ in 1:max_iter
        x_new = x + alpha * d
        fx_new = f(x_new)
        
        # Armijo condition
        if fx_new <= fx + c1 * alpha * dphi0
            return alpha
        end
        
        alpha *= 0.5
    end
    
    return 0.0
end

# ============================================================================
# Nelder-Mead Simplex Method
# ============================================================================

"""
    nelder_mead(f, x0::Vector{Float64};
                α::Float64=1.0,   # Reflection coefficient
                γ::Float64=2.0,   # Expansion coefficient
                ρ::Float64=0.5,   # Contraction coefficient
                σ::Float64=0.5,   # Shrink coefficient
                tol::Float64=1e-10,
                max_iter::Int=5000,
                verbose::Bool=false) -> OptimizationResult

Nelder-Mead downhill simplex method for derivative-free optimization.

# Arguments
- `f`: Objective function
- `x0::Vector{Float64}`: Initial point (simplex will be built around this)
- `α::Float64`: Reflection coefficient (typically 1.0)
- `γ::Float64`: Expansion coefficient (typically 2.0)
- `ρ::Float64`: Contraction coefficient (typically 0.5)
- `σ::Float64`: Shrink coefficient (typically 0.5)
- `tol::Float64`: Convergence tolerance
- `max_iter::Int`: Maximum iterations

# Example
```julia
# Rosenbrock function (derivative-free optimization)
f(x) = (1 - x[1])^2 + 100*(x[2] - x[1]^2)^2
result = nelder_mead(f, [0.0, 0.0])
```
"""
function nelder_mead(f, x0::Vector{Float64};
                      α::Float64=1.0,
                      γ::Float64=2.0,
                      ρ::Float64=0.5,
                      σ::Float64=0.5,
                      tol::Float64=1e-10,
                      max_iter::Int=5000,
                      verbose::Bool=false)::OptimizationResult
    
    n = length(x0)
    
    # Initialize simplex around x0
    simplex = Matrix{Float64}(undef, n, n+1)
    simplex[:, 1] = x0
    
    # Create initial simplex by perturbing x0
    for j in 2:n+1
        simplex[:, j] = x0
        simplex[j-1, j] += 0.05 * max(1.0, abs(x0[j-1]))
    end
    
    # Evaluate function at simplex vertices
    fvals = [f(simplex[:, j]) for j in 1:n+1]
    fevals = n + 1
    
    for iteration in 1:max_iter
        # Sort simplex by function value
        perm = sortperm(fvals)
        fvals = fvals[perm]
        simplex = simplex[:, perm]
        
        # Check convergence
        spread = fvals[end] - fvals[1]
        if spread < tol
            return OptimizationResult(
                simplex[:, 1], fvals[1], iteration, true,
                sqrt(spread), fevals, "Converged"
            )
        end
        
        # Centroid of all points except worst
        x_centroid = mean(simplex[:, 1:end-1], dims=2)
        
        # Reflection
        x_reflect = x_centroid + α * (x_centroid - simplex[:, end])
        f_reflect = f(x_reflect)
        fevals += 1
        
        if fvals[1] <= f_reflect < fvals[end-1]
            # Accept reflection point
            simplex[:, end] = x_reflect
            fvals[end] = f_reflect
            
        elseif f_reflect < fvals[1]
            # Expansion
            x_expand = x_centroid + γ * (x_reflect - x_centroid)
            f_expand = f(x_expand)
            fevals += 1
            
            if f_expand < f_reflect
                simplex[:, end] = x_expand
                fvals[end] = f_expand
            else
                simplex[:, end] = x_reflect
                fvals[end] = f_reflect
            end
            
        else
            # Contraction
            x_contract = x_centroid + ρ * (simplex[:, end] - x_centroid)
            f_contract = f(x_contract)
            fevals += 1
            
            if f_contract < fvals[end]
                simplex[:, end] = x_contract
                fvals[end] = f_contract
            else
                # Shrink
                x_best = simplex[:, 1]
                for j in 2:n+1
                    simplex[:, j] = x_best + σ * (simplex[:, j] - x_best)
                    fvals[j] = f(simplex[:, j])
                end
                fevals += n
            end
        end
        
        if verbose && iteration % 100 == 0
            println("Iter $iteration: f = $(fvals[1]), spread = $spread")
        end
    end
    
    # Return best point found
    best_idx = argmin(fvals)
    return OptimizationResult(
        simplex[:, best_idx], fvals[best_idx], max_iter, false,
        sqrt(fvals[end] - fvals[1]), fevals, "Max iterations reached"
    )
end

# ============================================================================
# Golden Section Search
# ============================================================================

"""
    golden_section(f, a::Float64, b::Float64;
                  tol::Float64=1e-10, max_iter::Int=100) -> Float64

Golden section search for 1D optimization.

Finds minimum of unimodal function on [a, b].

# Arguments
- `f`: Objective function
- `a, b`: Search interval bounds
- `tol::Float64`: Convergence tolerance
- `max_iter::Int`: Maximum iterations

# Returns
- `Float64`: Approximate minimum location

# Example
```julia
f(x) = (x - 3)^2 + 1
x_min = golden_section(f, 0, 6)
```
"""
function golden_section(f, a::Float64, b::Float64;
                        tol::Float64=1e-10, max_iter::Int=100)::Float64
    
    # Golden ratio
    φ = (1 + sqrt(5)) / 2
    inv_φ = 1 / φ
    
    # Initial interior points
    c = b - (b - a) * inv_φ
    d = a + (b - a) * inv_φ
    
    fc = f(c)
    fd = f(d)
    
    for _ in 1:max_iter
        if abs(b - a) < tol
            return (a + b) / 2
        end
        
        if fc < fd
            b = d
            d = c
            fd = fc
            c = b - (b - a) * inv_φ
            fc = f(c)
        else
            a = c
            c = d
            fc = fd
            d = a + (b - a) * inv_φ
            fd = f(d)
        end
    end
    
    return (a + b) / 2
end

"""
    brent(f, a::Float64, b::Float64;
          tol::Float64=1e-10, max_iter::Int=100) -> Float64

Brent's method for 1D optimization.

Combines parabolic interpolation with golden section search.
Typically converges faster than pure golden section.

# Example
```julia
f(x) = x^4 - 14x^3 + 60x^2 - 70x
x_min = brent(f, 0, 2)
```
"""
function brent(f, a::Float64, b::Float64;
               tol::Float64=1e-10, max_iter::Int=100)::Float64
    
    # Ensure f(a) > f(b)
    if f(a) < f(b)
        a, b = b, a
    end
    
    c = a
    d = b - a
    e = b - a
    
    x = b
    fx = f(b)
    w = b
    fw = fx
    v = b
    fv = fx
    
    for _ in 1:max_iter
        if abs(x - (a + b) / 2) ≤ 2*tol + tol * abs(x)
            return x
        end
        
        # Try parabolic interpolation
        if abs(e) > tol && abs(fx) < abs(fw)
            # Parabolic fit
            q = fv - fx
            r = fw - fv
            s = fw - fx
            
            if s * q * (q - r) < (fv - fw) * (2q - r)  # Ensure denominator ≠ 0
                u = x + (sqrt(s * (s - q) * (q - r)) * sign(s * (fv - fw) * (2q - r) - s * q * q)) / (2 * (s - q))
            else
                u = x - (x - w) * (fx - fw) / (fx - 2fw + fv)
            end
        else
            u = x - (x - a) * (fx - fb) / (fx - fb)
        end
        
        if abs(u - x) < tol
            u = x + sign(u - x) * tol
        end
        
        fu = f(u)
        
        # Update interval
        if fu ≤ fx
            if u < x
                b = x
            else
                a = x
            end
            v = w; fv = fw
            w = x; fw = fx
            x = u; fx = fu
        else
            if u < x
                a = u
            else
                b = u
            end
            
            if fu ≤ fw || abs(w - x) < tol
                v = w; fv = fw
                w = u; fw = fu
            elseif fu ≤ fv || abs(v - x) < tol
                v = u; fv = fu
            end
        end
        
        e = d
        d = ifelse(fu < fx, x - u, u - x)
    end
    
    return x
end

# ============================================================================
# Simulated Annealing
# ============================================================================

"""
    simulated_annealing(f, x0::Vector{Float64};
                        T_max::Float64=100.0,
                        T_min::Float64=1e-3,
                        cooling_rate::Float64=0.995,
                        max_iter::Int=10000,
                        search_radius::Float64=1.0) -> OptimizationResult

Simulated annealing for global optimization.

Based on metallurgical annealing, this stochastic method can escape
local minima by occasionally accepting worse solutions with probability
P = exp(-ΔE/T).

# Arguments
- `f`: Objective function (minimize)
- `x0::Vector{Float64}`: Initial point
- `T_max::Float64`: Initial temperature
- `T_min::Float64`: Final temperature
- `cooling_rate::Float64`: Temperature multiplier per iteration
- `max_iter::Int`: Maximum iterations
- `search_radius::Float64`: Initial step size for neighbor generation

# Example
```julia
# Ackley function (has many local minima)
f(x) = -20 * exp(-0.2 * sqrt(mean(x.^2))) - exp(0.01 * sum(cos.(10*x)))
result = simulated_annealing(f, [5.0, 5.0])
```
"""
function simulated_annealing(f, x0::Vector{Float64};
                             T_max::Float64=100.0,
                             T_min::Float64=1e-3,
                             cooling_rate::Float64=0.995,
                             max_iter::Int=10000,
                             search_radius::Float64=1.0;
                             verbose::Bool=false)
    
    x = copy(x0)
    fx = f(x)
    
    best_x = copy(x)
    best_fx = fx
    
    T = T_max
    fevals = 1
    
    for iteration in 1:max_iter
        # Generate neighbor
        r = search_radius * (1 - cooling_rate^iteration)
        neighbor = x + r * randn(length(x))
        
        f_neighbor = f(neighbor)
        fevals += 1
        
        ΔE = f_neighbor - fx
        
        # Metropolis criterion
        if ΔE < 0 || rand() < exp(-ΔE / T)
            x = neighbor
            fx = f_neighbor
            
            if fx < best_fx
                best_x = copy(x)
                best_fx = fx
            end
        end
        
        # Cool down
        T *= cooling_rate
        
        if T < T_min
            break
        end
        
        if verbose && iteration % 500 == 0
            println("Iter $iteration: T = $T, f = $best_fx")
        end
    end
    
    return OptimizationResult(
        best_x, best_fx, max_iter, T < T_min,
        0.0, fevals, "Temperature cooled below minimum"
    )
end

# ============================================================================
# Adam Optimizer
# ============================================================================

"""
    Adam(; lr::Float64=0.001, beta1::Float64=0.9, beta2::Float64=0.999, epsilon::Float64=1e-8)

Create Adam optimizer state.

Adaptive Moment Estimation combines momentum with RMSprop.

# Example
```julia
opt = Adam(lr=0.01)
for _ in 1:1000
    grad = compute_gradient(params)
    params = update!(opt, params, grad)
end
```
"""
function Adam(; lr::Float64=0.001, beta1::Float64=0.9, beta2::Float64=0.999, 
              epsilon::Float64=1e-8)
    return AdamOptimizer(lr, beta1, beta2, epsilon, 0, Float64[], Float64[])
end

"""
    update!(opt::AdamOptimizer, x::Vector{Float64}, g::Vector{Float64}) -> Vector{Float64}

Update parameters using Adam optimizer.

# Example
```julia
opt = Adam()
x = randn(10)
grad = randn(10)
x_new = update!(opt, x, grad)
```
"""
function update!(opt::AdamOptimizer, x::Vector{Float64}, g::Vector{Float64})::Vector{Float64}
    n = length(x)
    opt.t += 1
    
    # Initialize moment estimates if needed
    if isempty(opt.m)
        opt.m = zeros(Float64, n)
        opt.v = zeros(Float64, n)
    end
    
    # Update biased first moment estimate
    @. opt.m = opt.beta1 * opt.m + (1 - opt.beta1) * g
    
    # Update biased second raw moment estimate
    @. opt.v = opt.beta2 * opt.v + (1 - opt.beta2) * g^2
    
    # Compute bias-corrected first moment estimate
    m_hat = opt.m / (1 - opt.beta1^opt.t)
    
    # Compute bias-corrected second raw moment estimate
    v_hat = opt.v / (1 - opt.beta2^opt.t)
    
    # Update parameters
    @. x = x - opt.lr * m_hat / (sqrt(v_hat) + opt.epsilon)
    
    return x
end

"""
    RMSprop(; lr::Float64=0.01, rho::Float64=0.9, epsilon::Float64=1e-8)

Create RMSprop optimizer state.

Root Mean Square Propagation divides learning rate by running average of gradients.

# Example
```julia
opt = RMSprop()
for _ in 1:1000
    grad = compute_gradient(params)
    params = update!(opt, params, grad)
end
```
"""
function RMSprop(; lr::Float64=0.01, rho::Float64=0.9, epsilon::Float64=1e-8)
    return RMSpropOptimizer(lr, rho, epsilon, Float64[])
end

function update!(opt::RMSpropOptimizer, x::Vector{Float64}, g::Vector{Float64})::Vector{Float64}
    n = length(x)
    
    if isempty(opt.E)
        opt.E = zeros(Float64, n)
    end
    
    # Update running average of squared gradients
    @. opt.E = opt.rho * opt.E + (1 - opt.rho) * g^2
    
    # Update parameters
    @. x = x - opt.lr * g / (sqrt(opt.E) + opt.epsilon)
    
    return x
end

# ============================================================================
# Line Search with Wolfe Conditions
# ============================================================================

"""
    line_search(f, x::Vector{Float64}, fx::Float64, g::Vector{Float64}, d::Vector{Float64};
                c1::Float64=1e-4, c2::Float64=0.9, max_iter::Int=20) -> LineSearchResult

Line search satisfying Wolfe conditions.

# Arguments
- `f`: Objective function
- `x`: Current position
- `fx`: Function value at x
- `g`: Gradient at x
- `d`: Search direction
- `c1`: Armijo condition parameter (0 < c1 < c2 < 1)
- `c2`: Curvature condition parameter

# Returns
- `LineSearchResult`: Contains step size and success status
"""
function line_search(f, x::Vector{Float64}, fx::Float64, g::Vector{Float64}, d::Vector{Float64};
                     c1::Float64=1e-4, c2::Float64=0.9, max_iter::Int=20)::LineSearchResult
    
    alpha = 1.0
    alpha_prev = 0.0
    fx_prev = fx
    g_prev = g
    
    for i in 1:max_iter
        x_new = x + alpha * d
        fx_new = f(x_new)
        g_new = _gradient(f, x_new)
        
        # Armijo condition (sufficient decrease)
        if fx_new > fx + c1 * alpha * dot(g, d)
            return _zoom(f, x, fx, g, d, alpha_prev, alpha, fx_prev, g_prev, c1, c2)
        end
        
        # Curvature condition
        if abs(dot(g_new, d)) < c2 * abs(dot(g, d))
            return LineSearchResult(alpha, true, i)
        end
        
        # Zoom failed, need to decrease alpha
        if dot(g_new, d) > 0
            return _zoom(f, x, fx, g, d, alpha, alpha_prev, fx_new, g_new, c1, c2)
        end
        
        alpha_prev = alpha
        fx_prev = fx_new
        g_prev = g_new
        alpha *= 2.0
    end
    
    return LineSearchResult(alpha, false, max_iter)
end

function _zoom(f, x, fx, g, d, alpha_lo, alpha_hi, fx_lo, g_lo, c1, c2)
    for _ in 1:20
        alpha_j = (alpha_lo + alpha_hi) / 2
        x_j = x + alpha_j * d
        fx_j = f(x_j)
        g_j = _gradient(f, x_j)
        
        # Armijo condition
        if fx_j > fx + c1 * alpha_j * dot(g, d)
            alpha_hi = alpha_j
        else
            # Check curvature condition
            if abs(dot(g_j, d)) < c2 * abs(dot(g, d))
                return LineSearchResult(alpha_j, true, 1)
            end
            
            if dot(g_j, d) * (alpha_hi - alpha_lo) > 0
                alpha_hi = alpha_j
            else
                alpha_lo = alpha_j
                fx_lo = fx_j
                g_lo = g_j
            end
        end
        
        if abs(alpha_hi - alpha_lo) < 1e-10
            break
        end
    end
    
    return LineSearchResult(alpha_lo, true, 1)
end

function _strong_wolfe(f, x, fx, g, d; c1::Float64=1e-4, c2::Float64=0.9, max_iter::Int=20)
    alpha = 1.0
    alpha_prev = 0.0
    
    for i in 1:max_iter
        x_new = x + alpha * d
        fx_new = f(x_new)
        g_new = _gradient(f, x_new)
        
        # Check conditions
        if fx_new > fx + c1 * alpha * dot(g, d) || (i > 1 && fx_new >= fx_prev)
            return _zoom(f, x, fx, g, d, alpha_prev, alpha, fx_prev, g, c1, c2)
        end
        
        if abs(dot(g_new, d)) < c2 * abs(dot(g, d))
            return LineSearchResult(alpha, true, i)
        end
        
        if dot(g_new, d) > 0
            return _zoom(f, x, fx, g, d, alpha, alpha_prev, fx_new, g_new, c1, c2)
        end
        
        alpha_prev = alpha
        fx_prev = fx_new
        alpha *= 2.0
    end
    
    return LineSearchResult(alpha, false, max_iter)
end

# ============================================================================
# Convenience Functions
# ============================================================================

"""
    optimize(f, x0::Vector{Float64}; method::Symbol=:lbfgs, kwargs...) -> OptimizationResult

Generic optimize interface for different methods.

# Arguments
- `f`: Objective function
- `x0`: Initial point
- `method`: One of `:lbfgs`, `:cg`, `:newton`, `:nelder_mead`, `:annealing`

# Example
```julia
f(x) = sum((x - [1, 2, 3]).^2)
result = optimize(f, [0.0, 0.0, 0.0], method=:lbfgs)
```
"""
function optimize(f, x0::Vector{Float64}; method::Symbol=:lbfgs, kwargs...)
    if method == :lbfgs
        return lbfgs(f, x0; kwargs...)
    elseif method == :cg || method == :conjugate_gradient
        return conjugate_gradient(f, x0; kwargs...)
    elseif method == :newton
        return newton_raphson_optim(f, x0; kwargs...)
    elseif method == :nelder_mead || method == :simplex
        return nelder_mead(f, x0; kwargs...)
    elseif method == :annealing || method == :simulated_annealing
        return simulated_annealing(f, x0; kwargs...)
    else
        error("Unknown optimization method: $method")
    end
end

"""
    minimize(f, x0; kwargs...) -> Vector{Float64}

Minimize function and return optimal point.

# Example
```julia
x_opt = minimize(x -> (x[1]-1)^2 + x[2]^2, [0.0, 0.0])
```
"""
function minimize(f, x0; kwargs...)
    result = optimize(f, x0; kwargs...)
    return result.minimum
end

"""
    find_root(f, x0; kwargs...) -> Float64

Find root of scalar function.

# Example
```julia
root = find_root(x -> x^2 - 2, 1.0)
```
"""
function find_root(f, x0; kwargs...)
    return newton_raphson(f, x0; kwargs...)
end

# ============================================================================
# Unit Tests
# ============================================================================

function _test_optimization()
    println("Running Optimization module tests...")
    
    # Test golden section
    f1d(x) = (x - 3)^2 + 1
    x_min = golden_section(f1d, 0.0, 6.0)
    @assert abs(x_min - 3.0) < 0.01
    println("✓ Golden section search")
    
    # Test Brent
    x_min = brent(f1d, 0.0, 6.0)
    @assert abs(x_min - 3.0) < 0.001
    println("✓ Brent's method")
    
    # Test L-BFGS
    f2d(x) = (x[1] - 1)^2 + (x[2] - 2)^2
    result = lbfgs(f2d, [0.0, 0.0])
    @assert result.converged
    @assert norm(result.minimum - [1.0, 2.0]) < 0.01
    println("✓ L-BFGS")
    
    # Test conjugate gradient
    result = conjugate_gradient(f2d, [0.0, 0.0])
    @assert result.converged
    println("✓ Conjugate gradient")
    
    # Test Nelder-Mead
    result = nelder_mead(f2d, [0.0, 0.0])
    @assert norm(result.minimum - [1.0, 2.0]) < 0.1
    println("✓ Nelder-Mead")
    
    # Test Newton-Raphson for roots
    f_root(x) = (x^2 - 4, 2x)
    root = newton_raphson(f_root, 1.0)
    @assert abs(root - 2.0) < 1e-6
    println("✓ Newton-Raphson")
    
    # Test Adam optimizer
    opt = Adam(lr=0.1)
    x = [5.0, 5.0]
    for _ in 1:100
        g = 2 * x - [2, 4]  # Gradient of f(x) = (x[1]-1)^2 + (x[2]-2)^2
        x = update!(opt, x, g)
    end
    @assert norm(x - [1.0, 2.0]) < 0.1
    println("✓ Adam optimizer")
    
    # Test RMSprop
    opt = RMSprop(lr=0.1)
    x = [5.0, 5.0]
    for _ in 1:100
        g = 2 * x - [2, 4]
        x = update!(opt, x, g)
    end
    @assert norm(x - [1.0, 2.0]) < 0.1
    println("✓ RMSprop optimizer")
    
    println("All Optimization tests passed!")
end

end # module Optimization
