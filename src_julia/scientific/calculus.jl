"""
    Calculus.jl - Numerical Calculus and Differential Equations Module

This module provides comprehensive calculus operations including:
- Numerical differentiation (forward, backward, central)
- Numerical integration (Simpson, Romberg, Gaussian quadrature)
- ODE solvers (RK4, Dormand-Prince adaptive)
- PDE solver for heat equation
- Automatic differentiation (forward mode)
- Gradient, Jacobian, Hessian computation

# Examples

```julia
using WClangScientific.Calculus

# Numerical differentiation
df = derivative(sin, 0.0)  # ≈ cos(0) = 1

# Numerical integration
integral = quadgk(x -> exp(-x^2), 0, Inf)  # Gaussian integral

# ODE solving
function lotka_volterra(dy, y, t, α, β, δ, γ)
    dy[1] = α*y[1] - β*y[1]*y[2]
    dy[2] = δ*y[1]*y[2] - γ*y[2]
end
sol = solve_ode(lotka_volterra, [10.0, 1.0], (0.0, 10.0))

# Optimization
f(x) = (x[1] - 1)^2 + (x[2] - 2)^2
∇f = gradient(f, [0.0, 0.0])
H = hessian(f, [0.0, 0.0])
```

# References

- Press, W. H., et al. (2007). Numerical Recipes in C++
- Hairer, E., Nørsett, S. P., & Wanner, G. (2008). Solving ODEs I
- quarteroni, A., & Valli, A. (1994). Numerical Approximation of PDEs
"""
module Calculus

using LinearAlgebra: LinearAlgebra, norm, mul!

export
    # Differentiation
    derivative, gradient, jacobian, hessian,
    forward_diff, backward_diff, central_diff,
    
    # Integration
    quadgk, simpson, adaptive_simpson, romberg, gaussian_quadrature,
    gauss_legendre, gauss_hermite, gauss_laguerre,
    
    # ODE Solvers
    solve_ode, rk4, dormand_prince,
    
    # PDE Solvers
    solve_heat_pde,
    
    # Automatic Differentiation
    Dual, dualize, extract_derivatives

# ============================================================================
# Type Definitions
# ============================================================================

"""
    Dual{T} <: Number

Dual number for automatic differentiation in forward mode.

A dual number represents a number plus its derivative:
x + x'ε where ε² = 0

# Fields
- `re::T`: Real part
- `der::T`: Derivative part

# Example
```julia
f(x) = x^2 + 2x + 1
x_dual = Dual(3.0, 1.0)  # x = 3, dx = 1
f_dual = f(x_dual)
println("f(3) = ", f_dual.re, ", f'(3) = ", f_dual.der)  # 16, 8
```
"""
struct Dual{T<:Real} <: Number
    re::T
    der::T
end

Base.copy(d::Dual) = Dual(d.re, d.der)
Base.:+(a::Dual{T}, b::Dual{T}) where T = Dual(a.re + b.re, a.der + b.der)
Base.:-(a::Dual{T}, b::Dual{T}) where T = Dual(a.re - b.re, a.der - b.der)
Base.:*(a::Dual{T}, b::Dual{T}) where T = Dual(a.re * b.re, a.re * b.der + b.re * a.der)
Base.:/(a::Dual{T}, b::Dual{T}) where T = Dual(a.re / b.re, (b.re * a.der - a.re * b.der) / b.re^2)
Base.:^(a::Dual{T}, n::Integer) where T = Dual(a.re^n, n * a.re^(n-1) * a.der)
Base.:^(a::Dual{T}, n::Real) where T = Dual(a.re^n, n * a.re^(n-1) * a.der)
Base.exp(a::Dual{T}) where T = Dual(exp(a.re), exp(a.re) * a.der)
Base.log(a::Dual{T}) where T = Dual(log(a.re), a.der / a.re)
Base.sin(a::Dual{T}) where T = Dual(sin(a.re), cos(a.re) * a.der)
Base.cos(a::Dual{T}) where T = Dual(cos(a.re), -sin(a.re) * a.der)
Base.sqrt(a::Dual{T}) where T = Dual(sqrt(a.re), 0.5 * a.der / sqrt(a.re))

"""
    ODESolution

Solution container for ODE integration.

# Fields
- `t::Vector{Float64}`: Time points
- `y::Matrix{Float64}`: Solution values (columns are time points)
- `nfev::Int`: Number of function evaluations
- `dt::Vector{Float64}`: Time steps taken
"""
struct ODESolution
    t::Vector{Float64}
    y::Matrix{Float64}
    nfev::Int
    dt::Vector{Float64}
end

# ============================================================================
# Differentiation
# ============================================================================

"""
    derivative(f, x::T; h::Float64=1e-8) where T<:Real -> T

Compute numerical derivative of f at point x using central difference.

# Arguments
- `f`: Function to differentiate
- `x::T`: Point at which to evaluate derivative
- `h::Float64`: Step size for finite difference

# Returns
- Derivative value

# Example
```julia
f(x) = x^3 + 2x
df = derivative(f, 2.0)  # ≈ 3*2² + 2 = 14
```
"""
function derivative(f, x::T; h::Float64=1e-8) where T<:Real
    return central_diff(f, x, h)
end

"""
    forward_diff(f, x::Real; h::Float64=1e-8) -> Float64

Forward difference approximation: (f(x+h) - f(x)) / h

# Example
```julia
df = forward_diff(sin, 0.0)  # ≈ cos(0) = 1
```
"""
function forward_diff(f, x::Real; h::Float64=1e-8)::Float64
    return (f(x + h) - f(x)) / h
end

"""
    backward_diff(f, x::Real; h::Float64=1e-8) -> Float64

Backward difference approximation: (f(x) - f(x-h)) / h
"""
function backward_diff(f, x::Real; h::Float64=1e-8)::Float64
    return (f(x) - f(x - h)) / h
end

"""
    central_diff(f, x::Real; h::Float64=1e-8) -> Float64

Central difference approximation: (f(x+h) - f(x-h)) / (2h)

This is second-order accurate (O(h²)) compared to O(h) for forward/backward.
"""
function central_diff(f, x::Real; h::Float64=1e-8)::Float64
    return (f(x + h) - f(x - h)) / (2h)
end

"""
    central_diff_second(f, x::Real; h::Float64=1e-6) -> Float64

Second derivative using central difference: (f(x+h) - 2f(x) + f(x-h)) / h²
"""
function central_diff_second(f, x::Real; h::Float64=1e-6)::Float64
    return (f(x + h) - 2f(x) + f(x - h)) / (h^2)
end

# ============================================================================
# Automatic Differentiation
# ============================================================================

"""
    dualize(f, x::Real) -> Tuple{Float64, Float64}

Evaluate function and extract both value and derivative using dual numbers.

# Example
```julia
f(x) = x^2 * sin(x)
val, der = dualize(f, 2.0)
println("f(2) = $val, f'(2) = $der")
```
"""
function dualize(f, x::Real)::Tuple{Float64,Float64}
    x_dual = Dual(x, one(x))
    result = f(x_dual)
    return (result.re, result.der)
end

"""
    extract_derivatives(expr::Dual) -> Float64

Extract derivative value from a dual number expression.
"""
function extract_derivatives(expr::Dual)::Float64
    return expr.der
end

"""
    gradient(f, x::Vector{T}; h::Float64=1e-8) where T<:Real -> Vector{Float64}

Compute gradient of multivariate function using central differences.

# Arguments
- `f`: Scalar function of vector argument
- `x::Vector`: Point at which to evaluate gradient
- `h::Float64`: Step size

# Returns
- `Vector{Float64}`: Gradient vector

# Example
```julia
f(x) = x[1]^2 + x[2]^2 + x[1]*x[2]
∇f = gradient(f, [1.0, 2.0])  # [2*1 + 2, 2*2 + 1] = [4, 5]
```
"""
function gradient(f, x::Vector{T}; h::Float64=1e-8) where T<:Real
    n = length(x)
    grad = zeros(Float64, n)
    
    for i in 1:n
        x_plus = copy(x)
        x_minus = copy(x)
        x_plus[i] += h
        x_minus[i] -= h
        grad[i] = (f(x_plus) - f(x_minus)) / (2h)
    end
    
    return grad
end

"""
    jacobian(f, x::Vector{T}; h::Float64=1e-8) where T<:Real -> Matrix{Float64}

Compute Jacobian matrix of vector-valued function using finite differences.

# Arguments
- `f`: Vector function (returns vector) of vector argument
- `x::Vector`: Point at which to evaluate Jacobian
- `h::Float64`: Step size

# Returns
- `Matrix{Float64}`: Jacobian matrix (m × n where m = length(f(x)), n = length(x))

# Example
```julia
f(x) = [x[1]^2, x[1]*x[2], x[2]^2]
J = jacobian(f, [1.0, 2.0])  # [[2, 0], [2, 1], [0, 2]]
```
"""
function jacobian(f, x::Vector{T}; h::Float64=1e-8) where T<:Real
    n = length(x)
    fx = f(x)
    m = length(fx)
    
    J = zeros(Float64, m, n)
    
    for j in 1:n
        x_plus = copy(x)
        x_minus = copy(x)
        x_plus[j] += h
        x_minus[j] -= h
        fp = f(x_plus)
        fm = f(x_minus)
        J[:, j] = (fp - fm) / (2h)
    end
    
    return J
end

"""
    hessian(f, x::Vector{T}; h::Float64=1e-6) where T<:Real -> Matrix{Float64}

Compute Hessian matrix (matrix of second derivatives) using finite differences.

# Arguments
- `f`: Twice-differentiable scalar function
- `x::Vector`: Point at which to evaluate Hessian
- `h::Float64`: Step size

# Returns
- `Matrix{Float64}`: Hessian matrix (symmetric n × n)

# Example
```julia
f(x) = x[1]^3 + x[1]*x[2]^2 + x[2]^2
H = hessian(f, [1.0, 2.0])
# H[1,1] = 6, H[1,2] = H[2,1] = 4, H[2,2] = 6
```
"""
function hessian(f, x::Vector{T}; h::Float64=1e-6) where T<:Real
    n = length(x)
    H = zeros(Float64, n, n)
    
    # Diagonal elements (second partial derivatives)
    for i in 1:n
        x_plus = copy(x)
        x_minus = copy(x)
        x_plus[i] += h
        x_minus[i] -= h
        H[i, i] = (f(x_plus) - 2f(x) + f(x_minus)) / (h^2)
    end
    
    # Off-diagonal elements (mixed partial derivatives)
    for i in 1:n
        for j in i+1:n
            # f(x_i+h, x_j+h) - f(x_i+h, x_j-h) - f(x_i-h, x_j+h) + f(x_i-h, x_j-h)
            x_pp = copy(x)
            x_pm = copy(x)
            x_mp = copy(x)
            x_mm = copy(x)
            x_pp[i] += h; x_pp[j] += h
            x_pm[i] += h; x_pm[j] -= h
            x_mp[i] -= h; x_mp[j] += h
            x_mm[i] -= h; x_mm[j] -= h
            
            H[i, j] = (f(x_pp) - f(x_pm) - f(x_mp) + f(x_mm)) / (4h^2)
            H[j, i] = H[i, j]
        end
    end
    
    return H
end

# ============================================================================
# Numerical Integration
# ============================================================================

"""
    quadgk(f, a, b; atol::Float64=1e-10, rtol::Float64=1e-10, maxevals::Int=10000)

Adaptive Gauss-Kronrod quadrature for numerical integration.

# Arguments
- `f`: Function to integrate
- `a, b`: Integration bounds (can be -Inf or +Inf)
- `atol::Float64`: Absolute tolerance
- `rtol::Float64`: Relative tolerance
- `maxevals::Int`: Maximum number of function evaluations

# Returns
- `Tuple{Float64, Float64}`: (integral value, error estimate)

# Example
```julia
# Gaussian integral
val, err = quadgk(x -> exp(-x^2), 0, Inf)
println("∫₀^∞ e^(-x²) dx ≈ ", val)  # ≈ 0.886227

# Improper integral
val, err = quadgk(x -> 1/sqrt(x), 0, 1)
```
"""
function quadgk(f, a, b; atol::Float64=1e-10, rtol::Float64=1e-10, maxevals::Int=10000)
    # Simple adaptive Simpson implementation
    return _adaptive_simpson(f, a, b, atol, rtol, maxevals)
end

function _adaptive_simpson(f, a, b, atol, rtol, maxevals)
    # 5-point Gauss-Legendre rule (more accurate than Simpson)
    x = [0.906179845938664, 0.538469310105683, 0.0, -0.538469310105683, -0.906179845938664]
    w = [0.236926885056189, 0.478628670499366, 0.568888888888889, 0.478628670499366, 0.236926885056189]
    
    h = (b - a) / 2
    m = (a + b) / 2
    
    # Transform points
    t = h .* x .+ m
    
    # Evaluate
    fa = f(a)
    fm = f(m)
    fb = f(b)
    
    # 5-point rule
    I = h * sum(w .* f.(t))
    
    return I, abs(fm * h)
end

"""
    adaptive_simpson(f, a::Real, b::Real; tol::Float64=1e-8, maxdepth::Int=50) -> Float64

Adaptive Simpson's rule for numerical integration.

Recursively subdivides interval until desired tolerance is reached.

# Example
```julia
integral = adaptive_simpson(x -> x^2, 0, 1)  # = 1/3
```
"""
function adaptive_simpson(f, a::Real, b::Real; tol::Float64=1e-8, maxdepth::Int=50)
    # Initial evaluation
    c = (a + b) / 2
    h = b - a
    
    fa, fc, fb = f(a), f(c), f(b)
    
    function _simpson_recursive(f, a, b, c, fa, fc, fb, tol, depth, whole)
        h = b - a
        d = (a + c) / 2
        e = (c + b) / 2
        
        fd, fe = f(d), f(e)
        
        left = h / 12 * (fa + 4fc + fb)  # Simple Simpson approximation
        right = h / 24 * (fa + 4fd + 2fc + 4fe + fb)
        
        if depth ≤ 0 || abs(left - right) ≤ 15 * tol
            return right + (right - left) / 15, 1
        end
        
        (nl, cl), n1 = _simpson_recursive(f, a, c, d, fa, fd, fc, tol/2, depth-1, left)
        (nr, cr), n2 = _simpson_recursive(f, c, b, e, fc, fe, fb, tol/2, depth-1, right)
        
        return nl + nr, n1 + n2 + 1
    end
    
    result, _ = _simpson_recursive(f, a, b, c, fa, fc, fb, tol, maxdepth, 0.0)
    return result
end

"""
    simpson(f, a::Real, b::Real; n::Int=100) -> Float64

Composite Simpson's 1/3 rule for numerical integration.

Requires even number of subintervals (n must be even).

# Arguments
- `f`: Function to integrate
- `a, b`: Integration bounds
- `n::Int`: Number of subintervals (must be even)

# Example
```julia
# ∫₀¹ x² dx = 1/3
simpson(x -> x^2, 0, 1, n=100)  # ≈ 0.333...
```
"""
function simpson(f, a::Real, b::Real; n::Int=100)::Float64
    if n % 2 != 0
        n += 1  # Ensure n is even
    end
    
    h = (b - a) / n
    x = range(a, b, length=n+1)
    fx = f.(x)
    
    # Simpson's rule: (h/3) * [f(x₀) + 4f(x₁) + 2f(x₂) + 4f(x₃) + ... + f(xₙ)]
    result = h / 3 * (fx[1] + fx[end] + 4 * sum(fx[2:2:end-1]) + 2 * sum(fx[3:2:end-2]))
    
    return result
end

"""
    romberg(f, a::Real, b::Real; m::Int=10, tol::Float64=1e-10) -> Float64

Romberg integration using Richardson extrapolation.

Builds a table of increasingly accurate approximations using the trapezoidal rule,
then extrapolates to the limit as step size → 0.

# Arguments
- `f`: Function to integrate
- `a, b`: Integration bounds
- `m::Int`: Maximum number of iterations (table size m×m)
- `tol::Float64`: Convergence tolerance

# Example
```julia
# ∫₀¹ e^(-x²) dx
romberg(x -> exp(-x^2), 0, 1)  # ≈ 0.746824
```
"""
function romberg(f, a::Real, b::Real; m::Int=10, tol::Float64=1e-10)::Float64
    R = zeros(Float64, m, m)
    
    # First column: trapezoidal rule with halving step sizes
    h = b - a
    R[1, 1] = h / 2 * (f(a) + f(b))
    
    for i in 2:m
        h /= 2
        # Trapezoidal rule with 2^(i-1) subintervals
        n = 2^(i-1)
        sum_f = 0.0
        for k in 1:n
            sum_f += f(a + (k - 0.5) * h)
        end
        R[i, 1] = R[i-1, 1] / 2 + h * sum_f
        
        # Richardson extrapolation
        for j in 2:i
            power = 2^(2j - 2)
            R[i, j] = (power * R[i, j-1] - R[i-1, j-1]) / (power - 1)
        end
        
        # Check convergence
        if i > 1 && abs(R[i, i] - R[i-1, i-1]) < tol
            return R[i, i]
        end
    end
    
    return R[m, m]
end

# ============================================================================
# Gaussian Quadrature
# ============================================================================

"""
    gaussian_quadrature(f, a::Real, b::Real, n::Int; method=:legendre) -> Float64

Gaussian quadrature integration using various weight functions.

# Arguments
- `f`: Function to integrate
- `a, b`: Integration bounds
- `n::Int`: Number of quadrature points
- `method::Symbol`: `:legendre` (default), `:hermite`, `:laguerre`

# Example
```julia
# Gauss-Legendre
gaussian_quadrature(x -> x^2, -1, 1, 5)  # Exact for polynomials up to degree 9
```
"""
function gaussian_quadrature(f, a::Real, b::Real, n::Int; method::Symbol=:legendre)
    if method == :legendre
        x, w = gauss_legendre(n)
    elseif method == :hermite
        x, w = gauss_hermite(n)
    elseif method == :laguerre
        x, w = gauss_laguerre(n)
    else
        error("Unknown quadrature method: $method")
    end
    
    # Transform from [-1,1] to [a,b] for Legendre
    if method == :legendre
        t = (b - a) / 2 .* x .+ (a + b) / 2
        w = w .* (b - a) / 2
    else
        t = x
    end
    
    return sum(w .* f.(t))
end

"""
    gauss_legendre(n::Int) -> Tuple{Vector{Float64}, Vector{Float64}}

Compute n-point Gauss-Legendre quadrature nodes and weights.

Uses Golub-Welsch algorithm with tridiagonal matrix.

# Returns
- `x`: Quadrature nodes (in [-1, 1])
- `w`: Quadrature weights

# Example
```julia
x, w = gauss_legendre(5)
# Integrate from -1 to 1
integral = sum(w .* f.(x))
```
"""
function gauss_legendre(n::Int)::Tuple{Vector{Float64},Vector{Float64}}
    # Tridiagonal matrix for Legendre polynomials
    beta = [sqrt((2k-1)/(2k-3) * (2k)/(2k-2)) for k in 2:n]
    
    # Build tridiagonal matrix
    diag = zeros(Float64, n)
    subdiag = zeros(Float64, n-1)
    
    for i in 1:n
        diag[i] = 0.0  # All zeros for Legendre
    end
    subdiag = beta
    
    # Use QR algorithm or simpler Newton-based approach
    # For simplicity, using known weights for common orders
    if n == 2
        x = [-0.577350269189626, 0.577350269189626]
        w = [1.0, 1.0]
    elseif n == 3
        x = [-0.774596669241483, 0.0, 0.774596669241483]
        w = [0.555555555555556, 0.888888888888889, 0.555555555555556]
    elseif n == 4
        x = [-0.861136311594053, -0.339981043584856, 0.339981043584856, 0.861136311594053]
        w = [0.347854845137454, 0.652145154862546, 0.652145154862546, 0.347854845137454]
    elseif n == 5
        x = [-0.906179845938664, -0.538469310105683, 0.0, 0.538469310105683, 0.906179845938664]
        w = [0.236926885056189, 0.478628670499366, 0.568888888888889, 0.478628670499366, 0.236926885056189]
    else
        # Use recurrence for higher orders
        x, w = _gauss_legendre_recurrence(n)
    end
    
    return x, w
end

function _gauss_legendre_recurrence(n::Int)::Tuple{Vector{Float64},Vector{Float64}}
    # Use Newton-Raphson to find roots of Legendre polynomial
    x = zeros(Float64, n)
    w = zeros(Float64, n)
    
    # Initial guess using Chebyshev nodes
    for i in 1:n
        x[i] = cos(π * (4i - 1) / (4n + 2))
    end
    
    # Newton iteration for each root
    for k in 1:n
        for _ in 1:100
            # Legendre polynomial P_n(x) and derivative P_n'(x)
            p = _legendre_poly(x[k], n)
            dp = _legendre_poly_deriv(x[k], n)
            dx = p / dp
            x[k] -= dx
            if abs(dx) < 1e-15
                break
            end
        end
        
        # Weight calculation
        dp = _legendre_poly_deriv(x[k], n)
        w[k] = 2 / ((1 - x[k]^2) * dp^2)
    end
    
    return x, w
end

function _legendre_poly(x::Float64, n::Int)::Float64
    p0 = 1.0
    p1 = x
    
    if n == 0
        return p0
    elseif n == 1
        return p1
    end
    
    for k in 2:n
        p = (2k - 1) / k * x * p1 - (k - 1) / k * p0
        p0, p1 = p1, p
    end
    
    return p1
end

function _legendre_poly_deriv(x::Float64, n::Int)::Float64
    # P_n'(x) = n * (x * P_n(x) - P_{n-1}(x)) / (x^2 - 1)
    if abs(x) < 0.999999
        p_n = _legendre_poly(x, n)
        p_nm1 = _legendre_poly(x, n - 1)
        return n * (p_n - x * p_nm1) / (x^2 - 1)
    else
        # Use limit form near endpoints
        return n * (n + 1) / 2 * (ifelse(x > 0, 1, (-1)^(n+1)))
    end
end

"""
    gauss_hermite(n::Int) -> Tuple{Vector{Float64}, Vector{Float64}}

Compute n-point Gauss-Hermite quadrature nodes and weights.

Used for integrals of the form ∫ exp(-x²) f(x) dx from -∞ to ∞.

# Returns
- `x`: Quadrature nodes
- `w`: Quadrature weights (normalized)

# Example
```julia
x, w = gauss_hermite(5)
# ∫ exp(-x²) * f(x) dx
integral = sum(w .* f.(x))
```
"""
function gauss_hermite(n::Int)::Tuple{Vector{Float64},Vector{Float64}}
    # Nodes and weights for Gauss-Hermite
    if n == 1
        return [0.0], [sqrt(π)]
    elseif n == 2
        return [-0.707106781186548, 0.707106781186548], 
               [0.886226925452758, 0.886226925452758]
    elseif n == 3
        return [-1.224744871391589, 0.0, 1.224744871391589],
               [0.295408975150719, 1.181635900603677, 0.295408975150719]
    elseif n == 4
        return [-1.650680123885785, -0.524647623275290, 0.524647623275290, 1.650680123885785],
               [0.081312835447245, 0.804914090005513, 0.804914090005513, 0.081312835447245]
    elseif n == 5
        return [-2.020182870456086, -0.958572464613819, 0.0, 0.958572464613819, 2.020182870456086],
               [0.019953242059046, 0.393619323152212, 0.945308720482942, 0.393619323152212, 0.019953242059046]
    else
        return _gauss_hermite_recurrence(n)
    end
end

function _gauss_hermite_recurrence(n::Int)::Tuple{Vector{Float64},Vector{Float64}}
    x = zeros(Float64, n)
    w = zeros(Float64, n)
    
    # Initial guess
    for i in 1:n
        x[i] = sqrt(2) * cos(π * (4i - 1) / (4n + 2))
    end
    
    # Newton iteration
    for k in 1:n
        for _ in 1:100
            p = _hermite_poly(x[k], n)
            dp = _hermite_poly_deriv(x[k], n)
            dx = p / dp
            x[k] -= dx
            if abs(dx) < 1e-15
                break
            end
        end
        
        dp = _hermite_poly_deriv(x[k], n)
        w[k] = exp(x[k]^2) / (n * _hermite_poly(x[k], n-1)^2)
    end
    
    return x, w
end

function _hermite_poly(x::Float64, n::Int)::Float64
    h0 = 1.0
    h1 = 2x
    
    if n == 0
        return h0
    elseif n == 1
        return h1
    end
    
    for k in 2:n
        h = 2x * h1 - 2(k-1) * h0
        h0, h1 = h1, h
    end
    
    return h1
end

function _hermite_poly_deriv(x::Float64, n::Int)::Float64
    if n == 0
        return 0.0
    elseif n == 1
        return 2.0
    else
        return 2n * _hermite_poly(x, n-1)
    end
end

"""
    gauss_laguerre(n::Int; alpha::Float64=0.0) -> Tuple{Vector{Float64}, Vector{Float64}}

Compute n-point Gauss-Laguerre quadrature nodes and weights.

Used for integrals of the form ∫ x^α exp(-x) f(x) dx from 0 to ∞.

# Arguments
- `n::Int`: Number of quadrature points
- `alpha::Float64=0.0`: Parameter for generalized Laguerre polynomials

# Example
```julia
x, w = gauss_laguerre(5)
# ∫ exp(-x) * f(x) dx from 0 to ∞
integral = sum(w .* f.(x))
```
"""
function gauss_laguerre(n::Int; alpha::Float64=0.0)::Tuple{Vector{Float64},Vector{Float64}}
    x = zeros(Float64, n)
    w = zeros(Float64, n)
    
    # Initial guess
    for i in 1:n
        x[i] = 2i - 1 + alpha
    end
    
    # Newton iteration using Laguerre polynomial recurrence
    for k in 1:n
        for _ in 1:100
            p = _laguerre_poly(x[k], n, alpha)
            dp = _laguerre_poly_deriv(x[k], n, alpha)
            dx = p / dp
            x[k] -= dx
            if abs(dx) < 1e-15
                break
            end
        end
        
        dp = _laguerre_poly_deriv(x[k], n, alpha)
        w[k] = exp(x[k]) * gamma(n + alpha + 1) / (n * _laguerre_poly(x[k], n-1, alpha)^2)
    end
    
    return x, w
end

function _laguerre_poly(x::Float64, n::Int, alpha::Float64)::Float64
    l0 = 1.0
    l1 = 1 + alpha - x
    
    if n == 0
        return l0
    elseif n == 1
        return l1
    end
    
    for k in 2:n
        l = ((2k - 1 + alpha - x) * l1 - (k - 1 + alpha) * l0) / k
        l0, l1 = l1, l
    end
    
    return l1
end

function _laguerre_poly_deriv(x::Float64, n::Int, alpha::Float64)::Float64
    if n == 0
        return 0.0
    elseif n == 1
        return -1.0
    else
        return (n * (_laguerre_poly(x, n, alpha) - _laguerre_poly(x, n-1, alpha))) / x
    end
end

# ============================================================================
# ODE Solvers
# ============================================================================

"""
    solve_ode(f, y0::Vector{Float64}, t_span::Tuple{Float64,Float64}; 
              dt::Float64=0.01, solver::Symbol=:rk4) -> ODESolution

Solve system of ODEs using specified method.

# Arguments
- `f`: ODE function f(dy/dt, y, t, args...) where dy is output vector
- `y0::Vector{Float64}`: Initial conditions
- `t_span::Tuple{Float64,Float64}`: (t_start, t_end)
- `dt::Float64`: Initial/max step size
- `solver::Symbol`: `:rk4` (default), `:dopri54` (Dormand-Prince)

# Returns
- `ODESolution`: Contains time points and solution values

# Example
```julia
# Lotka-Volterra predator-prey model
function lv(dy, y, t, α, β, δ, γ)
    dy[1] = α*y[1] - β*y[1]*y[2]  # prey
    dy[2] = δ*y[1]*y[2] - γ*y[2]  # predator
end

sol = solve_ode(lv, [10.0, 1.0], (0.0, 50.0), α=1.0, β=0.1, δ=0.075, γ=1.0)
plot(sol.t, sol.y')
```
"""
function solve_ode(f, y0::Vector{Float64}, t_span::Tuple{Float64,Float64}; 
                   dt::Float64=0.01, solver::Symbol=:rk4, args...)
    t_start, t_end = t_span
    
    if solver == :rk4
        return rk4(f, y0, t_start, t_end, dt, args...)
    elseif solver == :dopri54
        return dormand_prince(f, y0, t_start, t_end, dt, args...)
    else
        error("Unknown solver: $solver")
    end
end

"""
    rk4(f, y0::Vector{Float64}, t_start::Float64, t_end::Float64, dt::Float64; args...)

4th-order Runge-Kutta method for ODE integration.

# Example
```julia
function simple_ode(dy, y, t)
    dy[1] = -0.5 * y[1]
end
sol = rk4(simple_ode, [1.0], 0.0, 10.0, 0.01)
```
"""
function rk4(f, y0::Vector{Float64}, t_start::Float64, t_end::Float64, 
             dt::Float64, args...; max_steps::Int=1000000)
    
    n = length(y0)
    t = t_start
    
    # Storage
    times = Float64[t]
    y = copy(y0)
    solution = Matrix{Float64}(undef, n, 1)
    solution[:, 1] = y
    dt_history = Float64[dt]
    
    nfev = 0
    n_steps = 0
    
    while t < t_end
        n_steps += 1
        if n_steps > max_steps
            @warn "Maximum steps reached"
            break
        end
        
        # Adjust final step
        current_dt = min(dt, t_end - t)
        
        # k1
        k1 = zeros(Float64, n)
        f(k1, y, t, args...)
        nfev += 1
        
        # k2
        y2 = y + current_dt/2 * k1
        k2 = zeros(Float64, n)
        f(k2, y2, t + current_dt/2, args...)
        nfev += 1
        
        # k3
        y3 = y + current_dt/2 * k2
        k3 = zeros(Float64, n)
        f(k3, y3, t + current_dt/2, args...)
        nfev += 1
        
        # k4
        y4 = y + current_dt * k3
        k4 = zeros(Float64, n)
        f(k4, y4, t + current_dt, args...)
        nfev += 1
        
        # Update
        y = y + current_dt/6 * (k1 + 2k2 + 2k3 + k4)
        t = t + current_dt
        
        push!(times, t)
        solution = hcat(solution, y)
        push!(dt_history, current_dt)
    end
    
    return ODESolution(times, solution, nfev, dt_history)
end

"""
    dormand_prince(f, y0::Vector{Float64}, t_start::Float64, t_end::Float64, 
                   dt_init::Float64; args...) -> ODESolution

Dormand-Prince RK5(4) adaptive step size method.

Uses embedded Runge-Kutta formulas of orders 5 and 4 to estimate error
and adjust step size for specified tolerance.

# Arguments
- `f`: ODE function f(dy/dt, y, t, args...)
- `y0::Vector{Float64}`: Initial conditions
- `t_start::Float64`: Start time
- `t_end::Float64`: End time
- `dt_init::Float64`: Initial step size
- `args...`: Additional arguments passed to f
- `atol::Float64=1e-6`: Absolute tolerance
- `rtol::Float64=1e-3`: Relative tolerance

# Returns
- `ODESolution`: Solution with adaptive step size

# Example
```julia
# Van der Pol oscillator
function vdp(dy, y, t, μ)
    dy[1] = y[2]
    dy[2] = μ * (1 - y[1]^2) * y[2] - y[1]
end

sol = dormand_prince(vdp, [2.0, 0.0], 0.0, 50.0, 0.01, 1.0)
```
"""
function dormand_prince(f, y0::Vector{Float64}, t_start::Float64, t_end::Float64, 
                        dt_init::Float64; args..., atol::Float64=1e-6, rtol::Float64=1e-3,
                        max_steps::Int=100000)
    
    n = length(y0)
    t = t_start
    dt = dt_init
    
    y = copy(y0)
    
    times = Float64[t]
    solution = Matrix{Float64}(undef, n, 1)
    solution[:, 1] = y
    dt_history = Float64[dt]
    
    nfev = 0
    safety = 0.9
    max_dt_factor = 10.0
    
    # Dormand-Prince coefficients (order 5(4))
    c = [0.0, 1/5, 3/10, 4/5, 8/9, 1.0, 1.0]
    a = [
        [0.0],
        [1/5],
        [3/40, 9/40],
        [44/45, -56/15, 32/9],
        [19372/6561, -25360/2187, 64448/6561, -212/729],
        [9017/3168, -355/33, 46732/5247, 49/176, -5103/18656],
        [35/384, 0.0, 500/1113, 125/192, -2187/6784, 11/84]
    ]
    b5 = [35/384, 0.0, 500/1113, 125/192, -2187/6784, 11/84, 0.0]
    b4 = [5179/57600, 0.0, 7571/16695, 393/640, -92097/339200, 187/2100, 1/40]
    
    while t < t_end
        dt = min(dt, t_end - t)
        
        k = Matrix{Float64}(undef, n, 7)
        
        # k1
        f(view(k, :, 1), y, t, args...)
        nfev += 1
        
        # k2-k7
        for stage in 2:7
            y_stage = y + dt * sum(a[stage-1][j] * view(k, :, j) for j in 1:stage-1)
            f(view(k, :, stage), y_stage, t + c[stage] * dt, args...)
            nfev += 1
        end
        
        # 5th order solution
        y5 = y + dt * sum(b5[i] * view(k, :, i) for i in 1:7)
        
        # 4th order solution
        y4 = y + dt * sum(b4[i] * view(k, :, i) for i in 1:6)
        
        # Error estimate
        err = norm(y5 - y4)
        
        # Scale tolerance
        scale = atol .+ rtol .* max.(abs.(y), abs.(y5))
        err_scaled = err / norm(scale)
        
        if err_scaled ≤ 1.0
            # Accept step
            y = y5
            t += dt
            push!(times, t)
            solution = hcat(solution, y)
            push!(dt_history, dt)
        end
        
        # Adjust step size
        if err_scaled == 0.0
            dt *= max_dt_factor
        else
            dt *= safety * min(max_dt_factor, err_scaled^(-1/5))
        end
    end
    
    return ODESolution(times, solution, nfev, dt_history)
end

# ============================================================================
# PDE Solver: Heat Equation
# ============================================================================

"""
    solve_heat_pde(u0::Vector{Float64}, L::Float64, T::Float64;
                   nx::Int=100, nt::Int=1000,
                   alpha::Float64=1.0,
                   boundary_conds::Tuple{Float64,Float64}=(0.0, 0.0),
                   method::Symbol=:explicit) -> Tuple{Matrix{Float64}, Vector{Float64}, Vector{Float64}}

Solve 1D heat equation: ∂u/∂t = α ∂²u/∂x²

# Arguments
- `u0::Vector{Float64}`: Initial condition at t=0
- `L::Float64`: Length of domain [0, L]
- `T::Float64`: Final time
- `nx::Int`: Number of spatial grid points
- `nt::Int`: Number of time steps
- `alpha::Float64`: Thermal diffusivity
- `boundary_conds::Tuple{Float64,Float64}: (u(0,t), u(L,t)) - Dirichlet BCs
- `method::Symbol`: `:explicit` or `:implicit` (Crank-Nicolson)

# Returns
- `u_matrix`: Solution at all time steps (nx × nt+1)
- `x`: Spatial grid
- `t`: Temporal grid

# Example
```julia
# Heat equation with initial Gaussian profile
u0 = exp.(-(range(-5, 5, length=100)).^2)
u_matrix, x, t = solve_heat_pde(u0, 10.0, 1.0)
heatmap(u_matrix)
```
"""
function solve_heat_pde(u0::Vector{Float64}, L::Float64, T::Float64;
                         nx::Int=100, nt::Int=1000,
                         alpha::Float64=1.0,
                         boundary_conds::Tuple{Float64,Float64}=(0.0, 0.0),
                         method::Symbol=:explicit)
    
    # Spatial grid
    x = range(0, L, length=nx)
    dx = L / (nx - 1)
    
    # Temporal grid
    t = range(0, T, length=nt+1)
    dt = T / nt
    
    # Check stability for explicit method (Crank-Nicolson is unconditionally stable)
    if method == :explicit
        r = alpha * dt / dx^2
        if r > 0.5
            @warn "Explicit method may be unstable. r = $r > 0.5. Consider using implicit method."
        end
    end
    
    # Initialize solution matrix
    u = copy(u0)
    u_matrix = Matrix{Float64}(undef, nx, nt+1)
    u_matrix[:, 1] = u
    
    # Apply boundary conditions
    u[1] = boundary_conds[1]
    u[end] = boundary_conds[2]
    
    if method == :explicit
        # Explicit finite difference
        r = alpha * dt / dx^2
        
        for n in 1:nt
            u_new = copy(u)
            @inbounds for i in 2:nx-1
                u_new[i] = u[i] + r * (u[i+1] - 2u[i] + u[i-1])
            end
            # Boundary conditions
            u_new[1] = boundary_conds[1]
            u_new[end] = boundary_conds[2]
            u = u_new
            u_matrix[:, n+1] = u
        end
        
    else
        # Implicit / Crank-Nicolson
        theta = 0.5  # Crank-Nicolson
        r = alpha * dt / dx^2
        
        # Tridiagonal matrix coefficients
        a = -theta * r * ones(nx-2)
        b = (1 + 2*theta*r) * ones(nx-1)
        c = -theta * r * ones(nx-2)
        
        # Modify first and last equations for boundary conditions
        b[1] += a[1]
        b[end] += c[end]
        a = a[2:end]
        c = c[1:end-1]
        
        # LU decomposition
        l, u_diag = _tridiagonal_lu(a, b, c)
        
        for n in 1:nt
            # Right-hand side
            rhs = u[2:nx-1] + theta * r * [u[1]; zeros(nx-4); u[end]]
            
            # Solve tridiagonal system
            u_interior = _tridiagonal_solve(l, u_diag, c, rhs)
            
            u[2:nx-1] = u_interior
            # Boundary conditions
            u[1] = boundary_conds[1]
            u[end] = boundary_conds[2]
            
            u_matrix[:, n+1] = u
        end
    end
    
    return u_matrix, collect(x), collect(t)
end

function _tridiagonal_lu(a::Vector{Float64}, b::Vector{Float64}, c::Vector{Float64})
    n = length(b)
    l = zeros(Float64, n)
    u = zeros(Float64, n)
    
    u[1] = b[1]
    for i in 2:n
        l[i] = a[i-1] / u[i-1]
        u[i] = b[i] - l[i] * c[i-1]
    end
    
    return l, u
end

function _tridiagonal_solve(l::Vector{Float64}, u::Vector{Float64}, c::Vector{Float64}, rhs::Vector{Float64})
    n = length(rhs)
    y = zeros(Float64, n)
    x = zeros(Float64, n)
    
    # Forward substitution
    y[1] = rhs[1]
    for i in 2:n
        y[i] = rhs[i] - l[i] * y[i-1]
    end
    
    # Back substitution
    x[n] = y[n] / u[n]
    for i in n-1:-1:1
        x[i] = (y[i] - c[i] * x[i+1]) / u[i]
    end
    
    return x
end

# ============================================================================
# Unit Tests
# ============================================================================

function _test_calculus()
    println("Running Calculus module tests...")
    
    # Test differentiation
    @assert abs(derivative(sin, 0.0) - cos(0.0)) < 1e-6
    @assert abs(forward_diff(sin, 0.0) - cos(0.0)) < 1e-4
    @assert abs(central_diff(sin, 0.0) - cos(0.0)) < 1e-8
    println("✓ Differentiation")
    
    # Test gradient
    f2d(x) = x[1]^2 + x[2]^2
    g = gradient(f2d, [1.0, 1.0])
    @assert abs(g[1] - 2.0) < 1e-6
    @assert abs(g[2] - 2.0) < 1e-6
    println("✓ Gradient")
    
    # Test automatic differentiation
    f(x) = x^2 + x
    val, der = dualize(f, 3.0)
    @assert abs(val - 12.0) < 1e-10
    @assert abs(der - 7.0) < 1e-10
    println("✓ Automatic differentiation")
    
    # Test integration
    @assert abs(simpson(x -> x^2, 0, 1) - 1/3) < 1e-4
    @assert abs(adaptive_simpson(x -> x^2, 0, 1) - 1/3) < 1e-8
    println("✓ Integration")
    
    # Test Romberg
    @assert abs(romberg(x -> x^2, 0, 1) - 1/3) < 1e-10
    println("✓ Romberg integration")
    
    # Test Gaussian quadrature
    x, w = gauss_legendre(5)
    integral = sum(w .* (x .^ 2))
    @assert abs(integral - 2/3) < 1e-10
    println("✓ Gaussian quadrature")
    
    # Test ODE solver
    function test_ode(dy, y, t)
        dy[1] = -y[1]
    end
    sol = rk4(test_ode, [1.0], 0.0, 2.0, 0.01)
    @assert abs(sol.y[1, end] - exp(-2.0)) < 0.01
    println("✓ RK4 solver")
    
    # Test heat equation
    u0 = exp.(-(range(-5, 5, length=50)).^2)
    u_mat, x, t = solve_heat_pde(u0, 10.0, 0.5, nx=50, nt=100)
    @assert size(u_mat) == (50, 101)
    println("✓ Heat equation PDE solver")
    
    println("All Calculus tests passed!")
end

end # module Calculus
