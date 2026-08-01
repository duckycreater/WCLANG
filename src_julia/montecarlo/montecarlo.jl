"""
    MonteCarlo.jl - Monte Carlo Methods Module

This module provides comprehensive Monte Carlo simulation capabilities including:
- Monte Carlo integration (crude, importance sampling, stratified)
- Option pricing (Black-Scholes, Monte Carlo paths)
- Random walk simulation
- Markov Chain simulation
- Metropolis-Hastings MCMC sampler
- Gibbs sampler

# Examples

```julia
using WClangScientific.MonteCarlo

# Monte Carlo integration
f(x) = exp(-x^2)
integral, error = mc_integrate(f, 0, 1, n=10000)

# Black-Scholes option pricing
call_price = black_scholes(S=100, K=100, T=1, r=0.05, sigma=0.2)

# MCMC sampling
samples = metropolis_hastings(target_dist, proposal_sd=0.5, n_samples=10000)
```

# References

- Glasserman, P. (2003). Monte Carlo Methods in Financial Engineering
- Robert, C. P., & Casella, G. (2004). Monte Carlo Statistical Methods
- Kroese, D. P., et al. (2013). Statistical Modeling and Computation
"""
module MonteCarlo

using Statistics: mean, std, var
using Random: Random

export
    # Integration
    mc_integrate, mc_integrate_importance, mc_integrate_stratified,
    
    # Option pricing
    black_scholes, monte_carlo_option, asian_option,
    
    # Random walks
    random_walk_1d, random_walk_2d, brownian_motion,
    
    # Markov chains
    markov_chain, stationary_distribution,
    
    # MCMC
    metropolis_hastings, gibbs_sampler, hamiltonian_mc,
    
    # Utilities
    antithetic_variates, control_variates, variance_reduction

# ============================================================================
# Type Definitions
# ============================================================================

"""
    MCResult

Result of Monte Carlo estimation.

# Fields
- `estimate::Float64`: Monte Carlo estimate
- `std_error::Float64`: Standard error
- `confidence_interval::Tuple{Float64, Float64}`: 95% CI
- `variance::Float64`: Estimated variance
- `n_samples::Int`: Number of samples used
"""
struct MCResult
    estimate::Float64
    std_error::Float64
    confidence_interval::Tuple{Float64,Float64}
    variance::Float64
    n_samples::Int
end

"""
    OptionPriceResult

Result of option pricing.

# Fields
- `price::Float64`: Option price
- `std_error::Float64`: Monte Carlo standard error
- `delta::Float64`: Option delta (if applicable)
- `gamma::Float64`: Option gamma (if applicable)
"""
struct OptionPriceResult
    price::Float64
    std_error::Float64
    delta::Float64
    gamma::Float64
end

"""
    MCMCSample

Result of MCMC sampling.

# Fields
- `samples::Matrix{Float64}`: Markov chain samples (n_samples × n_params)
- `accept_rate::Float64`: Acceptance rate
- `trace::Vector{Float64}`: Trace of log posterior
"""
struct MCMCSample
    samples::Matrix{Float64}
    accept_rate::Float64
    trace::Vector{Float64}
end

# ============================================================================
# Monte Carlo Integration
# ============================================================================

"""
    mc_integrate(f::Function, a::Float64, b::Float64; 
                 n::Int=10000, seed::Int=42) -> MCResult

Monte Carlo integration using crude sampling.

Estimates ∫ₐᵇ f(x) dx using uniform sampling.

# Arguments
- `f`: Function to integrate (single variable)
- `a, b`: Integration bounds
- `n::Int`: Number of samples
- `seed::Int`: Random seed for reproducibility

# Returns
- `MCResult` with estimate and error

# Example
```julia
# Estimate π
f(x) = 4 / (1 + x^2)
result = mc_integrate(f, 0, 1, n=100000)
println("π ≈ ", result.estimate)  # ≈ 3.14159
```
"""
function mc_integrate(f::Function, a::Float64, b::Float64;
                      n::Int=10000, seed::Int=42)::MCResult
    
    Random.seed!(seed)
    
    # Generate uniform samples
    x = a .+ (b - a) .* rand(n)
    
    # Evaluate function
    fx = f.(x)
    
    # Monte Carlo estimate
    I_hat = (b - a) * mean(fx)
    
    # Variance estimation
    var_hat = (b - a)^2 * var(fx) / n
    
    # Standard error
    se = sqrt(var_hat)
    
    # Confidence interval
    ci_lo = I_hat - 1.96 * se
    ci_hi = I_hat + 1.96 * se
    
    return MCResult(I_hat, se, (ci_lo, ci_hi), var_hat, n)
end

"""
    mc_integrate_importance(f::Function, g::Function, sampler::Function;
                           norm_const::Float64=1.0, n::Int=10000, seed::Int=42) -> MCResult

Monte Carlo integration using importance sampling.

# Arguments
- `f`: Function to integrate
- `g`: Importance sampling distribution (unnormalized)
- `sampler`: Function to sample from g's distribution
- `norm_const`: Normalizing constant of g
- `n`: Number of samples

# Example
```julia
# Estimate E[exp(-X²)] for X ~ N(0,1)
f(x) = exp(-x^2)
g(x) = exp(-0.5 * x^2)
sampler() = randn()
result = mc_integrate_importance(f, g, sampler)
```
"""
function mc_integrate_importance(f::Function, g::Function, sampler::Function;
                                  norm_const::Float64=1.0, 
                                  n::Int=10000, 
                                  seed::Int=42)::MCResult
    
    Random.seed!(seed)
    
    samples = sampler.(1:n)
    weights = f.(samples) ./ g.(samples)
    
    # Normalize weights
    Z = norm_const
    I_hat = mean(weights) * Z
    
    # Variance estimation
    var_hat = var(weights) * Z^2 / n
    se = sqrt(var_hat)
    
    ci_lo = I_hat - 1.96 * se
    ci_hi = I_hat + 1.96 * se
    
    return MCResult(I_hat, se, (ci_lo, ci_hi), var_hat, n)
end

"""
    mc_integrate_stratified(f::Function, a::Float64, b::Float64;
                           n_strata::Int=10, n_per_stratum::Int=1000,
                           seed::Int=42) -> MCResult

Stratified sampling for Monte Carlo integration.

Reduces variance by dividing integration region into strata.

# Example
```julia
result = mc_integrate_stratified(x -> exp(-x^2), 0, 1, n_strata=20)
```
"""
function mc_integrate_stratified(f::Function, a::Float64, b::Float64;
                                  n_strata::Int=10, 
                                  n_per_stratum::Int=1000,
                                  seed::Int=42)::MCResult
    
    Random.seed!(seed)
    
    total_n = n_strata * n_per_stratum
    stratum_width = (b - a) / n_strata
    
    # Initialize
    stratum_means = zeros(Float64, n_strata)
    stratum_vars = zeros(Float64, n_strata)
    
    for s in 1:n_strata
        # Stratified samples
        stratum_a = a + (s - 1) * stratum_width
        stratum_b = a + s * stratum_width
        
        x = stratum_a .+ stratum_width * rand(n_per_stratum)
        fx = f.(x)
        
        stratum_means[s] = mean(fx)
        stratum_vars[s] = var(fx) / n_per_stratum
    end
    
    # Combine estimates
    I_hat = stratum_width * sum(stratum_means)
    
    # Combined variance
    var_hat = stratum_width^2 * sum(stratum_vars)
    se = sqrt(var_hat)
    
    ci_lo = I_hat - 1.96 * se
    ci_hi = I_hat + 1.96 * se
    
    return MCResult(I_hat, se, (ci_lo, ci_hi), var_hat, total_n)
end

# ============================================================================
# Variance Reduction Techniques
# ============================================================================

"""
    antithetic_variates(f::Function, a::Float64, b::Float64; n::Int=10000) -> MCResult

Monte Carlo with antithetic variates.

Uses paired samples x and (a+b-x) to reduce variance.
"""
function antithetic_variates(f::Function, a::Float64, b::Float64; 
                            n::Int=10000, seed::Int=42)::MCResult
    
    Random.seed!(seed)
    
    # Generate half the samples
    n_pairs = n ÷ 2
    x1 = a .+ (b - a) .* rand(n_pairs)
    x2 = a .+ b .- x1  # Antithetic pair
    
    fx1 = f.(x1)
    fx2 = f.(x2)
    
    # Average pairs then average
    pair_means = (fx1 .+ fx2) ./ 2
    I_hat = (b - a) * mean(pair_means)
    
    var_hat = (b - a)^2 * var(pair_means) / n_pairs
    se = sqrt(var_hat)
    
    return MCResult(I_hat, se, (I_hat - 1.96*se, I_hat + 1.96*se), var_hat, n)
end

"""
    control_variates(f::Function, g::Function, g_integral::Float64,
                    sampler::Function; n::Int=10000) -> MCResult

Monte Carlo with control variates.

Uses known integral of g to reduce variance in estimating integral of f.
"""
function control_variates(f::Function, g::Function, g_integral::Float64,
                          sampler::Function; n::Int=10000)::MCResult
    
    samples = sampler(n)
    fx = f.(samples)
    gx = g.(samples)
    
    # Estimate correlation
    cov_fg = cov(fx, gx)
    var_g = var(gx)
    
    # Optimal coefficient
    c = cov_fg / var_g
    
    # Control variate estimator
    I_hat = mean(fx) - c * (mean(gx) - g_integral)
    
    # Variance reduction
    var_hat = var(fx - c * gx) / n
    se = sqrt(var_hat)
    
    return MCResult(I_hat, se, (I_hat - 1.96*se, I_hat + 1.96*se), var_hat, n)
end

function variance_reduction(f::Function, a::Float64, b::Float64; 
                            method::Symbol=:antithetic, n::Int=10000)
    if method == :antithetic
        return antithetic_variates(f, a, b; n=n)
    else
        return mc_integrate(f, a, b; n=n)
    end
end

# ============================================================================
# Random Walk and Brownian Motion
# ============================================================================

"""
    random_walk_1d(n::Int; start::Float64=0.0, step_dist::Function=randn) -> Vector{Float64}

Simulate 1D random walk.

# Arguments
- `n`: Number of steps
- `start`: Starting position
- `step_dist`: Distribution of step sizes (default: N(0,1))

# Returns
- Vector of positions over time

# Example
```julia
walk = random_walk_1d(1000)
plot(walk)
```
"""
function random_walk_1d(n::Int; start::Float64=0.0, 
                        step_dist::Function=randn)::Vector{Float64}
    steps = step_dist(n)
    path = zeros(n + 1)
    path[1] = start
    
    for i in 2:n+1
        path[i] = path[i-1] + steps[i-1]
    end
    
    return path
end

"""
    random_walk_2d(n::Int; start::Tuple{Float64,Float64}=(0.0, 0.0)) -> Tuple{Vector{Float64}, Vector{Float64}}

Simulate 2D random walk.
"""
function random_walk_2d(n::Int; 
                        start::Tuple{Float64,Float64}=(0.0, 0.0))::Tuple{Vector{Float64},Vector{Float64}}
    x_steps = randn(n)
    y_steps = randn(n)
    
    x_path = zeros(n + 1)
    y_path = zeros(n + 1)
    x_path[1], y_path[1] = start
    
    for i in 2:n+1
        x_path[i] = x_path[i-1] + x_steps[i-1]
        y_path[i] = y_path[i-1] + y_steps[i-1]
    end
    
    return x_path, y_path
end

"""
    brownian_motion(n::Int, T::Float64; start::Float64=0.0) -> Tuple{Vector{Float64}, Vector{Float64}}

Simulate Brownian motion (Wiener process).

# Arguments
- `n`: Number of time steps
- `T`: Total time
- `start`: Starting value

# Returns
- `(t, W)`: Time points and Brownian motion values

# Example
```julia
t, W = brownian_motion(1000, 1.0)
plot(t, W)
```
"""
function brownian_motion(n::Int, T::Float64; 
                        start::Float64=0.0)::Tuple{Vector{Float64},Vector{Float64}}
    dt = T / n
    sqrt_dt = sqrt(dt)
    
    time = range(0, T, length=n+1)
    increments = sqrt_dt * randn(n)
    
    W = zeros(n + 1)
    W[1] = start
    
    for i in 2:n+1
        W[i] = W[i-1] + increments[i-1]
    end
    
    return collect(time), W
end

"""
    geometric_brownian_motion(S0::Float64, mu::Float64, sigma::Float64,
                             n::Int, T::Float64) -> Tuple{Vector{Float64}, Vector{Float64}}

Simulate geometric Brownian motion (for stock prices).

dS = μS dt + σS dW
"""
function geometric_brownian_motion(S0::Float64, mu::Float64, sigma::Float64,
                                   n::Int, T::Float64;
                                   seed::Int=42)::Tuple{Vector{Float64},Vector{Float64}}
    Random.seed!(seed)
    
    dt = T / n
    sqrt_dt = sqrt(dt)
    
    time = range(0, T, length=n+1)
    dW = sqrt_dt * randn(n)
    
    S = zeros(n + 1)
    S[1] = S0
    
    for i in 2:n+1
        S[i] = S[i-1] * exp((mu - 0.5 * sigma^2) * dt + sigma * dW[i-1])
    end
    
    return collect(time), S
end

# ============================================================================
# Markov Chain
# ============================================================================

"""
    markov_chain(P::Matrix{Float64}, n::Int; start::Int=1, seed::Int=42) -> Vector{Int}

Simulate discrete-time Markov chain.

# Arguments
- `P`: Transition matrix (rows sum to 1)
- `n`: Number of steps
- `start`: Initial state (1-indexed)

# Returns
- Vector of states over time

# Example
```julia
# Weather model: sunny (1), rainy (2)
P = [0.9 0.1; 0.3 0.7]  # P[i,j] = P(j|i)
states = markov_chain(P, 1000)
```
"""
function markov_chain(P::Matrix{Float64}, n::Int; 
                      start::Int=1, seed::Int=42)::Vector{Int}
    Random.seed!(seed)
    
    k = size(P, 1)
    states = zeros(Int, n + 1)
    states[1] = start
    
    for t in 2:n+1
        # Sample next state based on current state
        cum_probs = cumsum(P[states[t-1], :])
        r = rand()
        states[t] = findfirst(cum_probs .>= r)
    end
    
    return states
end

"""
    stationary_distribution(P::Matrix{Float64}) -> Vector{Float64}

Compute stationary distribution of Markov chain.

Solves πP = π, Σπ = 1.
"""
function stationary_distribution(P::Matrix{Float64})::Vector{Float64}
    n = size(P, 1)
    
    # Solve (P' - I)'π = 0 with constraint Σπ = 1
    A = P' - I
    A = vcat(A, ones(1, n))
    b = zeros(n)
    b = vcat(b, [1.0])
    
    # Use iterative method (power iteration on transpose)
    pi = ones(n) / n
    for _ in 1:1000
        pi_new = P' * pi
        pi_new ./= sum(pi_new)
        if maximum(abs.(pi_new - pi)) < 1e-10
            break
        end
        pi = pi_new
    end
    
    return pi
end

# ============================================================================
# Option Pricing
# ============================================================================

"""
    black_scholes(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                 r::Float64=0.05, sigma::Float64=0.2,
                 option_type::Symbol=:call) -> Float64

Black-Scholes analytical option pricing formula.

# Arguments
- `S`: Current stock price
- `K`: Strike price
- `T`: Time to maturity (years)
- `r`: Risk-free rate (annual)
- `sigma`: Volatility (annual)
- `option_type`: `:call` or `:put`

# Returns
- Option price

# Example
```julia
call_price = black_scholes(S=100, K=100, T=1, r=0.05, sigma=0.2)
put_price = black_scholes(S=100, K=100, T=1, r=0.05, sigma=0.2, option_type=:put)
```
"""
function black_scholes(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                       r::Float64=0.05, sigma::Float64=0.2,
                       option_type::Symbol=:call)::Float64
    
    d1 = (log(S / K) + (r + 0.5 * sigma^2) * T) / (sigma * sqrt(T))
    d2 = d1 - sigma * sqrt(T)
    
    if option_type == :call
        price = S * _norm_cdf(d1) - K * exp(-r * T) * _norm_cdf(d2)
    else
        price = K * exp(-r * T) * _norm_cdf(-d2) - S * _norm_cdf(-d1)
    end
    
    return price
end

function _norm_cdf(x::Float64)::Float64
    # Approximation of standard normal CDF
    if x < 0
        return 1 - _norm_cdf(-x)
    end
    
    a1 = 0.254829592
    a2 = -0.284496736
    a3 = 1.421413741
    a4 = -1.453152027
    a5 = 1.061405429
    p = 0.3275911
    
    sign_x = 1.0
    x = abs(x)
    
    t = 1.0 / (1.0 + p * x)
    y = 1.0 - (((((a5 * t + a4) * t) + a3) * t + a2) * t + a1) * t * exp(-x * x / 2)
    
    return y
end

function _norm_pdf(x::Float64)::Float64
    return exp(-0.5 * x^2) / sqrt(2 * π)
end

"""
    black_scholes_greeks(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                        r::Float64=0.05, sigma::Float64=0.2,
                        option_type::Symbol=:call) -> NamedTuple

Compute Black-Scholes option Greeks.

# Returns
- NamedTuple with (price, delta, gamma, theta, vega, rho)
"""
function black_scholes_greeks(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                              r::Float64=0.05, sigma::Float64=0.2,
                              option_type::Symbol=:call)
    
    d1 = (log(S / K) + (r + 0.5 * sigma^2) * T) / (sigma * sqrt(T))
    d2 = d1 - sigma * sqrt(T)
    
    if option_type == :call
        price = S * _norm_cdf(d1) - K * exp(-r * T) * _norm_cdf(d2)
        delta = _norm_cdf(d1)
        rho = K * T * exp(-r * T) * _norm_cdf(d2) / 100
    else
        price = K * exp(-r * T) * _norm_cdf(-d2) - S * _norm_cdf(-d1)
        delta = _norm_cdf(d1) - 1
        rho = -K * T * exp(-r * T) * _norm_cdf(-d2) / 100
    end
    
    gamma = _norm_pdf(d1) / (S * sigma * sqrt(T))
    vega = S * _norm_pdf(d1) * sqrt(T) / 100
    theta = (-S * _norm_pdf(d1) * sigma / (2 * sqrt(T)) - 
             r * K * exp(-r * T) * _norm_cdf(option_type == :call ? d2 : -d2)) / 365
    
    return (price=price, delta=delta, gamma=gamma, theta=theta, vega=vega, rho=rho)
end

"""
    monte_carlo_option(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                       r::Float64=0.05, sigma::Float64=0.2,
                       n_paths::Int=100000, n_steps::Int=252,
                       option_type::Symbol=:call) -> OptionPriceResult

Monte Carlo option pricing using geometric Brownian motion.

# Arguments
- `n_paths`: Number of simulation paths
- `n_steps`: Number of time steps per path

# Example
```julia
result = monte_carlo_option(S=100, K=100, T=1, r=0.05, sigma=0.2)
println("Price: \$(result.price), SE: \$(result.std_error)")
```
"""
function monte_carlo_option(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                            r::Float64=0.05, sigma::Float64=0.2,
                            n_paths::Int=100000, n_steps::Int=252,
                            option_type::Symbol=:call,
                            seed::Int=42,
                            antithetic::Bool=true)::OptionPriceResult
    
    Random.seed!(seed)
    
    dt = T / n_steps
    sqrt_dt = sqrt(dt)
    drift = (r - 0.5 * sigma^2) * dt
    vol = sigma * sqrt_dt
    
    # Generate random paths
    if antithetic
        n_half = n_paths ÷ 2
        Z = randn(n_steps, n_half)
        Z = hcat(Z, -Z)  # Antithetic pairs
    else
        Z = randn(n_steps, n_paths)
    end
    
    # Compute log returns
    log_returns = drift .+ vol .* Z
    
    # Cumulative sum to get log stock prices
    log_S = cumsum(log_returns, dims=1)
    
    # Add initial log price
    log_S = vcat(zeros(1, size(log_S, 2)), log_S)
    
    # Stock prices
    S_paths = S * exp.(log_S)
    
    # Payoff at maturity
    if option_type == :call
        payoffs = max.(S_paths[end, :] .- K, 0.0)
    else
        payoffs = max.(K .- S_paths[end, :], 0.0)
    end
    
    # Discount
    discount = exp(-r * T)
    discounted_payoffs = discount .* payoffs
    
    # Statistics
    price = mean(discounted_payoffs)
    std_error = std(discounted_payoffs) / sqrt(n_paths)
    
    # Greeks via pathwise method
    # Delta approximation using finite differences
    eps = 0.01 * S
    delta = (mean(max.(S_paths[end, :] .+ eps .- K, 0.0)) - 
             mean(max.(S_paths[end, :] .- eps .- K, 0.0))) * discount / (2 * eps)
    
    # Gamma
    gamma = (mean(max.(S_paths[end, :] .+ eps .- K, 0.0)) - 
             2 * mean(max.(S_paths[end, :] .- K, 0.0)) +
             mean(max.(S_paths[end, :] .- eps .- K, 0.0))) * discount / eps^2
    
    return OptionPriceResult(price, std_error, delta, gamma)
end

"""
    asian_option(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                 r::Float64=0.05, sigma::Float64=0.2,
                 n_paths::Int=100000, n_steps::Int=252,
                 option_type::Symbol=:call,
                 average_type::Symbol=:arithmetic) -> OptionPriceResult

Asian option pricing using Monte Carlo.

Average can be arithmetic or geometric.
"""
function asian_option(; S::Float64=100.0, K::Float64=100.0, T::Float64=1.0,
                      r::Float64=0.05, sigma::Float64=0.2,
                      n_paths::Int=100000, n_steps::Int=252,
                      option_type::Symbol=:call,
                      average_type::Symbol=:arithmetic,
                      seed::Int=42)::OptionPriceResult
    
    Random.seed!(seed)
    
    dt = T / n_steps
    sqrt_dt = sqrt(dt)
    drift = (r - 0.5 * sigma^2) * dt
    vol = sigma * sqrt_dt
    
    # Generate paths
    Z = randn(n_steps, n_paths)
    log_returns = drift .+ vol .* Z
    
    # Stock prices
    log_S = cumsum(log_returns, dims=1)
    S_paths = S * exp.(log_S)
    
    # Add initial price
    S_paths = vcat(fill(S, 1, n_paths), S_paths)
    
    # Compute average
    if average_type == :arithmetic
        S_avg = mean(S_paths, dims=1)[:]
    else
        S_avg = exp.(mean(log_S, dims=1)[:])
    end
    
    # Payoff
    if option_type == :call
        payoffs = max.(S_avg .- K, 0.0)
    else
        payoffs = max.(K .- S_avg, 0.0)
    end
    
    # Discount
    discount = exp(-r * T)
    discounted_payoffs = discount .* payoffs
    
    price = mean(discounted_payoffs)
    std_error = std(discounted_payoffs) / sqrt(n_paths)
    
    return OptionPriceResult(price, std_error, 0.0, 0.0)
end

# ============================================================================
# MCMC Samplers
# ============================================================================

"""
    metropolis_hastings(target_logpdf::Function, proposal_sd::Float64;
                       n_samples::Int=10000, 
                       n_warmup::Int=1000,
                       initial::Vector{Float64}=[0.0],
                       seed::Int=42) -> MCMCSample

Metropolis-Hastings Markov Chain Monte Carlo sampler.

# Arguments
- `target_logpdf`: Log probability density of target distribution
- `proposal_sd`: Standard deviation of Gaussian proposal
- `n_samples`: Number of samples to draw
- `n_warmup`: Warmup/burn-in iterations
- `initial`: Initial parameter values

# Returns
- `MCMCSample` with samples and diagnostics

# Example
```julia
# Sample from N(0, 1)
target(x) = -0.5 * x^2  # Log unnormalized pdf
samples = metropolis_hastings(target, 0.5, n_samples=10000)
println("Mean: ", mean(samples.samples))
```
"""
function metropolis_hastings(target_logpdf::Function, 
                            proposal_sd::Float64;
                            n_samples::Int=10000,
                            n_warmup::Int=1000,
                            initial::Vector{Float64}=[0.0],
                            seed::Int=42)::MCMCSample
    
    Random.seed!(seed)
    
    dim = length(initial)
    samples = zeros(n_samples, dim)
    current = copy(initial)
    current_log_pdf = target_logpdf(current)
    
    n_accept = 0
    trace = zeros(n_samples + n_warmup)
    
    for iter in 1:(n_samples + n_warmup)
        # Propose
        proposed = current .+ proposal_sd .* randn(dim)
        proposed_log_pdf = target_logpdf(proposed)
        
        # Accept/reject
        log_ratio = proposed_log_pdf - current_log_pdf
        if log(rand()) < log_ratio
            current = proposed
            current_log_pdf = proposed_log_pdf
            n_accept += 1
        end
        
        trace[iter] = current_log_pdf
        
        if iter > n_warmup
            samples[iter - n_warmup, :] = current
        end
    end
    
    accept_rate = n_accept / (n_samples + n_warmup)
    
    return MCMCSample(samples, accept_rate, trace)
end

"""
    metropolis_hastings_adaptive(target_logpdf::Function;
                                n_samples::Int=10000,
                                n_warmup::Int=1000,
                                initial::Vector{Float64}=[0.0],
                                target_accept::Float64=0.234,
                                seed::Int=42) -> MCMCSample

Adaptive Metropolis-Hastings with automatic proposal tuning.

Uses the adaptation scheme from Andrieu & Thoms (2008).
"""
function metropolis_hastings_adaptive(target_logpdf::Function;
                                     n_samples::Int=10000,
                                     n_warmup::Int=1000,
                                     initial::Vector{Float64}=[0.0],
                                     target_accept::Float64=0.234,
                                     seed::Int=42)::MCMCSample
    
    Random.seed!(seed)
    
    dim = length(initial)
    samples = zeros(n_samples, dim)
    current = copy(initial)
    current_log_pdf = target_logpdf(current)
    
    # Initial proposal covariance
    Sigma = I(dim)
    proposal_sd = 1.0
    
    n_accept = 0
    trace = zeros(n_samples + n_warmup)
    
    for iter in 1:(n_samples + n_warmup)
        # Propose
        proposed = current .+ proposal_sd .* randn(dim)
        proposed_log_pdf = target_logpdf(proposed)
        
        # Accept/reject
        log_ratio = proposed_log_pdf - current_log_pdf
        if log(rand()) < log_ratio
            current = proposed
            current_log_pdf = proposed_log_pdf
            n_accept += 1
        end
        
        trace[iter] = current_log_pdf
        
        # Adaptation during warmup
        if iter <= n_warmup
            # Update proposal scaling
            accept_sofar = n_accept / iter
            log_scale = (accept_sofar - target_accept) / (iter^0.5)
            proposal_sd *= exp(log_scale)
            
            # Update covariance estimate
            if iter > 100
                # Use sample covariance from accepted samples
                accepted = trace[1:iter] .> -Inf
                if sum(accepted) > dim
                    Sigma = cov(samples[1:iter, :])
                end
            end
        end
        
        if iter > n_warmup
            samples[iter - n_warmup, :] = current
        end
    end
    
    accept_rate = n_accept / (n_samples + n_warmup)
    
    return MCMCSample(samples, accept_rate, trace)
end

"""
    gibbs_sampler(log_conditional::Function, n_params::Int;
                  n_samples::Int=10000,
                  n_warmup::Int=1000,
                  initial::Vector{Float64}=nothing,
                  seed::Int=42) -> MCMCSample

Gibbs sampler for multivariate distributions.

# Arguments
- `log_conditional`: Function(i, current_state) returning log conditional pdf of parameter i
- `n_params`: Number of parameters
- `n_samples`: Number of samples
- `n_warmup`: Warmup iterations

# Example
```julia
# Bivariate normal with correlation
log_cond(i, x) = -0.5 * (x[i]^2 - 2 * rho * x[i] * x[3-i])
samples = gibbs_sampler(log_cond, 2, n_samples=10000)
```
"""
function gibbs_sampler(log_conditional::Function, n_params::Int;
                       n_samples::Int=10000,
                       n_warmup::Int=1000,
                       initial::Vector{Float64}=nothing,
                       seed::Int=42,
                       proposal_sd::Float64=1.0)::MCMCSample
    
    Random.seed!(seed)
    
    # Initialize
    if initial === nothing
        current = zeros(n_params)
    else
        current = copy(initial)
    end
    
    samples = zeros(n_samples, n_params)
    
    for iter in 1:(n_samples + n_warmup)
        for i in 1:n_params
            # Sample parameter i using Metropolis step within Gibbs
            proposed = copy(current)
            proposed[i] += proposal_sd * randn()
            
            log_alpha = log_conditional(i, proposed) - log_conditional(i, current)
            if log(rand()) < log_alpha
                current[i] = proposed[i]
            end
        end
        
        if iter > n_warmup
            samples[iter - n_warmup, :] = current
        end
    end
    
    # For Gibbs, acceptance is per-parameter
    return MCMCSample(samples, 0.0, Float64[])
end

"""
    hamiltonian_mc(target_logpdf::Function;
                   n_samples::Int=10000,
                   n_warmup::Int=1000,
                   initial::Vector{Float64}=[0.0],
                   L::Int=10,
                   epsilon::Float64=0.1,
                   mass::Vector{Float64}=ones(length(initial)),
                   seed::Int=42) -> MCMCSample

Hamiltonian Monte Carlo (Hybrid Monte Carlo) sampler.

Uses gradient information for more efficient exploration.

# Arguments
- `L`: Number of leapfrog steps
- `epsilon`: Step size
- `mass`: Mass vector for each parameter

# Example
```julia
# Sample from N(0, 1) using HMC
target(x) = -0.5 * x[1]^2
samples = hamiltonian_mc(target, n_samples=10000)
```
"""
function hamiltonian_mc(target_logpdf::Function;
                        n_samples::Int=10000,
                        n_warmup::Int=1000,
                        initial::Vector{Float64}=[0.0],
                        L::Int=10,
                        epsilon::Float64=0.1,
                        mass::Vector{Float64}=ones(length(initial)),
                        seed::Int=42)::MCMCSample
    
    Random.seed!(seed)
    
    dim = length(initial)
    samples = zeros(n_samples, dim)
    current = copy(initial)
    current_U = -target_logpdf(current)
    
    # Compute gradient numerically
    function grad_U(x)
        eps = 1e-7
        grad = zeros(dim)
        for i in 1:dim
            x_plus = copy(x)
            x_minus = copy(x)
            x_plus[i] += eps
            x_minus[i] -= eps
            grad[i] = (-target_logpdf(x_plus) + target_logpdf(x_minus)) / (2 * eps)
        end
        return grad
    end
    
    n_accept = 0
    
    for iter in 1:(n_samples + n_warmup)
        # Sample momentum
        p_current = sqrt.(mass) .* randn(dim)
        
        # Leapfrog integration
        p = copy(p_current)
        x = copy(current)
        
        # Half step for momentum
        grad = grad_U(x)
        p .-= 0.5 * epsilon .* grad
        
        # L full steps
        for l in 1:L
            x .+= epsilon .* (p ./ mass)
            if l < L
                grad = grad_U(x)
                p .-= epsilon .* grad
            end
        end
        
        # Half step for momentum
        grad = grad_U(x)
        p .-= 0.5 * epsilon .* grad
        
        # Metropolis accept/reject
        proposed_U = -target_logpdf(x)
        kinetic_current = sum(p_current.^2 ./ (2 .* mass))
        kinetic_proposed = sum(p.^2 ./ (2 .* mass))
        
        log_alpha = -(proposed_U + kinetic_proposed) + (current_U + kinetic_current)
        
        if log(rand()) < log_alpha
            current = x
            current_U = proposed_U
            n_accept += 1
        end
        
        if iter > n_warmup
            samples[iter - n_warmup, :] = current
        end
    end
    
    accept_rate = n_accept / (n_samples + n_warmup)
    
    return MCMCSample(samples, accept_rate, Float64[])
end

# ============================================================================
# Utilities
# ============================================================================

"""
    effective_sample_size(samples::Vector{Float64}) -> Float64

Compute effective sample size for MCMC chain.

Based on autocorrelation time estimation.
"""
function effective_sample_size(samples::Vector{Float64})::Float64
    n = length(samples)
    
    # Compute autocovariance
    mean_x = mean(samples)
    
    # Find lag where autocorr becomes negligible
    max_lag = min(n ÷ 2, 1000)
    gamma = zeros(max_lag)
    
    for k in 1:max_lag
        gamma[k] = sum((samples[1+n-k:n] .- mean_x) .* (samples[1:n-k] .- mean_x)) / n
    end
    
    # Autocorrelation
    rho = gamma ./ gamma[1]
    
    # Find integration time
    sum_rho = 0.0
    for k in 1:max_lag
        if k % 2 == 0
            sum_rho += rho[k]
        end
        if rho[k] < 0
            break
        end
    end
    
    tau = 1 + 2 * sum_rho
    
    return n / tau
end

"""
    convergence_diagnostic(chain1::Matrix{Float64}, chain2::Matrix{Float64}) -> Float64

Gelman-Rubin R-hat diagnostic for convergence.

Compares within-chain and between-chain variance.
"""
function convergence_diagnostic(chain1::Matrix{Float64}, chain2::Matrix{Float64})::Float64
    m = size(chain1, 1)  # samples
    k = size(chain1, 2)  # parameters
    n = m  # Assuming equal length chains
    
    # Within-chain variance
    W = zeros(k)
    for j in 1:k
        W[j] = (var(chain1[:, j]) + var(chain2[:, j])) / 2
    end
    
    # Between-chain variance
    grand_mean = zeros(k)
    chain_mean = zeros(2, k)
    chain_mean[1, :] = mean(chain1, dims=1)[:]
    chain_mean[2, :] = mean(chain2, dims=1)[:]
    grand_mean = mean(chain_mean, dims=1)[:]
    
    B = zeros(k)
    for j in 1:k
        B[j] = n * var(chain_mean[:, j])
    end
    
    # Pooled variance estimate
    var_pooled = ((n - 1) / n) .* W .+ (1 / n) .* B
    
    # R-hat
    R = sqrt.(var_pooled ./ W)
    
    return maximum(R)
end

# ============================================================================
# Unit Tests
# ============================================================================

function _test_montecarlo()
    println("Running MonteCarlo module tests...")
    
    # Test Monte Carlo integration
    f(x) = exp(-x^2)
    result = mc_integrate(f, 0, 1, n=10000)
    @assert abs(result.estimate - 0.746824) < 0.01
    println("✓ Monte Carlo integration")
    
    # Test stratified integration
    result = mc_integrate_stratified(f, 0, 1, n_strata=20)
    @assert abs(result.estimate - 0.746824) < 0.01
    println("✓ Stratified integration")
    
    # Test antithetic variates
    result = antithetic_variates(f, 0, 1, n=10000)
    @assert abs(result.estimate - 0.746824) < 0.01
    println("✓ Antithetic variates")
    
    # Test random walk
    walk = random_walk_1d(1000)
    @assert length(walk) == 1001
    @assert walk[1] == 0.0
    println("✓ Random walk 1D")
    
    # Test Brownian motion
    t, W = brownian_motion(1000, 1.0)
    @assert length(W) == 1001
    @assert W[1] == 0.0
    println("✓ Brownian motion")
    
    # Test Black-Scholes
    price = black_scholes(S=100, K=100, T=1, r=0.05, sigma=0.2)
    @assert price > 0
    @assert price < 20
    println("✓ Black-Scholes pricing")
    
    # Test Monte Carlo option
    result = monte_carlo_option(S=100, K=100, T=1, r=0.05, sigma=0.2, n_paths=10000)
    @assert result.price > 0
    @assert result.std_error > 0
    println("✓ Monte Carlo option pricing")
    
    # Test Markov chain
    P = [0.9 0.1; 0.3 0.7]
    states = markov_chain(P, 1000)
    @assert length(states) == 1001
    println("✓ Markov chain")
    
    # Test stationary distribution
    pi = stationary_distribution(P)
    @assert abs(sum(pi) - 1.0) < 1e-10
    @assert abs(pi[1] - 0.75) < 0.01
    println("✓ Stationary distribution")
    
    # Test Metropolis-Hastings
    target(x) = -0.5 * x[1]^2
    samples = metropolis_hastings(target, 0.5, n_samples=5000)
    @assert size(samples.samples, 1) == 5000
    @assert abs(mean(samples.samples)) < 0.1
    println("✓ Metropolis-Hastings")
    
    # Test geometric Brownian motion
    t, S = geometric_brownian_motion(100, 0.05, 0.2, 252, 1.0)
    @assert S[1] == 100
    @assert all(S .> 0)
    println("✓ Geometric Brownian motion")
    
    println("All MonteCarlo tests passed!")
end

end # module MonteCarlo
