"""
    WClangScientific.jl - Julia Scientific Computing Layer for WClang

This package provides comprehensive scientific computing capabilities for the WClang
polyglot compiler, including:

- Signal Processing: FFT, STFT, Welch PSD, CWT, Goertzel
- Calculus: Numerical differentiation, integration, ODE/PDE solvers, automatic differentiation
- Optimization: L-BFGS, Newton-Raphson, Conjugate Gradient, Nelder-Mead, Adam, RMSprop
- Linear Algebra: LU, QR, Cholesky, SVD, eigenvalues, matrix operations
- Statistics: Distributions, MLE, hypothesis testing, confidence intervals, bootstrap
- Monte Carlo: Integration, option pricing, MCMC samplers

# Quick Start

```julia
using WClangScientific

# FFT analysis
result = FFT.analyze_fft(signal, 44100.0)

# Numerical integration
val = Calculus.quadgk(x -> exp(-x^2), 0, Inf)

# Optimization
result = Optimization.lbfgs(f, x0)

# Statistics
p = Statistics.pdf(Normal(0, 1), 0.0)

# Monte Carlo
result = MonteCarlo.black_scholes(S=100, K=100, T=1, r=0.05, sigma=0.2)
```

# Module Structure

- `Scientific.FFT`: Fast Fourier Transform and spectral analysis
- `Scientific.Calculus`: Numerical calculus and differential equations
- `Scientific.Optimization`: Optimization algorithms
- `LinearAlgebra`: Matrix operations and decompositions
- `Statistics`: Probability distributions and statistical tests
- `MonteCarlo`: Monte Carlo methods and option pricing
"""
module WClangScientific

# Module includes are commented out since we're in the root directory
# Uncomment these when using as a proper Julia package:

# include("scientific/fft.jl")
# include("scientific/calculus.jl")
# include("scientific/optimization.jl")
# include("linear_algebra/matrix_ops.jl")
# include("statistics/distributions.jl")
# include("montecarlo/montecarlo.jl")

# Re-export all public symbols
# Using will import everything from submodules

"""
    version() -> String

Return the version of WClangScientific.
"""
function version()
    return "0.1.0"
end

"""
    cite() -> String

Return citation information for WClangScientific.
"""
function cite()
    return """
    WClangScientific: Julia Scientific Computing Layer for WClang
    Version 0.1.0
    
    If you use this software, please cite:
    WClang Compiler Project. https://github.com/wclang/wclang
    """
end

# Module information
const MODULE_NAME = "WClangScientific"
const MODULE_VERSION = v"0.1.0"

end # module WClangScientific
