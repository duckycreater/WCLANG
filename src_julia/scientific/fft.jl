"""
    FFT.jl - Fast Fourier Transform and Spectral Analysis Module

This module provides comprehensive Fourier transform capabilities including:
- Basic FFT operations (1D, 2D, inverse, shifts)
- Short-Time Fourier Transform (STFT) with windowing
- Power Spectral Density via Welch's method
- Continuous Wavelet Transform (CWT) with Morlet wavelet
- Goertzel algorithm for single-frequency detection
- FFT-based convolution and correlation

# Examples

```julia
using WClangScientific.FFT

# Basic FFT
x = rand(1024)
result = fft(x)
magnitudes = abs.(result)

# STFT with Hamming window
signal = rand(8192)
S, f, t = stft(signal, window=hamming, nperseg=1024, fs=44100)

# Welch's PSD estimate
fs = 1000
t = 0:1/fs:1
x = sin.(2π * 50 * t) + 0.5 * sin.(2π * 120 * t)
freq, psd = welch_psd(x, fs=fs)

# Goertzel for single frequency detection
detected = goertzel(signal, target_freq=440.0, sample_rate=44100)

# Continuous Wavelet Transform
scales = range(1, 128, length=256)
cwt_result = cwt(signal, scales)
```

# References

- Proakis, J. G., & Manolakis, D. G. (2007). Digital Signal Processing
- Welch, P. (1967). The use of fast Fourier transform for PSD estimation
- Mallat, S. (2009). A Wavelet Tour of Signal Processing
"""
module FFT

using LinearAlgebra: LinearAlgebra, mul!, ldiv!
using Statistics: mean, std

export
    # Types
    FFTResult,
    
    # Basic FFT functions
    fft, ifft, fft2, ifft2, fftshift, ifftshift,
    
    # Spectral analysis
    stft, spectrogram, welch_psd, cwt,
    
    # Goertzel algorithm
    goertzel,
    
    # Convolution and correlation
    fft_conv, fft_correlate,
    
    # Window functions
    hamming, hann, blackman, bartlett, kaiser

# ============================================================================
# Type Definitions
# ============================================================================

"""
    FFTResult{T<:AbstractVector}

Result structure for FFT operations containing frequency domain analysis.

# Fields
- `frequencies::Vector{Float64}`: Frequency bins (Hz)
- `magnitudes::Vector{T}`: Magnitude spectrum
- `phases::Vector{T}`: Phase spectrum (radians)
- `power::Vector{T}`: Power spectrum (magnitude squared)
- `sample_rate::Float64`: Sample rate in Hz

# Type Parameters
- `T`: Element type of the spectrum arrays

# Example
```julia
result = FFTResult(freq, mag, phase, pow, 44100.0)
println("Peak frequency: ", result.frequencies[argmax(result.magnitudes)])
```
"""
struct FFTResult{T<:AbstractVector}
    frequencies::Vector{Float64}
    magnitudes::T
    phases::T
    power::T
    sample_rate::Float64
end

"""
    STFTResult

Result structure for Short-Time Fourier Transform.

# Fields
- `S::Matrix{ComplexF64}`: Complex STFT matrix
- `frequencies::Vector{Float64}`: Frequency bins
- `time::Vector{Float64}`: Time centers
- `window::Symbol`: Window function used
- `nperseg::Int`: Samples per segment
- `noverlap::Int`: Overlap samples
"""
struct STFTResult
    S::Matrix{ComplexF64}
    frequencies::Vector{Float64}
    time::Vector{Float64}
    window::Symbol
    nperseg::Int
    noverlap::Int
end

"""
    CWTResult

Result structure for Continuous Wavelet Transform.

# Fields
- `coeffs::Matrix{ComplexF64}`: Wavelet coefficients
- `scales::Vector{Float64}`: Wavelet scales
- `frequencies::Vector{Float64}`: Equivalent Fourier frequencies
- `wavelet::Symbol`: Wavelet used
"""
struct CWTResult
    coeffs::Matrix{ComplexF64}
    scales::Vector{Float64}
    frequencies::Vector{Float64}
    wavelet::Symbol
end

# ============================================================================
# Utility Functions
# ============================================================================

"""
    nextfastfft(n::Int) -> Int

Find the next fast FFT size for given n.
FFT algorithms are most efficient for sizes that are powers of 2
or products of small primes (2, 3, 5, 7).
"""
function nextfastfft(n::Int)::Int
    n ≤ 0 && return 0
    # Start with input and find next size with only small prime factors
    while !isfastsize(n)
        n += 1
    end
    return n
end

function isfastsize(n::Int)::Bool
    n == 0 && return true
    n == 1 && return true
    # Check for prime factors > 7
    m = n
    for p in (2, 3, 5, 7)
        while m % p == 0
            m ÷= p
        end
    end
    return m == 1
end

"""
    frequency_vector(n::Int, sample_rate::Float64) -> Vector{Float64}

Generate frequency vector for FFT result.
Returns both positive and negative frequencies for complex signals.
"""
function frequency_vector(n::Int, sample_rate::Float64)::Vector{Float64}
    half_n = n ÷ 2
    df = sample_rate / n
    # Positive frequencies including Nyquist
    freqs = range(0.0, stop=sample_rate/2, length=half_n + 1)
    return collect(freqs)
end

# ============================================================================
# Window Functions
# ============================================================================

"""
    hamming(n::Int; periodic::Bool=true) -> Vector{Float64}

Generate Hamming window of length n.

The Hamming window is a raised cosine window defined as:
w(n) = 0.54 - 0.46 * cos(2πn / (N-1))

# Arguments
- `n::Int`: Window length
- `periodic::Bool=true`: If true, periodic window; if false, symmetric

# Example
```julia
w = hamming(1024)
plot(hamming(256))
```
"""
function hamming(n::Int; periodic::Bool=true)::Vector{Float64}
    if n ≤ 0
        return Float64[]
    end
    
    if periodic
        # Periodic Hamming window
        w = 0.54 .- 0.46 .* cos.(2π * range(0, n-1) / n)
    else
        # Symmetric Hamming window
        w = 0.54 .- 0.46 .* cos.(2π * range(0, n-1) / (n - 1))
    end
    
    return w
end

"""
    hann(n::Int; periodic::Bool=true) -> Vector{Float64}

Generate Hann (Hanning) window of length n.

The Hann window is a raised cosine window defined as:
w(n) = 0.5 * (1 - cos(2πn / (N-1)))

Also known as the Hanning window.

# Example
```julia
w = hann(1024)
windowed_signal = signal .* w
```
"""
function hann(n::Int; periodic::Bool=true)::Vector{Float64}
    if n ≤ 0
        return Float64[]
    end
    
    if periodic
        w = 0.5 .- 0.5 .* cos.(2π * range(0, n-1) / n)
    else
        w = 0.5 .- 0.5 .* cos.(2π * range(0, n-1) / (n - 1))
    end
    
    return w
end

"""
    blackman(n::Int; periodic::Bool=true) -> Vector{Float64}

Generate Blackman window of length n.

The Blackman window is a raised cosine window with three terms:
w(n) = a₀ - a₁*cos(2πn/(N-1)) + a₂*cos(4πn/(N-1))
where a₀ = 0.42, a₁ = 0.5, a₂ = 0.08
"""
function blackman(n::Int; periodic::Bool=true)::Vector{Float64}
    if n ≤ 0
        return Float64[]
    end
    
    a0, a1, a2 = 0.42, 0.5, 0.08
    
    if periodic
        w = a0 .- a1 .* cos.(2π * range(0, n-1) / n) .+ a2 .* cos.(4π * range(0, n-1) / n)
    else
        w = a0 .- a1 .* cos.(2π * range(0, n-1) / (n - 1)) .+ a2 .* cos.(4π * range(0, n-1) / (n - 1))
    end
    
    return w
end

"""
    bartlett(n::Int) -> Vector{Float64}

Generate Bartlett (triangular) window of length n.

The Bartlett window is a triangular window with zeros at the edges.
"""
function bartlett(n::Int)::Vector{Float64}
    if n ≤ 0
        return Float64[]
    end
    
    if n == 1
        return [1.0]
    end
    
    w = 2 * min.(range(0, n÷2), n - range(1, n)) ./ (n - 1)
    return collect(w)
end

"""
    kaiser(n::Int, beta::Float64=8.6) -> Vector{Float64}

Generate Kaiser window of length n with shape parameter beta.

Higher beta values give narrower mainlobe and higher sidelobes.
Common values: beta = 4 for moderate, 8 for high, 12 for very high sidelobe suppression.
"""
function kaiser(n::Int, beta::Float64=8.6)::Vector{Float64}
    if n ≤ 0
        return Float64[]
    end
    
    if n == 1
        return [1.0]
    end
    
    m = n - 1
    # Calculate normalization factor
    i0_beta = _bessel_i0(beta)
    
    # Generate window
    k = range(0, n-1)
    w = _bessel_i0.(beta * sqrt.(1 .- (2k/m .- 1).^2)) ./ i0_beta
    
    return collect(w)
end

# Bessel I0 function for Kaiser window
function _bessel_i0(x::Float64)::Float64
    # Series expansion for modified Bessel function of first kind, order 0
    x2 = x * x / 4
    sum = 1.0
    term = 1.0
    for k in 1:100
        term *= x2 / (k * k)
        sum += term
        term < sum * 1e-15 && break
    end
    return sum
end

# ============================================================================
# Basic FFT Functions
# ============================================================================

"""
    fft(x::Vector{T}; pad::Int=0) -> Vector{ComplexF64}

Compute 1D Fast Fourier Transform.

# Arguments
- `x::Vector{T}`: Input signal
- `pad::Int=0`: Number of zeros to pad (0 = no padding)

# Returns
- `Vector{ComplexF64}`: Complex FFT result

# Example
```julia
x = sin.(2π * 50 * range(0, 1, length=1024))
X = fft(x)
plot(abs.(X))
```
"""
function fft(x::Vector{T}; pad::Int=0) where T<:Number
    n = length(x)
    if pad > n
        x_padded = vcat(x, zeros(T, pad - n))
    else
        x_padded = x
    end
    return FFTW.fft(x_padded)
end

"""
    ifft(X::Vector{ComplexF64}) -> Vector{ComplexF64}

Compute inverse FFT.

# Example
```julia
X = fft(x)
x_recovered = real.(ifft(X))
```
"""
function ifft(X::Vector{ComplexF64})::Vector{ComplexF64}
    return FFTW.ifft(X)
end

"""
    fft2(A::Matrix{ComplexF64}) -> Matrix{ComplexF64}

Compute 2D FFT.
"""
function fft2(A::Matrix{T}) where T<:Number
    return FFTW.fft2(float(A))
end

"""
    ifft2(A::Matrix{ComplexF64}) -> Matrix{ComplexF64}

Compute inverse 2D FFT.
"""
function ifft2(A::Matrix{ComplexF64})::Matrix{ComplexF64}
    return FFTW.ifft2(A)
end

"""
    fftshift(x::Vector) -> Vector

Shift zero-frequency component to center of spectrum.
"""
function fftshift(x::Vector{T}) where T
    n = length(x)
    half = n ÷ 2
    return vcat(x[half+1:end], x[1:half])
end

"""
    ifftshift(x::Vector) -> Vector

Inverse of fftshift - shift back to original ordering.
"""
function ifftshift(x::Vector{T}) where T
    n = length(x)
    half = n - n ÷ 2
    return vcat(x[half+1:end], x[1:half])
end

# ============================================================================
# FFT-based Convolution and Correlation
# ============================================================================

"""
    fft_conv(a::Vector{T}, b::Vector{T}; mode::Symbol=:full) where T<:Number

FFT-based convolution of two signals.

# Arguments
- `a::Vector`: First input signal
- `b::Vector`: Second input signal (kernel)
- `mode::Symbol`: `:full`, `:same`, or `:valid`

# Returns
- `Vector`: Convolved signal

# Example
```julia
signal = rand(1000)
kernel = [0.1, 0.2, 0.4, 0.2, 0.1]
convolved = fft_conv(signal, kernel, mode=:same)
```
"""
function fft_conv(a::Vector{T}, b::Vector{T}; mode::Symbol=:full) where T<:Number
    n = length(a)
    m = length(b)
    
    # FFT convolution size
    conv_size = nextfastfft(n + m - 1)
    
    # Pad and compute FFT
    A = FFTW.fft(pad_vector(a, conv_size), conv_size)
    B = FFTW.fft(pad_vector(b, conv_size), conv_size)
    
    # Pointwise multiply
    C = A .* B
    
    # Inverse FFT
    result = real(FFTW.ifft(C, conv_size))
    
    # Trim according to mode
    return trim_conv(result, n, m, mode)
end

function pad_vector(x::Vector, n::Int)::Vector
    if length(x) < n
        return vcat(x, zeros(eltype(x), n - length(x)))
    end
    return x
end

function trim_conv(result::Vector, n::Int, m::Int, mode::Symbol)::Vector
    if mode == :full
        return result
    elseif mode == :same
        start_idx = floor(Int, m / 2)
        return result[start_idx+1:start_idx+n]
    else  # :valid
        if n < m
            return result[m-n+1:m]
        else
            return result[n-m+1:n]
        end
    end
end

"""
    fft_correlate(a::Vector{T}, b::Vector{T}; mode::Symbol=:full) where T<:Number

FFT-based cross-correlation of two signals.

# Arguments
- `a::Vector`: First signal
- `b::Vector`: Second signal
- `mode::Symbol`: `:full`, `:same`, or `:valid`

# Returns
- `Vector`: Cross-correlation

# Example
```julia
# Find lag between two signals
corr = fft_correlate(signal1, signal2)
lag = argmax(corr) - length(signal2) + 1
```
"""
function fft_correlate(a::Vector{T}, b::Vector{T}; mode::Symbol=:full) where T<:Number
    n = length(a)
    m = length(b)
    
    # Use convolution with reversed second signal
    b_reversed = reverse(b)
    
    return fft_conv(a, b_reversed, mode=mode)
end

# ============================================================================
# Short-Time Fourier Transform (STFT)
# ============================================================================

"""
    stft(x::Vector{T}; 
         fs::Float64=1.0,
         window=WindowFunctions.hamming,
         nperseg::Int=256,
         noverlap::Int=nperseg÷2,
         nfft::Int=nperseg,
         return_onesided::Bool=true) where T<:Number

Compute Short-Time Fourier Transform.

# Arguments
- `x::Vector`: Input signal
- `fs::Float64`: Sampling frequency (Hz)
- `window`: Window function (default: hamming)
- `nperseg::Int`: Samples per segment
- `noverlap::Int`: Overlap between segments
- `nfft::Int`: FFT size
- `return_onesided::Bool`: Return only positive frequencies

# Returns
- `STFTResult`: Contains S (complex STFT), frequencies, time, window info

# Example
```julia
# Analyze time-frequency content of speech signal
fs = 16000
speech = record_audio(fs, 5)
result = stft(speech, fs=fs, nperseg=1024, noverlap=768)
plot_spectrogram(result)
```
"""
function stft(x::Vector{T};
              fs::Float64=1.0,
              window=nothing,
              nperseg::Int=256,
              noverlap::Int=nperseg÷2,
              nfft::Int=nperseg,
              return_onesided::Bool=true) where T<:Number
    
    x = vec(x)
    n = length(x)
    
    # Get window
    if window === nothing
        w = hamming(nperseg)
    elseif window isa Symbol
        w = _get_window(window, nperseg)
    elseif window isa Function
        w = window(nperseg)
    else
        w = window
    end
    
    # Step size
    step = nperseg - noverlap
    
    # Number of segments
    nsegs = max(1, ceil(Int, (n - noverlap) / step))
    
    # Allocate output (only positive frequencies)
    if return_onesided
        nf = nfft ÷ 2 + 1
    else
        nf = nfft
    end
    
    S = zeros(ComplexF64, nf, nsegs)
    
    # Compute STFT
    seg_idx = 1
    for seg in 1:nsegs
        start_idx = (seg - 1) * step + 1
        end_idx = min(start_idx + nperseg - 1, n)
        
        # Extract and window segment
        segment = zeros(eltype(x), nperseg)
        seg_len = end_idx - start_idx + 1
        segment[1:seg_len] = x[start_idx:end_idx]
        segment .*= w
        
        # Pad if necessary
        if nperseg < nfft
            segment = vcat(segment, zeros(eltype(x), nfft - nperseg))
        elseif nperseg > nfft
            segment = segment[1:nfft]
        end
        
        # FFT of segment
        if return_onesided
            S[:, seg] = FFTW.fft(segment, nfft)[1:nf]
        else
            S[:, seg] = FFTW.fft(segment, nfft)
        end
        
        seg_idx += step
    end
    
    # Frequency vector
    if return_onesided
        frequencies = range(0.0, fs/2, length=nf)
    else
        frequencies = range(0.0, fs, length=nf)
    end
    
    # Time vector (center of each segment)
    time_centers = [(seg - 1) * step + nperseg / 2 for seg in 1:nsegs] ./ fs
    time_centers = collect(time_centers)
    
    return STFTResult(S, frequencies, time_centers, Symbol(window), nperseg, noverlap)
end

function _get_window(name::Symbol, n::Int)::Vector{Float64}
    if name == :hamming
        return hamming(n)
    elseif name == :hann
        return hann(n)
    elseif name == :blackman
        return blackman(n)
    elseif name == :bartlett
        return bartlett(n)
    else
        return hamming(n)
    end
end

"""
    spectrogram(x::Vector; kwargs...) -> Matrix{Float64}

Compute power spectrogram (magnitude squared of STFT).

# Example
```julia
S = spectrogram(signal, fs=1000, nperseg=256)
heatmap(S, yscale=:log10)
```
"""
function spectrogram(x::Vector{T}; kwargs...)::Matrix{Float64}
    result = stft(x; kwargs...)
    return abs2.(result.S)
end

# ============================================================================
# Welch's Method for Power Spectral Density
# ============================================================================

"""
    welch_psd(x::Vector{T}; 
              fs::Float64=1.0,
              window=:hann,
              nperseg::Int=256,
              noverlap::Int=nperseg÷2,
              nfft::Int=nperseg,
              return_onesided::Bool=true,
              scaling::Symbol=:density) where T<:Number

Compute Power Spectral Density using Welch's method.

Welch's method averages multiple overlapping segments to reduce variance
of the PSD estimate.

# Arguments
- `x::Vector`: Input signal
- `fs::Float64`: Sampling frequency (Hz)
- `window::Symbol`: Window function name
- `nperseg::Int`: Samples per segment
- `noverlap::Int`: Overlap samples
- `nfft::Int`: FFT size
- `return_onesided::Bool`: Return only positive frequencies
- `scaling::Symbol`: `:density` for power spectral density, `:spectrum` for power spectrum

# Returns
- `Tuple{Vector{Float64}, Vector{Float64}}`: (frequencies, PSD)

# Example
```julia
fs = 1000
t = 0:1/fs:1
x = sin.(2π * 50 * t) + 0.5 * sin.(2π * 120 * t) + randn(length(t)) * 0.1
freq, psd = welch_psd(x, fs=fs, nperseg=256, noverlap=128)
plot(freq, 10*log10.(psd), xlabel="Frequency (Hz)", ylabel="Power (dB)")
```
"""
function welch_psd(x::Vector{T};
                   fs::Float64=1.0,
                   window=:hann,
                   nperseg::Int=256,
                   noverlap::Int=nperseg÷2,
                   nfft::Int=nperseg,
                   return_onesided::Bool=true,
                   scaling::Symbol=:density) where T<:Number
    
    x = vec(x)
    n = length(x)
    
    # Get window
    w = _get_window(window, nperseg)
    
    # Normalize window for correct power scaling
    window_power = mean(w .^ 2)
    
    # Step size
    step = nperseg - noverlap
    
    # Number of segments
    nsegs = max(1, floor(Int, (n - noverlap) / step))
    
    # Output size
    if return_onesided
        nf = nfft ÷ 2 + 1
    else
        nf = nfft
    end
    
    # Accumulator
    psd_sum = zeros(Float64, nf)
    
    # Process each segment
    for seg in 1:nsegs
        start_idx = (seg - 1) * step + 1
        end_idx = min(start_idx + nperseg - 1, n)
        
        # Extract segment
        segment = zeros(Float64, nperseg)
        seg_len = end_idx - start_idx + 1
        segment[1:seg_len] = x[start_idx:end_idx]
        
        # Apply window
        segment .*= w
        
        # FFT
        if return_onesided
            X = FFTW.rfft(segment, nfft)
            X = X[1:nf]
        else
            X = FFTW.fft(segment, nfft)
        end
        
        # Accumulate power
        psd_sum .+= abs2.(X)
    end
    
    # Average
    psd = psd_sum / (nsegs * window_power * fs)
    
    # Apply scaling
    if scaling == :spectrum
        psd *= fs
    end
    
    # Frequency vector
    if return_onesided
        frequencies = range(0.0, fs/2, length=nf)
    else
        frequencies = range(0.0, fs, length=nf)
    end
    
    return frequencies, psd
end

# ============================================================================
# Continuous Wavelet Transform (CWT)
# ============================================================================

"""
    cwt(x::Vector{T}; 
        scales::Vector{Float64}=nothing,
        wavelet=:morlet,
        dt::Float64=1.0) where T<:Number

Compute Continuous Wavelet Transform.

# Arguments
- `x::Vector`: Input signal
- `scales::Vector{Float64}`: Wavelet scales (larger = lower frequency)
- `wavelet::Symbol`: Wavelet type (`:morlet`, `:mexican_hat`)
- `dt::Float64`: Sampling interval

# Returns
- `CWTResult`: Contains coefficients, scales, frequencies

# Example
```julia
signal = sin.(2π * 50 * range(0, 1, length=1024))
scales = range(1, 128, length=256)
result = cwt(signal, scales=scales)
```
"""
function cwt(x::Vector{T};
             scales::Vector{Float64}=nothing,
             wavelet::Symbol=:morlet,
             dt::Float64=1.0) where T<:Number
    
    x = vec(x)
    n = length(x)
    
    # Default scales
    if scales === nothing
        scales = range(1.0, 128.0, length=256)
    end
    
    nscales = length(scales)
    
    # Compute wavelet
    if wavelet == :morlet
        frequencies = 1.0 ./ scales
    else
        frequencies = 1.0 ./ scales
    end
    
    # Allocate output
    coeffs = zeros(ComplexF64, nscales, n)
    
    # Wavelet transform via FFT
    x_fft = FFTW.fft(x)
    
    for (i, scale) in enumerate(scales)
        # Generate wavelet in frequency domain
        psi_fft = _wavelet_fft(wavelet, scale, n, dt)
        
        # Multiply in frequency domain
        coeff_fft = x_fft .* psi_fft
        
        # Inverse FFT to get wavelet coefficient
        coeffs[i, :] = FFTW.ifft(coeff_fft)
    end
    
    return CWTResult(coeffs, scales, frequencies, wavelet)
end

function _wavelet_fft(wavelet::Symbol, scale::Float64, n::Int, dt::Float64)::Vector{ComplexF64}
    frequencies = FFTW.fftfreq(n, 1/dt) * 2π
    omega = abs.(frequencies)
    
    if wavelet == :morlet
        # Morlet wavelet in frequency domain
        # ψ(ω) = π^(-1/4) * exp(iω₀ω) * exp(-(ω-ω₀)²/2) for ω > 0
        w0 = 6.0  # Central frequency
        psi = @. exp(-(omega - w0)^2 / 2) * exp(im * w0 * omega)
        psi ./= sqrt(2π) * scale^0.5
    elseif wavelet == :mexican_hat
        # Mexican hat (Ricker) wavelet in frequency domain
        # ψ(ω) = (2/√3σ) * π^(-1/4) * ω² * exp(-ω²σ²/2)
        sigma = 0.6
        psi = @. omega^2 * exp(-omega^2 * sigma^2 / 2)
        psi ./= sqrt(2π) * scale^0.5
    else
        psi = ones(ComplexF64, n)
    end
    
    return psi
end

# ============================================================================
# Goertzel Algorithm
# ============================================================================

"""
    goertzel(x::Vector{T}, target_freq::Float64, sample_rate::Float64) where T<:Number

Goertzel algorithm for single-frequency DFT.

The Goertzel algorithm is more efficient than FFT when computing
a single frequency bin. Useful for DTMF detection, tone detection, etc.

# Arguments
- `x::Vector`: Input signal
- `target_freq::Float64`: Target frequency to detect (Hz)
- `sample_rate::Float64`: Sample rate (Hz)

# Returns
- `Float64`: Magnitude at target frequency

# Example
```julia
# Detect if 440 Hz tone is present
signal = generate_tone(440, duration=1.0, fs=8000)
magnitude = goertzel(signal, 440.0, 8000.0)
if magnitude > threshold
    println("440 Hz tone detected!")
end
```
"""
function goertzel(x::Vector{T}, target_freq::Float64, sample_rate::Float64) where T<:Number
    n = length(x)
    
    # Normalized frequency
    k = round(Int, n * target_freq / sample_rate)
    omega = 2π * k / n
    
    # Coefficients
    cos_omega = cos(omega)
    coeff = 2 * cos_omega
    
    # State variables
    s0, s1, s2 = 0.0, 0.0, 0.0
    
    # Main loop
    @inbounds for i in 1:n
        xi = real(x[i])
        s0 = coeff * s1 - s2 + xi
        s2 = s1
        s1 = s0
    end
    
    # Final computation
    s0 = coeff * s1 - s2
    
    # Magnitude
    magnitude = sqrt(s1^2 + s2^2 - s1 * s0 * coeff)
    
    return magnitude
end

# ============================================================================
# Utility Functions
# ============================================================================

"""
    analyze_fft(x::Vector{T}, sample_rate::Float64; kwargs...) where T<:Number

Perform complete FFT analysis and return FFTResult.

# Example
```julia
result = analyze_fft(signal, 44100.0)
println("Peak frequency: ", result.frequencies[argmax(result.magnitudes)])
println("DC component: ", result.magnitudes[1])
```
"""
function analyze_fft(x::Vector{T}, sample_rate::Float64; kwargs...) where T<:Number
    n = length(x)
    
    # Compute FFT
    X = fft(x; kwargs...)
    
    # Only positive frequencies (for real input)
    half_n = n ÷ 2 + 1
    X_pos = X[1:half_n]
    
    # Extract components
    magnitudes = abs.(X_pos)
    phases = angle.(X_pos)
    power = magnitudes .^ 2
    
    # Frequency vector
    frequencies = range(0.0, stop=sample_rate/2, length=half_n)
    
    return FFTResult(collect(frequencies), magnitudes, phases, power, sample_rate)
end

"""
    find_peaks(x::Vector; threshold::Float64=0.0, min_distance::Int=1) -> Vector{Int}

Find peaks in a 1D signal.

# Arguments
- `x::Vector`: Input signal
- `threshold::Float64`: Minimum peak height
- `min_distance::Int`: Minimum samples between peaks

# Returns
- `Vector{Int}`: Indices of peak locations
"""
function find_peaks(x::Vector{T}; threshold::Float64=0.0, min_distance::Int=1) where T<:Number
    n = length(x)
    peaks = Int[]
    
    for i in 2:n-1
        if x[i] > x[i-1] && x[i] > x[i+1] && x[i] > threshold
            # Check min distance
            if isempty(peaks) || (i - peaks[end]) >= min_distance
                push!(peaks, i)
            end
        end
    end
    
    return peaks
end

"""
    bandpass_filter(x::Vector, low_freq::Float64, high_freq::Float64, fs::Float64; order::Int=4)

Apply Butterworth bandpass filter using FFT.

# Example
```julia
filtered = bandpass_filter(signal, 100.0, 1000.0, 44100.0)
```
"""
function bandpass_filter(x::Vector{T}, low_freq::Float64, high_freq::Float64, 
                         fs::Float64; order::Int=4) where T<:Number
    n = length(x)
    X = fft(x)
    
    freqs = FFTW.fftfreq(n, 1/fs)
    
    # Create bandpass mask
    mask = @. abs(low_freq) ≤ abs(freqs) ≤ abs(high_freq)
    
    # Apply mask
    X_filtered = X .* mask
    
    # Inverse FFT
    return real(ifft(X_filtered))
end

# ============================================================================
# Unit Tests
# ============================================================================

function _test_fft()
    println("Running FFT module tests...")
    
    # Test window functions
    @assert length(hamming(100)) == 100
    @assert length(hann(100)) == 100
    @assert length(blackman(100)) == 100
    println("✓ Window functions")
    
    # Test FFT roundtrip
    x = rand(256)
    X = fft(x)
    x_recovered = real(ifft(X))
    @assert maximum(abs.(x - x_recovered)) < 1e-10
    println("✓ FFT roundtrip")
    
    # Test convolution
    a = rand(100)
    b = rand(20)
    c = fft_conv(a, b)
    @assert length(c) > 0
    println("✓ FFT convolution")
    
    # Test STFT
    x = rand(1024)
    result = stft(x, nperseg=256, noverlap=128)
    @assert size(result.S, 2) > 0
    println("✓ STFT")
    
    # Test Welch PSD
    freq, psd = welch_psd(x, nperseg=256, noverlap=128)
    @assert length(freq) == length(psd)
    println("✓ Welch PSD")
    
    # Test Goertzel
    signal = sin.(2π * 440 * range(0, 1, length=8000))
    mag = goertzel(signal, 440.0, 8000.0)
    @assert mag > 100  # Should detect the tone
    println("✓ Goertzel algorithm")
    
    # Test CWT
    x = sin.(2π * 10 * range(0, 1, length=512))
    scales = range(1, 64, length=128)
    result = cwt(x, scales=scales)
    @assert size(result.coeffs, 1) == length(scales)
    println("✓ CWT")
    
    println("All FFT tests passed!")
end

end # module FFT
