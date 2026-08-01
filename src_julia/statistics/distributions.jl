"""
    Distributions.jl - Statistical Distributions Module

This module provides comprehensive probability distributions including:
- Continuous: Normal, Uniform, Exponential, Gamma, Beta, Chi2, t, F, LogNormal, Weibull, Cauchy, Laplace
- Discrete: Poisson, Binomial, Bernoulli
- MLE parameter estimation
- Goodness of fit tests (Kolmogorov-Smirnov, Chi-square)
- Confidence intervals
- Bootstrap resampling
- Monte Carlo utilities

# Examples

```julia
using WClangScientific.Statistics

# PDF and CDF
p = pdf(Normal(0, 1), 0.0)  # = 0.3989
P = cdf(Normal(0, 1), 0.0)  # = 0.5
x = quantile(Normal(0, 1), 0.975)  # ≈ 1.96

# MLE estimation
data = rand(Normal(5, 2), 1000)
mu_hat, sigma_hat = mle_normal(data)

# Hypothesis testing
ks_stat, p_value = kolmogorov_smirnov(data, Normal(5, 2))

# Confidence interval
ci = confidence_interval(data, 0.95)
```

# References

- Johnson, N. L., et al. (1994). Continuous Univariate Distributions
- Casella, G., & Berger, R. L. (2002). Statistical Inference
- Efron, B., & Tibshirani, R. J. (1993). An Introduction to Bootstrap
"""
module Distributions

using Statistics: mean, var, std, median, quantile as stat_quantile
using Random: Random

export
    # Distribution types
    Normal, Uniform, Exponential, Gamma, Beta, ChiSquare, TDist, FDist,
    Poisson, Binomial, Bernoulli, LogNormal, Weibull, Cauchy, Laplace,
    
    # Functions
    pdf, cdf, quantile, logpdf, logcdf,
    
    # Statistics
    mle_normal, mle_exponential, mle_gamma, mle_beta, mle_poisson, mle_binomial,
    
    # Hypothesis testing
    kolmogorov_smirnov, chi_square_test, t_test, z_test, anova,
    
    # Confidence intervals
    confidence_interval, ci_mean, ci_variance, ci_proportion,
    
    # Bootstrap
    bootstrap, bootstrap_ci,
    
    # Utilities
    moments, skewness, kurtosis, sample

# ============================================================================
# Type Definitions
# ============================================================================

abstract type Distribution end

"""
    Normal(μ, σ)

Normal (Gaussian) distribution with mean μ and standard deviation σ.

# Fields
- `μ::Float64`: Mean
- `σ::Float64`: Standard deviation (must be positive)
- `σ²::Float64`: Variance

# Example
```julia
d = Normal(0, 1)
x = rand(d)  # Sample from standard normal
p = pdf(d, 0.0)  # PDF at 0
```
"""
struct Normal <: Distribution
    μ::Float64
    σ::Float64
    σ²::Float64
    
    function Normal(μ::Float64, σ::Float64)
        σ > 0 || error("σ must be positive")
        new(μ, σ, σ^2)
    end
end

Normal(μ::Float64=0.0) = Normal(μ, 1.0)

"""
    Uniform(a, b)

Continuous uniform distribution on [a, b].

# Fields
- `a::Float64`: Lower bound
- `b::Float64`: Upper bound
"""
struct Uniform <: Distribution
    a::Float64
    b::Float64
    
    function Uniform(a::Float64, b::Float64)
        a < b || error("a must be less than b")
        new(a, b)
    end
end

"""
    Exponential(λ)

Exponential distribution with rate λ.

# Fields
- `λ::Float64`: Rate parameter (must be positive)
"""
struct Exponential <: Distribution
    λ::Float64
    
    function Exponential(λ::Float64)
        λ > 0 || error("λ must be positive")
        new(λ)
    end
end

"""
    Gamma(α, β)

Gamma distribution with shape α and rate β.

# Fields
- `α::Float64`: Shape parameter (also called k)
- `β::Float64`: Rate parameter (also called θ = 1/β for scale)
"""
struct Gamma <: Distribution
    α::Float64
    β::Float64
    
    function Gamma(α::Float64, β::Float64)
        α > 0 && β > 0 || error("α and β must be positive")
        new(α, β)
    end
end

"""
    Beta(α, β)

Beta distribution with shape parameters α and β.

# Fields
- `α::Float64`: First shape parameter
- `β::Float64`: Second shape parameter
"""
struct Beta <: Distribution
    α::Float64
    β::Float64
    
    function Beta(α::Float64, β::Float64)
        α > 0 && β > 0 || error("α and β must be positive")
        new(α, β)
    end
end

"""
    ChiSquare(k)

Chi-square distribution with k degrees of freedom.

# Fields
- `k::Int`: Degrees of freedom
"""
struct ChiSquare <: Distribution
    k::Int
    
    function ChiSquare(k::Int)
        k > 0 || error("k must be positive")
        new(k)
    end
end

"""
    TDist(ν)

Student's t distribution with ν degrees of freedom.

# Fields
- `ν::Float64`: Degrees of freedom
"""
struct TDist <: Distribution
    ν::Float64
    
    function TDist(ν::Float64)
        ν > 0 || error("ν must be positive")
        new(ν)
    end
end

"""
    FDist(d1, d2)

F distribution with d1 and d2 degrees of freedom.

# Fields
- `d1::Int`: Numerator degrees of freedom
- `d2::Int`: Denominator degrees of freedom
"""
struct FDist <: Distribution
    d1::Int
    d2::Int
    
    function FDist(d1::Int, d2::Int)
        d1 > 0 && d2 > 0 || error("d1 and d2 must be positive")
        new(d1, d2)
    end
end

"""
    Poisson(λ)

Poisson distribution with mean λ.

# Fields
- `λ::Float64`: Mean (also variance)
"""
struct Poisson <: Distribution
    λ::Float64
    
    function Poisson(λ::Float64)
        λ > 0 || error("λ must be positive")
        new(λ)
    end
end

"""
    Binomial(n, p)

Binomial distribution with n trials and success probability p.

# Fields
- `n::Int`: Number of trials
- `p::Float64`: Probability of success
"""
struct Binomial <: Distribution
    n::Int
    p::Float64
    
    function Binomial(n::Int, p::Float64)
        n > 0 && 0 ≤ p ≤ 1 || error("Invalid parameters")
        new(n, p)
    end
end

"""
    Bernoulli(p)

Bernoulli distribution with success probability p.

# Fields
- `p::Float64`: Probability of success
"""
struct Bernoulli <: Distribution
    p::Float64
    
    function Bernoulli(p::Float64)
        0 ≤ p ≤ 1 || error("p must be in [0,1]")
        new(p)
    end
end

"""
    LogNormal(μ, σ)

Log-normal distribution with parameters μ and σ (of the underlying normal).

# Fields
- `μ::Float64`: Mean of underlying normal
- `σ::Float64`: Std of underlying normal
"""
struct LogNormal <: Distribution
    μ::Float64
    σ::Float64
    
    function LogNormal(μ::Float64, σ::Float64)
        σ > 0 || error("σ must be positive")
        new(μ, σ)
    end
end

"""
    Weibull(λ, k)

Weibull distribution with scale λ and shape k.

# Fields
- `λ::Float64`: Scale parameter
- `k::Float64`: Shape parameter
"""
struct Weibull <: Distribution
    λ::Float64
    k::Float64
    
    function Weibull(λ::Float64, k::Float64)
        λ > 0 && k > 0 || error("λ and k must be positive")
        new(λ, k)
    end
end

"""
    Cauchy(x0, γ)

Cauchy (Lorentzian) distribution with location x0 and scale γ.

# Fields
- `x0::Float64`: Location parameter
- `γ::Float64`: Scale parameter (half-width at half-maximum)
"""
struct Cauchy <: Distribution
    x0::Float64
    γ::Float64
    
    function Cauchy(x0::Float64, γ::Float64)
        γ > 0 || error("γ must be positive")
        new(x0, γ)
    end
end

"""
    Laplace(μ, b)

Laplace (double exponential) distribution with location μ and scale b.

# Fields
- `μ::Float64`: Location parameter
- `b::Float64`: Scale parameter
"""
struct Laplace <: Distribution
    μ::Float64
    b::Float64
    
    function Laplace(μ::Float64, b::Float64)
        b > 0 || error("b must be positive")
        new(μ, b)
    end
end

# ============================================================================
# Special Functions
# ============================================================================

"""
    log_gamma(x::Float64) -> Float64

Log gamma function using Lanczos approximation.
"""
function log_gamma(x::Float64)::Float64
    # Lanczos approximation
    g = 7
    c = [
        0.99999999999980993,
        676.5203681218851,
        -1259.1392167224028,
        771.32342877765313,
        -176.61502916214059,
        12.507343278686905,
        -0.13857109526572012,
        9.9843695780195716e-6,
        1.5056327351493116e-7
    ]
    
    if x < 0.5
        return log(π) - log_gamma(1 - x) - log(abs(sin(π * x)))
    end
    
    x -= 1
    a = c[1]
    for i in 2:g+1
        a += c[i] / (x + i - 1)
    end
    
    t = x + g + 0.5
    return log(sqrt(2π)) + (x + 0.5) * log(t) - t + log(a)
end

"""
    gamma(x::Float64) -> Float64

Gamma function.
"""
function gamma(x::Float64)::Float64
    return exp(log_gamma(x))
end

"""
    beta(a::Float64, b::Float64) -> Float64

Beta function B(a, b) = Γ(a)Γ(b)/Γ(a+b).
"""
function beta(a::Float64, b::Float64)::Float64
    return exp(log_gamma(a) + log_gamma(b) - log_gamma(a + b))
end

"""
    log_factorial(n::Int) -> Float64

Log of n! using Stirling's approximation.
"""
function log_factorial(n::Int)::Float64
    if n < 20
        # Use exact for small n
        result = 0.0
        for i in 2:n
            result += log(i)
        end
        return result
    end
    # Stirling approximation
    return n * log(n) - n + 0.5 * log(2π * n)
end

"""
    erf(x::Float64) -> Float64

Error function using Taylor series.
"""
function erf(x::Float64)::Float64
    if abs(x) > 4.0
        return sign(x) * sqrt(1 - exp(-2x^2) / (π * abs(x)) * (1 - 1/(2x^2)))
    end
    
    t = 1 / (1 + 0.5 * abs(x))
    tau = t * exp(-x^2 - 1.26551223 + 
                  t * (1.00002368 + 
                  t * (0.37409196 + 
                  t * (0.09678418 + 
                  t * (-0.18628806 + 
                  t * (0.27886807 + 
                  t * (-1.13520398 + 
                  t * (1.48851587 + 
                  t * (-0.82215223 + 
                  t * 0.17087277)))))))))
    return sign(x) * (1 - tau)
end

"""
    erfc(x::Float64) -> Float64

Complementary error function.
"""
function erfc(x::Float64)::Float64
    return 1 - erf(x)
end

# ============================================================================
# PDF Functions
# ============================================================================

"""
    pdf(d::Distribution, x::Real) -> Float64

Probability density function.

# Example
```julia
pdf(Normal(0, 1), 0.0)  # ≈ 0.3989
pdf(Uniform(0, 1), 0.5)  # = 1.0
```
"""
function pdf(d::Normal, x::Real)::Float64
    z = (x - d.μ) / d.σ
    return exp(-0.5 * z^2) / (d.σ * sqrt(2π))
end

function pdf(d::Uniform, x::Real)::Float64
    if d.a ≤ x ≤ d.b
        return 1.0 / (d.b - d.a)
    end
    return 0.0
end

function pdf(d::Exponential, x::Real)::Float64
    if x < 0
        return 0.0
    end
    return d.λ * exp(-d.λ * x)
end

function pdf(d::Gamma, x::Real)::Float64
    if x ≤ 0
        return 0.0
    end
    return d.β^d.α * x^(d.α - 1) * exp(-d.β * x) / gamma(d.α)
end

function pdf(d::Beta, x::Real)::Float64
    if x ≤ 0 || x ≥ 1
        return 0.0
    end
    return x^(d.α - 1) * (1 - x)^(d.β - 1) / beta(d.α, d.β)
end

function pdf(d::ChiSquare, x::Real)::Float64
    if x ≤ 0
        return 0.0
    end
    k = d.k
    return x^(k/2 - 1) * exp(-x/2) / (2^(k/2) * gamma(k/2))
end

function pdf(d::TDist, x::Real)::Float64
    ν = d.ν
    return gamma((ν + 1) / 2) * (1 + x^2 / ν)^(-(ν + 1) / 2) / 
           (sqrt(ν * π) * gamma(ν / 2))
end

function pdf(d::FDist, x::Real)::Float64
    if x ≤ 0
        return 0.0
    end
    d1, d2 = d.d1, d.d2
    num = sqrt((d1 * x)^d1 * d2^d2)
    den = x * (d1 * x + d2)^((d1 + d2) / 2)
    return num / (d1 * beta(d1 / 2, d2 / 2) * den)
end

function pdf(d::Poisson, k::Real)::Float64
    if k < 0 || floor(k) != k
        return 0.0
    end
    return exp(k * log(d.λ) - d.λ - log_factorial(Int(k)))
end

function pdf(d::Binomial, k::Real)::Float64
    if k < 0 || floor(k) != k || k > d.n
        return 0.0
    end
    k = Int(k)
    return exp(log_factorial(d.n) - log_factorial(k) - log_factorial(d.n - k) +
               k * log(d.p) + (d.n - k) * log(1 - d.p))
end

function pdf(d::Bernoulli, k::Real)::Float64
    if k == 0
        return 1 - d.p
    elseif k == 1
        return d.p
    end
    return 0.0
end

function pdf(d::LogNormal, x::Real)::Float64
    if x ≤ 0
        return 0.0
    end
    z = (log(x) - d.μ) / d.σ
    return exp(-0.5 * z^2) / (x * d.σ * sqrt(2π))
end

function pdf(d::Weibull, x::Real)::Float64
    if x < 0
        return 0.0
    end
    return (d.k / d.λ) * (x / d.λ)^(d.k - 1) * exp(-(x / d.λ)^d.k)
end

function pdf(d::Cauchy, x::Real)::Float64
    return d.γ / (π * ((x - d.x0)^2 + d.γ^2))
end

function pdf(d::Laplace, x::Real)::Float64
    return exp(-abs(x - d.μ) / d.b) / (2 * d.b)
end

# ============================================================================
# CDF Functions
# ============================================================================

"""
    cdf(d::Distribution, x::Real) -> Float64

Cumulative distribution function.

# Example
```julia
cdf(Normal(0, 1), 0.0)  # = 0.5
cdf(Uniform(0, 1), 0.5)  # = 0.5
```
"""
function cdf(d::Normal, x::Real)::Float64
    return 0.5 * (1 + erf((x - d.μ) / (d.σ * sqrt(2))))
end

function cdf(d::Uniform, x::Real)::Float64
    if x < d.a
        return 0.0
    elseif x > d.b
        return 1.0
    else
        return (x - d.a) / (d.b - d.a)
    end
end

function cdf(d::Exponential, x::Real)::Float64
    if x < 0
        return 0.0
    end
    return 1 - exp(-d.λ * x)
end

function cdf(d::Gamma, x::Real)::Float64
    if x ≤ 0
        return 0.0
    end
    # Lower incomplete gamma function (regularized)
    return _gammainc(d.α, d.β * x)
end

function cdf(d::Beta, x::Real)::Float64
    if x ≤ 0
        return 0.0
    elseif x ≥ 1
        return 1.0
    end
    return _betainc(d.α, d.β, x)
end

function cdf(d::ChiSquare, x::Real)::Float64
    return cdf(Gamma(d.k / 2, 0.5), x)
end

function cdf(d::TDist, x::Real)::Float64
    ν = d.ν
    # Use relationship with incomplete beta function
    t = ν / (x^2 + ν)
    return 1 - 0.5 * _betainc(ν / 2, 0.5, t)
end

function cdf(d::FDist, x::Real)::Float64
    if x ≤ 0
        return 0.0
    end
    d1, d2 = d.d1, d.d2
    t = d1 * x / (d1 * x + d2)
    return _betainc(d1 / 2, d2 / 2, t)
end

function cdf(d::Poisson, k::Real)::Float64
    if k < 0
        return 0.0
    end
    k = floor(Int, k)
    # Sum of probabilities
    p = 0.0
    for i in 0:k
        p += pdf(d, i)
    end
    return p
end

function cdf(d::Binomial, k::Real)::Float64
    if k < 0
        return 0.0
    end
    k = floor(Int, k)
    p = 0.0
    for i in 0:k
        p += pdf(d, i)
    end
    return p
end

function cdf(d::Bernoulli, k::Real)::Float64
    if k < 0
        return 0.0
    elseif k < 1
        return 1 - d.p
    else
        return 1.0
    end
end

function cdf(d::LogNormal, x::Real)::Float64
    return cdf(Normal(d.μ, d.σ), log(x))
end

function cdf(d::Weibull, x::Real)::Float64
    if x < 0
        return 0.0
    end
    return 1 - exp(-(x / d.λ)^d.k)
end

function cdf(d::Cauchy, x::Real)::Float64
    return 0.5 + atan((x - d.x0) / d.γ) / π
end

function cdf(d::Laplace, x::Real)::Float64
    if x < d.μ
        return 0.5 * exp((x - d.μ) / d.b)
    else
        return 1 - 0.5 * exp(-(x - d.μ) / d.b)
    end
end

# ============================================================================
# Quantile Functions
# ============================================================================

"""
    quantile(d::Distribution, p::Real) -> Float64

Inverse CDF (quantile function).

# Example
```julia
quantile(Normal(0, 1), 0.975)  # ≈ 1.96
```
"""
function quantile(d::Normal, p::Real)::Float64
    # Newton-Raphson with initial guess from approximation
    x = _normal_approx(p)
    for _ in 1:10
        cdf_val = cdf(d, x)
        pdf_val = pdf(d, x)
        if pdf_val < 1e-15
            break
        end
        x_new = x - (cdf_val - p) / pdf_val
        if abs(x_new - x) < 1e-12
            break
        end
        x = x_new
    end
    return x
end

function _normal_approx(p::Float64)::Float64
    # Rational approximation for standard normal quantile
    if p <= 0
        return -Inf
    elseif p >= 1
        return Inf
    elseif p < 0.5
        t = sqrt(-2 * log(p))
    else
        t = sqrt(-2 * log(1 - p))
    end
    
    c = [2.515517, 0.802853, 0.010328]
    d = [1.432788, 0.189269, 0.001308]
    
    x = t - (c[1] + c[2] * t + c[3] * t^2) / (1 + d[1] * t + d[2] * t^2 + d[3] * t^3)
    
    return p < 0.5 ? -x : x
end

function quantile(d::Uniform, p::Real)::Float64
    return d.a + p * (d.b - d.a)
end

function quantile(d::Exponential, p::Real)::Float64
    return -log(1 - p) / d.λ
end

function quantile(d::Gamma, p::Real)::Float64
    # Binary search
    lo, hi = 0.0, 100.0
    while hi - lo > 1e-10
        mid = (lo + hi) / 2
        if cdf(d, mid) < p
            lo = mid
        else
            hi = mid
        end
    end
    return (lo + hi) / 2
end

function quantile(d::Beta, p::Real)::Float64
    lo, hi = 0.0, 1.0
    while hi - lo > 1e-10
        mid = (lo + hi) / 2
        if cdf(d, mid) < p
            lo = mid
        else
            hi = mid
        end
    end
    return (lo + hi) / 2
end

function quantile(d::ChiSquare, p::Real)::Float64
    return quantile(Gamma(d.k / 2, 0.5), p)
end

function quantile(d::TDist, p::Real)::Float64
    # Newton-Raphson
    x = _normal_approx(p)
    for _ in 1:20
        c = cdf(d, x) - p
        if abs(c) < 1e-12
            break
        end
        x = x - c / pdf(d, x)
    end
    return x
end

function quantile(d::FDist, p::Real)::Float64
    # Binary search
    lo, hi = 0.0, 1000.0
    while hi - lo > 1e-10
        mid = (lo + hi) / 2
        if cdf(d, mid) < p
            lo = mid
        else
            hi = mid
        end
    end
    return (lo + hi) / 2
end

function quantile(d::Poisson, p::Real)::Float64
    # Binary search
    lo, hi = 0, 100
    while hi - lo > 1
        mid = (lo + hi) ÷ 2
        if cdf(d, mid) < p
            lo = mid + 1
        else
            hi = mid
        end
    end
    return (lo + hi) / 2
end

function quantile(d::Binomial, p::Real)::Float64
    lo, hi = 0, d.n
    while hi - lo > 1
        mid = (lo + hi) ÷ 2
        if cdf(d, mid) < p
            lo = mid + 1
        else
            hi = mid
        end
    end
    return (lo + hi) / 2
end

function quantile(d::Weibull, p::Real)::Float64
    return d.λ * (-log(1 - p))^(1 / d.k)
end

function quantile(d::Cauchy, p::Real)::Float64
    return d.x0 + d.γ * tan(π * (p - 0.5))
end

function quantile(d::Laplace, p::Real)::Float64
    if p < 0.5
        return d.μ + d.b * log(2 * p)
    else
        return d.μ - d.b * log(2 * (1 - p))
    end
end

# ============================================================================
# Log PDF Functions
# ============================================================================

"""
    logpdf(d::Distribution, x::Real) -> Float64

Log of probability density function.
"""
function logpdf(d::Normal, x::Real)::Float64
    z = (x - d.μ) / d.σ
    return -0.5 * z^2 - log(d.σ) - 0.5 * log(2π)
end

function logpdf(d::Exponential, x::Real)::Float64
    if x < 0
        return -Inf
    end
    return log(d.λ) - d.λ * x
end

function logpdf(d::Gamma, x::Real)::Float64
    if x ≤ 0
        return -Inf
    end
    return d.α * log(d.β) + (d.α - 1) * log(x) - d.β * x - log_gamma(d.α)
end

function logpdf(d::Poisson, k::Real)::Float64
    if k < 0 || floor(k) != k
        return -Inf
    end
    return k * log(d.λ) - d.λ - log_factorial(Int(k))
end

# ============================================================================
# Incomplete Beta and Gamma Functions
# ============================================================================

function _gammainc(a::Float64, x::Float64)::Float64
    # Series expansion for regularized incomplete gamma
    if x <= 0
        return 0.0
    elseif x < a + 1
        # Series representation
        sum_val = 1 / a
        term = 1 / a
        for n in 1:100
            term *= x / (a + n)
            sum_val += term
            if abs(term) < sum_val * 1e-15
                break
            end
        end
        return sum_val * exp(-x + a * log(x) - log_gamma(a))
    else
        # Continued fraction
        return 1 - _gammainc_complement(a, x)
    end
end

function _gammainc_complement(a::Float64, x::Float64)::Float64
    # Continued fraction for complement
    b = x + 1 - a
    c = 1 / 1e-30
    d = 1 / b
    h = d
    
    for i in 1:100
        an = -i * (i - a)
        b += 2
        d = an * d + b
        if abs(d) < 1e-30
            d = 1e-30
        end
        c = b + an / c
        if abs(c) < 1e-30
            c = 1e-30
        end
        d = 1 / d
        del = d * c
        h *= del
        if abs(del - 1) < 1e-15
            break
        end
    end
    
    return exp(-x + a * log(x) - log_gamma(a)) * h
end

function _betainc(a::Float64, b::Float64, x::Float64)::Float64
    # Incomplete beta function using continued fraction
    if x == 0 || x == 1
        return x
    end
    
    if x < 0 || x > 1
        error("x must be in [0, 1]")
    end
    
    # Use symmetry relation
    if x > (a + 1) / (a + b + 2)
        return 1 - _betainc(b, a, 1 - x)
    end
    
    lbeta = log_gamma(a) + log_gamma(b) - log_gamma(a + b)
    
    # Continued fraction
    qab = a + b
    qap = a + 1
    qam = a - 1
    c = 1.0
    d = 1 - qab * x / qap
    if abs(d) < 1e-30
        d = 1e-30
    end
    d = 1 / d
    h = d
    
    for m in 1:100
        m2 = 2 * m
        aa = m * (b - m) * x / ((qam + m2) * (a + m2))
        d = 1 + aa * d
        if abs(d) < 1e-30
            d = 1e-30
        end
        c = 1 + aa / c
        if abs(c) < 1e-30
            c = 1e-30
        end
        d = 1 / d
        del = d * c
        h *= del
        
        aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2))
        d = 1 + aa * d
        if abs(d) < 1e-30
            d = 1e-30
        end
        c = 1 + aa / c
        if abs(c) < 1e-30
            c = 1e-30
        end
        d = 1 / d
        del = d * c
        h *= del
        
        if abs(del - 1) < 1e-15
            break
        end
    end
    
    return exp(a * log(x) + b * log(1 - x) - lbeta) * h / a
end

# ============================================================================
# MLE Parameter Estimation
# ============================================================================

"""
    mle_normal(data::Vector{Float64}) -> Tuple{Float64, Float64}

Maximum likelihood estimation for Normal distribution.

# Returns
- `μ̂`: MLE of mean
- `σ̂`: MLE of standard deviation

# Example
```julia
data = rand(Normal(5, 2), 1000)
mu_hat, sigma_hat = mle_normal(data)
```
"""
function mle_normal(data::Vector{Float64})::Tuple{Float64,Float64}
    n = length(data)
    μ̂ = mean(data)
    σ̂ = sqrt(sum((data .- μ̂).^2) / n)
    return μ̂, σ̂
end

"""
    mle_exponential(data::Vector{Float64}) -> Float64

MLE for Exponential distribution rate parameter.
"""
function mle_exponential(data::Vector{Float64})::Float64
    return 1.0 / mean(data)
end

"""
    mle_gamma(data::Vector{Float64}) -> Tuple{Float64, Float64}

MLE for Gamma distribution using method of moments approximation.
"""
function mle_gamma(data::Vector{Float64})::Tuple{Float64,Float64}
    n = length(data)
    x̄ = mean(data)
    s2 = var(data)
    
    # Method of moments
    α̂ = x̄^2 / s2
    β̂ = x̄ / s2
    
    return α̂, β̂
end

"""
    mle_beta(data::Vector{Float64}) -> Tuple{Float64, Float64}

MLE for Beta distribution using method of moments approximation.
"""
function mle_beta(data::Vector{Float64})::Tuple{Float64,Float64}
    x̄ = mean(data)
    s2 = var(data)
    
    # Method of moments
    t = x̄ * (1 - x̄) / s2 - 1
    α̂ = x̄ * t
    β̂ = (1 - x̄) * t
    
    return max(α̂, 0.01), max(β̂, 0.01)
end

"""
    mle_poisson(data::Vector{Int}) -> Float64

MLE for Poisson distribution (sample mean).
"""
function mle_poisson(data::Vector{Int})::Float64
    return mean(Float64.(data))
end

"""
    mle_binomial(data::Vector{Int}, n::Int) -> Float64

MLE for Binomial distribution success probability.
"""
function mle_binomial(data::Vector{Int}, n::Int)::Float64
    return mean(Float64.(data)) / n
end

# ============================================================================
# Hypothesis Testing
# ============================================================================

"""
    kolmogorov_smirnov(data::Vector{Float64}, d::Distribution) -> Tuple{Float64, Float64}

Kolmogorov-Smirnov goodness of fit test.

# Arguments
- `data`: Sample data
- `d`: Theoretical distribution

# Returns
- `statistic`: KS test statistic
- `p_value`: Approximate p-value

# Example
```julia
data = rand(Normal(0, 1), 100)
stat, p = kolmogorov_smirnov(data, Normal(0, 1))
if p < 0.05
    println("Reject null hypothesis")
end
```
"""
function kolmogorov_smirnov(data::Vector{Float64}, d::Distribution)::Tuple{Float64,Float64}
    n = length(data)
    sorted = sort(data)
    
    # Compute supremum of |F_n(x) - F(x)|
    D = 0.0
    for i in 1:n
        # Two-sided statistic
        F_emp = i / n
        F_theor = cdf(d, sorted[i])
        D = max(D, abs(F_emp - F_theor), abs((i - 1) / n - F_theor))
    end
    
    # Approximate p-value using asymptotic distribution
    # √n * D converges to Kolmogorov distribution
    z = sqrt(n) * D
    
    # Approximation for large n
    p_value = 2 * exp(-2 * z^2)  # Conservative approximation
    
    return D, max(p_value, 0.0)
end

"""
    chi_square_test(observed::Vector{Int}, expected::Vector{Float64}) -> Tuple{Float64, Float64}

Chi-square goodness of fit test.

# Arguments
- `observed`: Observed frequencies
- `expected`: Expected frequencies

# Returns
- `statistic`: Chi-square test statistic
- `p_value`: p-value
"""
function chi_square_test(observed::Vector{Int}, expected::Vector{Float64})::Tuple{Float64,Float64}
    k = length(observed)
    
    # Combine bins with expected < 5
    obs = copy(observed)
    exp = copy(expected)
    for i in 1:k
        if exp[i] < 5 && i < k
            obs[i+1] += obs[i]
            exp[i+1] += exp[i]
            obs[i] = 0
            exp[i] = 0
        end
    end
    
    # Filter out zero bins
    obs = obs[exp .> 0]
    exp = exp[exp .> 0]
    
    # Chi-square statistic
    stat = sum((obs - exp).^2 ./ exp)
    
    # Degrees of freedom
    df = length(obs) - 1
    
    # p-value from chi-square distribution
    p_value = 1 - cdf(ChiSquare(df), stat)
    
    return stat, p_value
end

"""
    t_test(data::Vector{Float64}, μ0::Float64=0.0) -> Tuple{Float64, Float64}

One-sample t-test for population mean.

# Arguments
- `data`: Sample data
- `μ0`: Hypothesized population mean

# Returns
- `t_stat`: t-test statistic
- `p_value`: Two-tailed p-value
"""
function t_test(data::Vector{Float64}, μ0::Float64=0.0)::Tuple{Float64,Float64}
    n = length(data)
    x̄ = mean(data)
    s = std(data)
    
    t_stat = (x̄ - μ0) / (s / sqrt(n))
    
    # p-value from t distribution with n-1 df
    t_dist = TDist(n - 1)
    p_value = 2 * (1 - cdf(t_dist, abs(t_stat)))
    
    return t_stat, p_value
end

"""
    z_test(data::Vector{Float64}, μ0::Float64, σ::Float64) -> Tuple{Float64, Float64}

One-sample z-test for population mean (known variance).

# Arguments
- `data`: Sample data
- `μ0`: Hypothesized population mean
- `σ`: Known population standard deviation
"""
function z_test(data::Vector{Float64}, μ0::Float64, σ::Float64)::Tuple{Float64,Float64}
    n = length(data)
    x̄ = mean(data)
    
    z_stat = (x̄ - μ0) / (σ / sqrt(n))
    p_value = 2 * (1 - cdf(Normal(0, 1), abs(z_stat)))
    
    return z_stat, p_value
end

"""
    anova(groups::Vector{Vector{Float64}}) -> Tuple{Float64, Float64}

One-way ANOVA test.

# Arguments
- `groups`: Vector of sample groups

# Returns
- `F_stat`: F-test statistic
- `p_value`: p-value
"""
function anova(groups::Vector{Vector{Float64}})::Tuple{Float64,Float64}
    k = length(groups)
    all_data = vcat(groups...)
    N = length(all_data)
    
    # Grand mean
    grand_mean = mean(all_data)
    
    # Between-group sum of squares
    SSB = 0.0
    for g in groups
        SSB += length(g) * (mean(g) - grand_mean)^2
    end
    
    # Within-group sum of squares
    SSW = 0.0
    for g in groups
        for x in g
            SSW += (x - mean(g))^2
        end
    end
    
    # Degrees of freedom
    dfB = k - 1
    dfW = N - k
    
    # Mean squares
    MSB = SSB / dfB
    MSW = SSW / dfW
    
    # F statistic
    F_stat = MSB / MSW
    
    # p-value
    p_value = 1 - cdf(FDist(dfB, dfW), F_stat)
    
    return F_stat, p_value
end

# ============================================================================
# Confidence Intervals
# ============================================================================

"""
    ci_mean(data::Vector{Float64}, confidence::Float64=0.95) -> Tuple{Float64, Float64}

Confidence interval for mean using t-distribution.

# Example
```julia
ci = ci_mean(data, 0.95)  # 95% CI
```
"""
function ci_mean(data::Vector{Float64}, confidence::Float64=0.95)::Tuple{Float64,Float64}
    n = length(data)
    x̄ = mean(data)
    s = std(data)
    α = 1 - confidence
    
    t_crit = quantile(TDist(n - 1), 1 - α / 2)
    margin = t_crit * s / sqrt(n)
    
    return x̄ - margin, x̄ + margin
end

"""
    ci_variance(data::Vector{Float64}, confidence::Float64=0.95) -> Tuple{Float64, Float64}

Confidence interval for variance.
"""
function ci_variance(data::Vector{Float64}, confidence::Float64=0.95)::Tuple{Float64,Float64}
    n = length(data)
    s2 = var(data)
    α = 1 - confidence
    
    chi_lower = quantile(ChiSquare(n - 1), α / 2)
    chi_upper = quantile(ChiSquare(n - 1), 1 - α / 2)
    
    return (n - 1) * s2 / chi_upper, (n - 1) * s2 / chi_lower
end

"""
    ci_proportion(x::Int, n::Int, confidence::Float64=0.95) -> Tuple{Float64, Float64}

Confidence interval for proportion using Wilson score method.

# Arguments
- `x`: Number of successes
- `n`: Total trials
- `confidence`: Confidence level
"""
function ci_proportion(x::Int, n::Int, confidence::Float64=0.95)::Tuple{Float64,Float64}
    p̂ = x / n
    z = quantile(Normal(0, 1), 1 - (1 - confidence) / 2)
    
    denominator = 1 + z^2 / n
    center = (p̂ + z^2 / (2n)) / denominator
    spread = z * sqrt(p̂ * (1 - p̂) / n + z^2 / (4n^2)) / denominator
    
    return center - spread, center + spread
end

function confidence_interval(data::Vector{Float64}, confidence::Float64=0.95)
    return ci_mean(data, confidence)
end

# ============================================================================
# Bootstrap
# ============================================================================

"""
    bootstrap(data::Vector{Float64}, statistic::Function, B::Int=1000) -> Vector{Float64}

Bootstrap resampling.

# Arguments
- `data`: Original sample
- `statistic`: Function computing statistic (takes vector and returns scalar)
- `B`: Number of bootstrap samples

# Returns
- Vector of bootstrap statistics

# Example
```julia
# Bootstrap standard error of median
data = rand(Normal(0, 1), 100)
boot_stats = bootstrap(data, median, 1000)
std(boot_stats)  # Bootstrap SE
```
"""
function bootstrap(data::Vector{Float64}, statistic::Function, B::Int=1000)::Vector{Float64}
    n = length(data)
    results = zeros(Float64, B)
    
    for b in 1:B
        # Sample with replacement
        indices = rand(1:n, n)
        boot_sample = data[indices]
        results[b] = statistic(boot_sample)
    end
    
    return results
end

"""
    bootstrap_ci(data::Vector{Float64}, statistic::Function; 
                 confidence::Float64=0.95, 
                 B::Int=1000,
                 method::Symbol=:percentile) -> Tuple{Float64, Float64}

Bootstrap confidence interval.

# Arguments
- `method`: `:percentile` (basic percentile) or `:bca` (bias-corrected accelerated)
"""
function bootstrap_ci(data::Vector{Float64}, statistic::Function;
                     confidence::Float64=0.95, 
                     B::Int=1000,
                     method::Symbol=:percentile)::Tuple{Float64,Float64}
    boot_stats = bootstrap(data, statistic, B)
    
    α = 1 - confidence
    lo_idx = Int(ceil(B * α / 2))
    hi_idx = Int(floor(B * (1 - α / 2)))
    
    sorted_stats = sort(boot_stats)
    
    if method == :percentile
        return sorted_stats[lo_idx], sorted_stats[hi_idx]
    else
        # BCA adjustment
        θ̂ = statistic(data)
        z0 = quantile(Normal(0, 1), sum(boot_stats .< θ̂) / B)
        α_lo = quantile(Normal(0, 1), α / 2)
        α_hi = quantile(Normal(0, 1), 1 - α / 2)
        
        # Accelerated factor (using jackknife)
        jackknife_stats = zeros(Float64, length(data))
        for i in 1:length(data)
            jack_sample = vcat(data[1:i-1], data[i+1:end])
            jackknife_stats[i] = statistic(jack_sample)
        end
        jack_mean = mean(jackknife_stats)
        a = sum((jack_mean - jackknife_stats).^3) / 
            (6 * sum((jack_mean - jackknife_stats).^2)^1.5)
        
        α1_lo = Normal(z0 + (z0 + α_lo) / (1 - a * (z0 + α_lo)), 1)
        α1_hi = Normal(z0 + (z0 + α_hi) / (1 - a * (z0 + α_hi)), 1)
        
        lo_idx = max(1, Int(round(B * cdf(Normal(0, 1), quantile(α1_lo, α)))))
        hi_idx = min(B, Int(round(B * cdf(Normal(0, 1), quantile(α1_hi, 1 - α)))))
        
        return sorted_stats[lo_idx], sorted_stats[hi_idx]
    end
end

# ============================================================================
# Statistical Moments
# ============================================================================

"""
    moments(data::Vector{Float64}) -> Tuple{Float64, Float64, Float64, Float64}

Compute first four moments.

# Returns
- `mean, variance, skewness, kurtosis`
"""
function moments(data::Vector{Float64})::Tuple{Float64,Float64,Float64,Float64}
    n = length(data)
    m = mean(data)
    s2 = var(data)
    s = sqrt(s2)
    
    # Skewness
    m3 = sum((data .- m).^3) / n
    skew = m3 / s^3
    
    # Kurtosis (excess)
    m4 = sum((data .- m).^4) / n
    kurt = m4 / s^4 - 3
    
    return m, s2, skew, kurt
end

function skewness(data::Vector{Float64})::Float64
    return moments(data)[3]
end

function kurtosis(data::Vector{Float64})::Float64
    return moments(data)[4]
end

# ============================================================================
# Sampling
# ============================================================================

"""
    sample(d::Distribution, n::Int) -> Vector{Float64}

Generate n random samples from distribution.

# Example
```julia
samples = sample(Normal(0, 1), 1000)
samples = sample(Poisson(5), 100)
```
"""
function sample(d::Normal, n::Int)::Vector{Float64}
    return d.μ .+ d.σ .* randn(n)
end

function sample(d::Uniform, n::Int)::Vector{Float64}
    return d.a .+ (d.b - d.a) .* rand(n)
end

function sample(d::Exponential, n::Int)::Vector{Float64}
    return -log.(rand(n)) ./ d.λ
end

function sample(d::Gamma, n::Int)::Vector{Float64}
    # Using Marsaglia and Tsang's method for shape > 1
    if d.α >= 1
        return _sample_gamma_shape1(d.α, d.β, n)
    else
        # Use alpha + 1 for shape, then scale
        samples = _sample_gamma_shape1(d.α + 1, d.β, n)
        u = rand(n)
        return samples .* u.^(1 / d.α)
    end
end

function _sample_gamma_shape1(α::Float64, β::Float64, n::Int)::Vector{Float64}
    samples = zeros(n)
    d = α - 1/3
    c = 1 / sqrt(9 * d)
    
    for i in 1:n
        while true
            x = randn()
            v = 1 + c * x
            if v > 0
                v = v^3
                u = rand()
                if u < 1 - 0.0331 * (x^2 + 1) * (x^2 + 1)
                    samples[i] = d * v / β
                    break
                elseif log(u) < 0.5 * x^2 + d * (1 - v + log(v))
                    samples[i] = d * v / β
                    break
                end
            end
        end
    end
    
    return samples
end

function sample(d::Beta, n::Int)::Vector{Float64}
    # Sample from gamma distributions
    x = sample(Gamma(d.α, 1.0), n)
    y = sample(Gamma(d.β, 1.0), n)
    return x ./ (x .+ y)
end

function sample(d::ChiSquare, n::Int)::Vector{Float64}
    return sample(Gamma(d.k / 2, 0.5), n)
end

function sample(d::TDist, n::Int)::Vector{Float64}
    # Using relationship: T = Z / sqrt(V/ν) where Z ~ N(0,1), V ~ χ²(ν)
    Z = randn(n)
    V = sample(ChiSquare(Int(d.ν)), n)
    return Z ./ sqrt.(V / d.ν)
end

function sample(d::Poisson, n::Int)::Vector{Int}
    samples = zeros(Int, n)
    for i in 1:n
        # Inversion method
        p = rand()
        cum_p = 0.0
        k = 0
        while true
            cum_p += pdf(d, k)
            if cum_p >= p
                samples[i] = k
                break
            end
            k += 1
        end
    end
    return samples
end

function sample(d::Binomial, n::Int)::Vector{Int}
    return Int.(floor.(sample(Gamma(d.n + 1, 1.0), n) .* d.p))
end

function sample(d::Bernoulli, n::Int)::Vector{Int}
    return Int.(rand(n) .< d.p)
end

function sample(d::LogNormal, n::Int)::Vector{Float64}
    return exp.(sample(Normal(d.μ, d.σ), n))
end

function sample(d::Weibull, n::Int)::Vector{Float64}
    u = rand(n)
    return d.λ * (-log.(u)).^(1 / d.k)
end

function sample(d::Cauchy, n::Int)::Vector{Float64}
    return d.x0 .+ d.γ .* tan.(π .* (rand(n) .- 0.5))
end

function sample(d::Laplace, n::Int)::Vector{Float64}
    u = rand(n)
    return d.μ .+ d.b .* sign.(u .- 0.5) .* log.(2 .* abs.(u .- 0.5))
end

# ============================================================================
# Unit Tests
# ============================================================================

function _test_distributions()
    println("Running Distributions module tests...")
    
    # Test Normal
    d = Normal(0, 1)
    @assert abs(pdf(d, 0) - 0.3989422804) < 1e-6
    @assert abs(cdf(d, 0) - 0.5) < 1e-6
    @assert abs(quantile(d, 0.975) - 1.95996) < 0.01
    println("✓ Normal distribution")
    
    # Test Uniform
    d = Uniform(0, 1)
    @assert abs(pdf(d, 0.5) - 1.0) < 1e-6
    @assert abs(quantile(d, 0.5) - 0.5) < 1e-6
    println("✓ Uniform distribution")
    
    # Test Exponential
    d = Exponential(2.0)
    @assert abs(cdf(d, 1) - (1 - exp(-2))) < 1e-6
    println("✓ Exponential distribution")
    
    # Test Gamma
    d = Gamma(2.0, 1.0)
    @assert pdf(d, 1.0) > 0
    println("✓ Gamma distribution")
    
    # Test Beta
    d = Beta(2.0, 3.0)
    @assert pdf(d, 0.5) > 0
    println("✓ Beta distribution")
    
    # Test Poisson
    d = Poisson(5.0)
    @assert pdf(d, 3) > 0
    @assert cdf(d, 5) > 0
    println("✓ Poisson distribution")
    
    # Test sampling
    samples = sample(Normal(0, 1), 1000)
    @assert abs(mean(samples)) < 0.1
    @assert abs(std(samples) - 1) < 0.2
    println("✓ Sampling")
    
    # Test MLE
    data = rand(Normal(5, 2), 1000)
    mu_hat, sigma_hat = mle_normal(data)
    @assert abs(mu_hat - 5) < 0.2
    @assert abs(sigma_hat - 2) < 0.2
    println("✓ MLE")
    
    # Test confidence interval
    ci = ci_mean(data, 0.95)
    @assert ci[1] < 5 < ci[2]
    println("✓ Confidence interval")
    
    # Test bootstrap
    boot_stats = bootstrap(data, mean, 100)
    @assert length(boot_stats) == 100
    println("✓ Bootstrap")
    
    # Test t-test
    t_stat, p_val = t_test(rand(Normal(5, 1), 30), 5.0)
    @assert abs(t_stat) < 2
    println("✓ t-test")
    
    # Test KS test
    stat, p = kolmogorov_smirnov(data, Normal(5, 2))
    @assert stat >= 0
    println("✓ Kolmogorov-Smirnov test")
    
    println("All Distributions tests passed!")
end

end # module Distributions
