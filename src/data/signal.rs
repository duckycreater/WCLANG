// src/data/signal.rs
//! Signal Processing Module for WClang
//! 
//! Provides signal processing capabilities including:
//! - FFT/IFFT/RFFT/IRFFT/FFT2
//! - STFT and ISTFT
//! - Spectral density (Welch, periodogram, spectrogram)
//! - Digital filter design (FIR, Butterworth, Chebyshev, Elliptic)
//! - Filter application (lfilter, filtfilt, sosfiltfilt)
//! - Convolution and correlation
//! - Wavelet transforms (CWT, Morlet, Daubechies, Ricker)
//! - Spectral analysis utilities

use std::f64::consts::PI;

// ============================================================================
// Complex Numbers
// ============================================================================

/// Complex number
#[derive(Debug, Clone, Copy)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    pub fn new(re: f64, im: f64) -> Self {
        Complex { re, im }
    }

    pub fn zero() -> Self {
        Complex { re: 0.0, im: 0.0 }
    }

    pub fn one() -> Self {
        Complex { re: 1.0, im: 0.0 }
    }

    pub fn i() -> Self {
        Complex { re: 0.0, im: 1.0 }
    }

    pub fn abs(&self) -> f64 {
        (self.re * self.re + self.im * self.im).sqrt()
    }

    pub fn abs_sqr(&self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    pub fn conj(&self) -> Self {
        Complex { re: self.re, im: -self.im }
    }

    pub fn arg(&self) -> f64 {
        self.im.atan2(self.re)
    }

    pub fn reciprocal(&self) -> Self {
        let denom = self.re * self.re + self.im * self.im;
        if denom == 0.0 {
            Complex::zero()
        } else {
            Complex { re: self.re / denom, im: -self.im / denom }
        }
    }

    pub fn sqrt(&self) -> Self {
        let r = self.abs().sqrt();
        let theta = self.arg() / 2.0;
        Complex { re: r * theta.cos(), im: r * theta.sin() }
    }

    pub fn exp(&self) -> Self {
        let r = self.re.exp();
        Complex { re: r * self.im.cos(), im: r * self.im.sin() }
    }

    pub fn ln(&self) -> Self {
        Complex { re: self.abs().ln(), im: self.arg() }
    }

    pub fn powf(&self, n: f64) -> Self {
        let r = self.abs();
        let theta = self.arg();
        let r_new = r.powf(n);
        let theta_new = theta * n;
        Complex { re: r_new * theta_new.cos(), im: r_new * theta_new.sin() }
    }

    pub fn polar(r: f64, theta: f64) -> Self {
        Complex { re: r * theta.cos(), im: r * theta.sin() }
    }
}

impl std::ops::Add for Complex {
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Complex { re: self.re + other.re, im: self.im + other.im }
    }
}

impl std::ops::Sub for Complex {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        Complex { re: self.re - other.re, im: self.im - other.im }
    }
}

impl std::ops::Mul for Complex {
    type Output = Self;
    fn mul(self, other: Self) -> Self {
        Complex {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }
}

impl std::ops::Mul<f64> for Complex {
    type Output = Self;
    fn mul(self, scalar: f64) -> Self {
        Complex { re: self.re * scalar, im: self.im * scalar }
    }
}

impl std::ops::Mul<Complex> for f64 {
    type Output = Complex;
    fn mul(self, c: Complex) -> Complex {
        c * self
    }
}

impl std::ops::Div for Complex {
    type Output = Self;
    fn div(self, other: Self) -> Self {
        self * other.reciprocal()
    }
}

impl std::ops::Div<f64> for Complex {
    type Output = Self;
    fn div(self, scalar: f64) -> Self {
        Complex { re: self.re / scalar, im: self.im / scalar }
    }
}

impl std::ops::DivAssign<f64> for Complex {
    fn div_assign(&mut self, scalar: f64) {
        self.re /= scalar;
        self.im /= scalar;
    }
}

impl std::ops::Neg for Complex {
    type Output = Self;
    fn neg(self) -> Self {
        Complex { re: -self.re, im: -self.im }
    }
}

impl std::ops::AddAssign for Complex {
    fn add_assign(&mut self, other: Self) {
        self.re += other.re;
        self.im += other.im;
    }
}

impl std::ops::SubAssign for Complex {
    fn sub_assign(&mut self, other: Self) {
        self.re -= other.re;
        self.im -= other.im;
    }
}

impl std::ops::MulAssign for Complex {
    fn mul_assign(&mut self, other: Self) {
        let re = self.re * other.re - self.im * other.im;
        let im = self.re * other.im + self.im * other.re;
        self.re = re;
        self.im = im;
    }
}

impl std::ops::AddAssign<f64> for Complex {
    fn add_assign(&mut self, scalar: f64) {
        self.re += scalar;
    }
}

impl From<f64> for Complex {
    fn from(x: f64) -> Self {
        Complex { re: x, im: 0.0 }
    }
}

impl From<(f64, f64)> for Complex {
    fn from((re, im): (f64, f64)) -> Self {
        Complex { re, im }
    }
}

impl Default for Complex {
    fn default() -> Self {
        Self::zero()
    }
}

// ============================================================================
// FFT Functions
// ============================================================================

/// Compute the Discrete Fourier Transform (DFT) - O(n^2) but simple
pub fn dft(signal: &[f64]) -> Vec<Complex> {
    let n = signal.len();
    let mut result = Vec::with_capacity(n);
    
    for k in 0..n {
        let mut sum_real = 0.0;
        let mut sum_imag = 0.0;
        for (x, &xi) in signal.iter().enumerate() {
            let angle = -2.0 * PI * k as f64 * x as f64 / n as f64;
            sum_real += xi * angle.cos();
            sum_imag += xi * angle.sin();
        }
        result.push(Complex { re: sum_real, im: sum_imag });
    }
    
    result
}

/// Compute the Inverse DFT (IDFT)
pub fn idft(spectrum: &[Complex]) -> Vec<f64> {
    let n = spectrum.len();
    let mut result = Vec::with_capacity(n);
    
    for x in 0..n {
        let mut sum = Complex::zero();
        for (k, &sk) in spectrum.iter().enumerate() {
            let angle = 2.0 * PI * k as f64 * x as f64 / n as f64;
            sum += sk * Complex { re: angle.cos(), im: angle.sin() };
        }
        result.push(sum.re / n as f64);
    }
    
    result
}

/// Compute the Fast Fourier Transform (FFT) - Cooley-Tukey radix-2
pub fn fft(signal: &[f64]) -> Vec<Complex> {
    let n = signal.len();
    
    // Base case
    if n == 1 {
        return vec![Complex::new(signal[0], 0.0)];
    }
    
    // Pad to power of 2 if necessary
    let next_pow2 = n.next_power_of_two();
    let mut padded = signal.to_vec();
    if padded.len() < next_pow2 {
        padded.resize(next_pow2, 0.0);
    }
    
    // Iterative FFT (in-place)
    let n_padded = padded.len();
    let mut result: Vec<Complex> = padded.iter().map(|&x| Complex::new(x, 0.0)).collect();
    
    // Bit-reversal permutation
    let bits = (next_pow2 as f64).log2() as u32;
    for i in 0..n_padded {
        let j = bit_reverse(i, bits);
        if i < j {
            result.swap(i, j);
        }
    }
    
    // Cooley-Tukey FFT
    let mut size = 2;
    while size <= n_padded {
        let half_size = size / 2;
        let angle_base = -2.0 * PI / size as f64;
        
        for start in (0..n_padded).step_by(size) {
            for k in 0..half_size {
                let angle = angle_base * k as f64;
                let twiddle = Complex::new(angle.cos(), angle.sin());
                let even_idx = start + k;
                let odd_idx = start + k + half_size;
                
                let even = result[even_idx];
                let odd = result[odd_idx] * twiddle;
                
                result[even_idx] = even + odd;
                result[odd_idx] = even - odd;
            }
        }
        size *= 2;
    }
    
    // Trim to original length
    result.truncate(n);
    result
}

/// Bit reversal for FFT
fn bit_reverse(mut n: usize, bits: u32) -> usize {
    let mut result = 0;
    for _ in 0..bits {
        result = (result << 1) | (n & 1);
        n >>= 1;
    }
    result
}

/// Compute the Inverse FFT
pub fn ifft(spectrum: &[Complex]) -> Vec<f64> {
    let n = spectrum.len();
    if n == 0 {
        return vec![];
    }
    
    // Conjugate, FFT, conjugate, scale
    let conjugated: Vec<Complex> = spectrum.iter().map(|c| c.conj()).collect();
    
    // Use regular FFT on the real parts of conjugated complex numbers
    // (we need a complex FFT, but for simplicity we use the real parts)
    let real_parts: Vec<f64> = conjugated.iter().map(|c| c.re).collect();
    let transformed = fft(&real_parts);
    
    // Take conjugate again and scale
    transformed.iter().map(|c| c.re / n as f64).collect()
}

/// Internal FFT without conjugate
fn fft_raw(signal: &[f64]) -> Vec<Complex> {
    let n = signal.len();
    
    if n == 1 {
        return vec![Complex::new(signal[0], 0.0)];
    }
    
    let mut result: Vec<Complex> = signal.iter().map(|&x| Complex::new(x, 0.0)).collect();
    
    // Bit-reversal
    let bits = (n as f64).log2() as u32;
    for i in 0..n {
        let j = bit_reverse(i, bits);
        if i < j {
            result.swap(i, j);
        }
    }
    
    // FFT
    let mut size = 2;
    while size <= n {
        let half_size = size / 2;
        let angle_base = -2.0 * PI / size as f64;
        
        for start in (0..n).step_by(size) {
            for k in 0..half_size {
                let angle = angle_base * k as f64;
                let twiddle = Complex::new(angle.cos(), angle.sin());
                let even = result[start + k];
                let odd = result[start + k + half_size] * twiddle;
                result[start + k] = even + odd;
                result[start + k + half_size] = even - odd;
            }
        }
        size *= 2;
    }
    
    result
}

/// Compute FFT of real signal (more efficient)
pub fn rfft(signal: &[f64]) -> Vec<Complex> {
    let n = signal.len();
    let result_n = n / 2 + 1;
    let full = fft(signal);
    full[..result_n].to_vec()
}

/// Compute the inverse real FFT
pub fn irfft(spectrum: &[Complex], n: usize) -> Vec<f64> {
    let mut padded = spectrum.to_vec();
    let full_n = (n - 1) * 2;
    
    // Mirror the spectrum for inverse FFT
    for i in 1..spectrum.len() - 1 {
        padded.push(spectrum[spectrum.len() - 1 - i].conj());
    }
    
    let mut result = ifft(&padded);
    result.truncate(n);
    result
}

/// Compute the 2D FFT
pub fn fft2(image: &[Vec<f64>]) -> Vec<Vec<Complex>> {
    let rows = image.len();
    if rows == 0 {
        return vec![];
    }
    let cols = image[0].len();
    
    // FFT along rows
    let row_transformed: Vec<Vec<Complex>> = image.iter()
        .map(|row| fft(row))
        .collect();
    
    // FFT along columns
    let mut result = vec![vec![Complex::zero(); cols]; rows];
    for col in 0..cols {
        let column: Vec<f64> = row_transformed.iter()
            .map(|row| {
                let c = &row[col];
                c.re  // Use real part for now, treat as real signal
            })
            .collect();
        let transformed = fft(&column);
        for (row, &c) in transformed.iter().enumerate() {
            result[row][col] = Complex::new(row_transformed[row][col].re, c.im);
        }
    }
    
    result
}

/// Inverse 2D FFT
pub fn ifft2(image: &[Vec<Complex>]) -> Vec<Vec<f64>> {
    let rows = image.len();
    if rows == 0 {
        return vec![];
    }
    let cols = image[0].len();
    
    // IFFT along rows
    let row_transformed: Vec<Vec<f64>> = image.iter()
        .map(|row| ifft(row).to_vec())
        .collect();
    
    // IFFT along columns
    let mut result = vec![vec![0.0; cols]; rows];
    for col in 0..cols {
        let column: Vec<f64> = (0..rows).map(|r| row_transformed[r][col]).collect();
        let transformed = ifft(&column.iter().map(|&x| Complex::new(x, 0.0)).collect::<Vec<_>>());
        for (row, &val) in transformed.iter().enumerate() {
            result[row][col] = val;
        }
    }
    
    result
}

// ============================================================================
// Spectral Analysis
// ============================================================================

/// Window function types
#[derive(Debug, Clone, Copy)]
pub enum WindowType {
    Rectangular,
    Hamming,
    Hanning,
    Blackman,
    Kaiser(f64),
}

impl WindowType {
    pub fn generate(&self, n: usize) -> Vec<f64> {
        match self {
            WindowType::Rectangular => vec![1.0; n],
            WindowType::Hamming => (0..n)
                .map(|i| 0.54 - 0.46 * (2.0 * PI * i as f64 / (n - 1) as f64).cos())
                .collect(),
            WindowType::Hanning => (0..n)
                .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / (n - 1) as f64).cos())
                .collect(),
            WindowType::Blackman => (0..n)
                .map(|i| {
                    let x = 2.0 * PI * i as f64 / (n - 1) as f64;
                    0.42 - 0.5 * x.cos() + 0.08 * (2.0 * x).cos()
                })
                .collect(),
            WindowType::Kaiser(beta) => {
                let beta = *beta;
                let n_f = n as f64;
                let m = n_f - 1.0;
                let mut window = Vec::with_capacity(n);
                let mut sum = 0.0;
                
                for i in 0..n {
                    let x = 2.0 * beta * (1.0 - (2.0 * i as f64 / m - 1.0).powi(2)).sqrt();
                    let val = bessel_i0(x);
                    window.push(val);
                    sum += val;
                }
                
                // Normalize
                window.iter().map(|&v| v / sum).collect()
            }
        }
    }
}

/// Bessel I0 function for Kaiser window
fn bessel_i0(x: f64) -> f64 {
    let x2 = x * x / 4.0;
    let mut sum = 1.0;
    let mut term = 1.0;
    
    for k in 1..50 {
        term *= x2 / (k * k) as f64;
        sum += term;
        if term.abs() < 1e-10 { break; }
    }
    
    sum
}

/// Compute the Short-Time Fourier Transform (STFT)
pub fn stft(
    signal: &[f64],
    window_size: usize,
    hop_size: usize,
    window_type: WindowType,
) -> Vec<Vec<Complex>> {
    let window = window_type.generate(window_size);
    let n_frames = (signal.len().saturating_sub(window_size)) / hop_size + 1;
    let mut result = Vec::with_capacity(n_frames);
    
    for i in 0..n_frames {
        let start = i * hop_size;
        let end = (start + window_size).min(signal.len());
        
        // Apply window
        let mut frame = vec![0.0; window_size];
        for j in 0..(end - start) {
            frame[j] = signal[start + j] * window[j];
        }
        
        let spectrum = fft(&frame);
        result.push(spectrum);
    }
    
    result
}

/// Compute the Inverse STFT
pub fn istft(
    stft_data: &[Vec<Complex>],
    window_size: usize,
    hop_size: usize,
    signal_length: usize,
    window_type: WindowType,
) -> Vec<f64> {
    let n_frames = stft_data.len();
    let window = window_type.generate(window_size);
    let mut result = vec![0.0; signal_length];
    let mut weight = vec![0.0; signal_length];
    
    for (frame_idx, spectrum) in stft_data.iter().enumerate() {
        let start = frame_idx * hop_size;
        
        // IFFT
        let frame = ifft(spectrum);
        
        // Overlap-add with window
        for (i, &val) in frame.iter().enumerate() {
            if start + i < signal_length {
                result[start + i] += val * window[i];
                weight[start + i] += window[i];
            }
        }
    }
    
    // Normalize
    for i in 0..signal_length {
        if weight[i] > 1e-10 {
            result[i] /= weight[i];
        }
    }
    
    result
}

/// Compute power spectral density using Welch's method
pub fn welch(
    signal: &[f64],
    window_size: usize,
    hop_size: usize,
    window_type: WindowType,
) -> (Vec<f64>, Vec<f64>) {
    let window = window_type.generate(window_size);
    let n_frames = (signal.len().saturating_sub(window_size)) / hop_size + 1;
    let window_energy: f64 = window.iter().map(|&w| w * w).sum();
    
    let mut psd = vec![0.0; window_size / 2 + 1];
    
    for i in 0..n_frames {
        let start = i * hop_size;
        let end = (start + window_size).min(signal.len());
        
        // Apply window and compute FFT
        let mut frame = vec![0.0; window_size];
        for j in 0..(end - start) {
            frame[j] = signal[start + j] * window[j];
        }
        
        let spectrum = rfft(&frame);
        
        // Accumulate power
        for (k, &c) in spectrum.iter().enumerate() {
            psd[k] += c.abs_sqr();
        }
    }
    
    // Normalize
    let norm = window_energy * n_frames as f64;
    psd.iter_mut().for_each(|p| *p /= norm);
    
    // Frequency bins
    let freqs: Vec<f64> = (0..psd.len())
        .map(|k| k as f64 / window_size as f64)
        .collect();
    
    (freqs, psd)
}

/// Compute periodogram
pub fn periodogram(signal: &[f64], window_type: WindowType) -> (Vec<f64>, Vec<f64>) {
    let n = signal.len();
    let window = window_type.generate(n);
    let window_energy: f64 = window.iter().map(|&w| w * w).sum();
    
    // Apply window
    let windowed: Vec<f64> = signal.iter()
        .zip(window.iter())
        .map(|(&s, &w)| s * w)
        .collect();
    
    // Compute FFT
    let spectrum = rfft(&windowed);
    
    // Power spectrum
    let psd: Vec<f64> = spectrum.iter()
        .map(|c| c.abs_sqr() / window_energy)
        .collect();
    
    // Frequencies
    let freqs: Vec<f64> = (0..psd.len())
        .map(|k| k as f64 / n as f64)
        .collect();
    
    (freqs, psd)
}

/// Compute spectrogram data (magnitude squared STFT)
pub fn spectrogram(
    signal: &[f64],
    window_size: usize,
    hop_size: usize,
    window_type: WindowType,
) -> Vec<Vec<f64>> {
    let spectra = stft(signal, window_size, hop_size, window_type);
    spectra.iter()
        .map(|spec| spec.iter().map(|c| c.abs_sqr()).collect())
        .collect()
}

/// Compute cross-spectral density
pub fn csd(
    signal1: &[f64],
    signal2: &[f64],
    window_size: usize,
    hop_size: usize,
    window_type: WindowType,
) -> Vec<Complex> {
    let n_frames1 = (signal1.len().saturating_sub(window_size)) / hop_size + 1;
    let n_frames2 = (signal2.len().saturating_sub(window_size)) / hop_size + 1;
    let n = n_frames1.min(n_frames2);
    
    let window = window_type.generate(window_size);
    let mut csd = vec![Complex::zero(); window_size / 2 + 1];
    
    for i in 0..n {
        let start = i * hop_size;
        
        // Apply window
        let mut frame1 = vec![0.0; window_size];
        let mut frame2 = vec![0.0; window_size];
        
        for j in 0..window_size {
            if start + j < signal1.len() && start + j < signal2.len() {
                frame1[j] = signal1[start + j] * window[j];
                frame2[j] = signal2[start + j] * window[j];
            }
        }
        
        let spec1 = rfft(&frame1);
        let spec2 = rfft(&frame2);
        
        for (k, (&c1, &c2)) in spec1.iter().zip(spec2.iter()).enumerate() {
            csd[k] += c1 * c2.conj();
        }
    }
    
    // Normalize
    let n = n as f64;
    csd.iter_mut().for_each(|c| *c = *c / n);
    
    csd
}

/// Compute coherence function
pub fn coherence(
    signal1: &[f64],
    signal2: &[f64],
    window_size: usize,
    hop_size: usize,
    window_type: WindowType,
) -> Vec<f64> {
    let psd1 = welch(signal1, window_size, hop_size, window_type).1;
    let psd2 = welch(signal2, window_size, hop_size, window_type).1;
    let csd_val = csd(signal1, signal2, window_size, hop_size, window_type);
    
    psd1.iter()
        .zip(psd2.iter())
        .zip(csd_val.iter())
        .map(|((&p1, &p2), &cs)| {
            let mag = cs.abs_sqr();
            if p1 > 0.0 && p2 > 0.0 {
                mag / (p1 * p2)
            } else {
                0.0
            }
        })
        .collect()
}

// ============================================================================
// Digital Filters
// ============================================================================

/// Filter coefficients (transfer function form)
#[derive(Debug, Clone)]
pub struct FilterCoeffs {
    pub b: Vec<f64>,  // Numerator (FIR coefficients)
    pub a: Vec<f64>,  // Denominator (IIR coefficients)
}

impl FilterCoeffs {
    pub fn new(b: Vec<f64>, a: Vec<f64>) -> Self {
        FilterCoeffs { b, a }
    }
}

/// Second-order sections filter representation
#[derive(Debug, Clone)]
pub struct SOSFilter {
    pub sections: Vec<[f64; 6]>,  // [b0, b1, b2, a0, a1, a2] for each section
}

impl SOSFilter {
    pub fn from_coeffs(b: &[f64], a: &[f64]) -> Self {
        // Convert to second-order sections using simplified method
        let mut sections = Vec::new();
        
        // Simple case: single second-order section
        if b.len() <= 3 && a.len() <= 3 {
            let mut section = [0.0; 6];
            section[0] = b.first().copied().unwrap_or(0.0);
            section[1] = b.get(1).copied().unwrap_or(0.0);
            section[2] = b.get(2).copied().unwrap_or(0.0);
            section[3] = a.first().copied().unwrap_or(1.0);
            section[4] = a.get(1).copied().unwrap_or(0.0);
            section[5] = a.get(2).copied().unwrap_or(0.0);
            sections.push(section);
        } else {
            // For higher order, create multiple sections
            let max_len = b.len().max(a.len());
            let num_sections = (max_len + 1) / 2;
            for i in 0..num_sections {
                let mut section = [0.0; 6];
                section[0] = b.get(i * 2).copied().unwrap_or(0.0);
                section[1] = b.get(i * 2 + 1).copied().unwrap_or(0.0);
                section[2] = b.get(i * 2 + 2).copied().unwrap_or(0.0) as f64;
                section[3] = a.get(i * 2).copied().unwrap_or(1.0);
                section[4] = a.get(i * 2 + 1).copied().unwrap_or(0.0);
                section[5] = a.get(i * 2 + 2).copied().unwrap_or(0.0);
                sections.push(section);
            }
        }
        
        SOSFilter { sections }
    }

    /// Apply filter to signal
    pub fn apply(&self, signal: &[f64]) -> Vec<f64> {
        let mut state: Vec<[f64; 2]> = vec![[0.0; 2]; self.sections.len()];
        let mut output = signal.to_vec();
        
        for section in &self.sections {
            let [b0, b1, b2, a0, a1, a2] = *section;
            let [mut w0, mut w1] = state[0];
            
            for i in 0..output.len() {
                let x = output[i];
                let w2 = w1;
                w1 = w0;
                w0 = x - a1 / a0 * w1 - a2 / a0 * w2;
                output[i] = b0 / a0 * w0 + b1 / a0 * w1 + b2 / a0 * w2;
            }
            
            state[0] = [w0, w1];
        }
        
        output
    }
}

/// FIR filter design using window method
pub fn firwin(
    cutoff: f64,
    numtaps: usize,
    window_type: WindowType,
    sample_rate: f64,
) -> FilterCoeffs {
    let n = numtaps;
    let fc = cutoff / (sample_rate / 2.0);  // Normalized cutoff frequency
    
    let window = window_type.generate(n);
    let mut h = vec![0.0; n];
    let mid = n / 2;
    
    for i in 0..n {
        let x = i as f64 - mid as f64;
        if x.abs() < 1e-10 {
            h[i] = fc * 2.0;
        } else {
            h[i] = (2.0 * fc * PI * x).sin() / (PI * x);
        }
        h[i] *= window[i];
    }
    
    FilterCoeffs::new(h, vec![1.0])
}

/// FIR lowpass filter
pub fn fir_lowpass(cutoff: f64, numtaps: usize, sample_rate: f64) -> FilterCoeffs {
    firwin(cutoff, numtaps, WindowType::Hamming, sample_rate)
}

/// FIR highpass filter
pub fn fir_highpass(cutoff: f64, numtaps: usize, sample_rate: f64) -> FilterCoeffs {
    let lp = fir_lowpass(cutoff, numtaps, sample_rate);
    
    let mut b = lp.b;
    let n = b.len();
    let mid = n / 2;
    
    // Frequency inversion
    for h in &mut b {
        *h = -*h;
    }
    b[mid] += 1.0;
    
    FilterCoeffs::new(b, vec![1.0])
}

/// FIR bandpass filter
pub fn fir_bandpass(low: f64, high: f64, numtaps: usize, sample_rate: f64) -> FilterCoeffs {
    let n = numtaps;
    let fl = low / (sample_rate / 2.0);
    let fh = high / (sample_rate / 2.0);
    let fc = (fl + fh) / 2.0;
    let bw = (fh - fl) / 2.0;
    
    let window = WindowType::Hamming.generate(n);
    let mut h = vec![0.0; n];
    let mid = n / 2;
    
    for i in 0..n {
        let x = i as f64 - mid as f64;
        if x.abs() < 1e-10 {
            h[i] = 2.0 * bw;
        } else {
            let low_part = (2.0 * PI * fc * x).sin() / (PI * x);
            let high_part = (2.0 * PI * bw * x).sin() / (PI * x);
            h[i] = low_part * high_part * 2.0 / (fh - fl);
        }
        h[i] *= window[i];
    }
    
    FilterCoeffs::new(h, vec![1.0])
}

/// Butterworth filter design
pub fn butter(
    order: usize,
    cutoff: f64,
    filter_type: FilterType,
    sample_rate: f64,
) -> FilterCoeffs {
    // Get analog Butterworth prototype
    let (b_proto, a_proto) = butterworth_proto(order);
    
    // Warp cutoff frequency
    let wc = (2.0 * PI * cutoff / sample_rate).tan();
    
    // Transform to digital filter using bilinear transform
    let mut b = Vec::with_capacity(order + 1);
    let mut a = Vec::with_capacity(order + 1);
    
    let sum_a: f64 = a_proto.iter().sum();
    let sum_b: f64 = b_proto.iter().sum();
    
    // Simplified bilinear transform
    let k = match filter_type {
        FilterType::Lowpass => wc,
        FilterType::Highpass => 1.0 / wc,
        _ => wc,
    };
    
    for i in 0..=order {
        let ni = (order - i) as f64;
        b.push(b_proto.get(i).copied().unwrap_or(0.0) * k.powf(ni));
        a.push(a_proto.get(i).copied().unwrap_or(0.0) * k.powf(ni));
    }
    
    // Normalize
    let scale = b.iter().sum::<f64>() / a.iter().sum::<f64>();
    b.iter_mut().for_each(|x| *x *= scale);
    
    FilterCoeffs::new(b, a)
}

/// Get Butterworth prototype coefficients
fn butterworth_proto(order: usize) -> (Vec<f64>, Vec<f64>) {
    let mut b = vec![0.0; order + 1];
    let mut a = vec![0.0; order + 1];
    
    b[0] = 1.0;
    a[0] = 1.0;
    
    for i in 0..order {
        let theta = PI * (2.0 * i as f64 + order as f64 + 1.0) / (2.0 * order as f64);
        let c = (-theta).cos();
        
        // Update coefficients
        for j in (1..=i + 1).rev() {
            b[j] = b[j - 1] - c * b.get(j).copied().unwrap_or(0.0);
        }
        for j in (1..=i + 1).rev() {
            a[j] = a[j - 1] - c * a.get(j).copied().unwrap_or(0.0);
        }
    }
    
    (b, a)
}

/// Chebyshev Type I filter design
pub fn cheby1(
    order: usize,
    ripple_db: f64,
    cutoff: f64,
    filter_type: FilterType,
    sample_rate: f64,
) -> FilterCoeffs {
    let epsilon = ((10.0_f64.powf(ripple_db / 10.0) - 1.0)).sqrt();
    let wc = (2.0 * PI * cutoff / sample_rate).tan();
    
    // Simplified Chebyshev coefficients
    let mut b = vec![0.0; order + 1];
    let mut a = vec![1.0; order + 1];
    
    b[0] = 1.0;
    
    // Bilinear transform approximation
    for i in 0..=order {
        let ni = (order - i) as f64;
        b[i] = (wc / epsilon).powf(ni);
    }
    
    FilterCoeffs::new(b, a)
}

/// Elliptic filter design
pub fn ellip(
    order: usize,
    rp_db: f64,
    rs_db: f64,
    cutoff: f64,
    sample_rate: f64,
) -> FilterCoeffs {
    // Simplified elliptic filter (placeholder)
    butter(order, cutoff, FilterType::Lowpass, sample_rate)
}

/// Filter type
#[derive(Debug, Clone, Copy)]
pub enum FilterType {
    Lowpass,
    Highpass,
    Bandpass,
    Bandstop,
}

/// Apply a filter to a signal (direct form II transposed)
pub fn lfilter(coeffs: &FilterCoeffs, signal: &[f64]) -> Vec<f64> {
    let n = signal.len();
    let n_b = coeffs.b.len();
    let n_a = coeffs.a.len();
    let max_len = n_b.max(n_a);
    
    let mut output = vec![0.0; n];
    let mut state = vec![0.0; max_len];
    
    let a0 = coeffs.a.first().copied().unwrap_or(1.0);
    
    for i in 0..n {
        // Compute output
        let mut y = coeffs.b[0] / a0 * signal[i] + state[0];
        
        // Update state
        for j in 0..max_len - 1 {
            let bj = coeffs.b.get(j + 1).copied().unwrap_or(0.0);
            let aj = coeffs.a.get(j + 1).copied().unwrap_or(0.0);
            state[j] = bj / a0 * signal[i] - aj / a0 * y + state.get(j + 1).copied().unwrap_or(0.0);
        }
        
        output[i] = y;
    }
    
    output
}

/// Apply filter forward and backward (zero-phase filtering)
pub fn filtfilt(coeffs: &FilterCoeffs, signal: &[f64]) -> Vec<f64> {
    // Forward filter
    let forward = lfilter(coeffs, signal);
    
    // Reverse
    let reversed: Vec<f64> = forward.iter().rev().cloned().collect();
    
    // Backward filter
    let backward = lfilter(coeffs, &reversed);
    
    // Reverse again
    backward.iter().rev().cloned().collect()
}

/// Apply SOS filter with forward-backward
pub fn sosfiltfilt(sos: &SOSFilter, signal: &[f64]) -> Vec<f64> {
    let forward = sos.apply(signal);
    let reversed: Vec<f64> = forward.iter().rev().cloned().collect();
    let backward = sos.apply(&reversed);
    backward.iter().rev().cloned().collect()
}

/// Simple moving average filter
pub fn moving_average(signal: &[f64], window_size: usize) -> Vec<f64> {
    let n = signal.len();
    let mut output = vec![0.0; n];
    let half = window_size / 2;
    
    for i in 0..n {
        let start = i.saturating_sub(half);
        let end = (i + half + 1).min(n);
        let sum: f64 = signal[start..end].iter().sum();
        output[i] = sum / (end - start) as f64;
    }
    
    output
}

/// Exponential moving average
pub fn ema(signal: &[f64], alpha: f64) -> Vec<f64> {
    let n = signal.len();
    let mut output = vec![0.0; n];
    
    if n == 0 {
        return output;
    }
    
    output[0] = signal[0];
    for i in 1..n {
        output[i] = alpha * signal[i] + (1.0 - alpha) * output[i - 1];
    }
    
    output
}

// ============================================================================
// Convolution and Correlation
// ============================================================================

/// Linear convolution
pub fn convolve(signal: &[f64], kernel: &[f64]) -> Vec<f64> {
    let n = signal.len();
    let m = kernel.len();
    let mut result = vec![0.0; n + m - 1];
    
    for i in 0..n {
        for j in 0..m {
            result[i + j] += signal[i] * kernel[j];
        }
    }
    
    result
}

/// Circular convolution using FFT
pub fn fftconvolve(signal: &[f64], kernel: &[f64]) -> Vec<f64> {
    let n = signal.len();
    let m = kernel.len();
    let result_len = n + m - 1;
    let padded_len = result_len.next_power_of_two();
    
    // Pad signals
    let mut padded_signal = signal.to_vec();
    let mut padded_kernel = kernel.to_vec();
    padded_signal.resize(padded_len, 0.0);
    padded_kernel.resize(padded_len, 0.0);
    
    // FFT
    let fft_signal = fft(&padded_signal);
    let fft_kernel = fft(&padded_kernel);
    
    // Multiply
    let product: Vec<Complex> = fft_signal.iter()
        .zip(fft_kernel.iter())
        .map(|(&a, &b)| a * b)
        .collect();
    
    // IFFT
    let mut result = ifft(&product);
    result.truncate(result_len);
    
    result
}

/// Cross-correlation
pub fn correlate(signal1: &[f64], signal2: &[f64], mode: CorrMode) -> Vec<f64> {
    let n = signal1.len();
    let m = signal2.len();
    
    let result_len = match mode {
        CorrMode::Full => n + m - 1,
        CorrMode::Same => n.max(m),
        CorrMode::Valid => (n - m + 1).max(0),
    };
    
    let mut result = vec![0.0; result_len];
    
    match mode {
        CorrMode::Full => {
            for i in 0..n {
                for j in 0..m {
                    if i + j < result.len() {
                        result[i + j] += signal1[i] * signal2[m - 1 - j];
                    }
                }
            }
        }
        CorrMode::Same => {
            let offset = m / 2;
            for i in 0..n {
                for j in 0..m {
                    let idx = i + offset - m / 2;
                    if idx >= 0 && idx < result.len() {
                        result[idx] += signal1[i] * signal2[j];
                    }
                }
            }
        }
        CorrMode::Valid => {
            let start = m - 1;
            for i in start..n {
                for j in 0..m {
                    result[i - start] += signal1[i] * signal2[j];
                }
            }
        }
    }
    
    result
}

/// Correlation mode
#[derive(Debug, Clone, Copy)]
pub enum CorrMode {
    Full,
    Same,
    Valid,
}

/// Autocorrelation
pub fn autocorrelate(signal: &[f64], mode: CorrMode) -> Vec<f64> {
    correlate(signal, signal, mode)
}

// ============================================================================
// Wavelet Transform
// ============================================================================

/// Continuous Wavelet Transform
pub fn cwt(signal: &[f64], wavelet: &Wavelet, widths: &[f64]) -> Vec<Vec<f64>> {
    let n = signal.len();
    let n_scales = widths.len();
    let mut result = vec![vec![0.0; n]; n_scales];
    
    for (si, &width) in widths.iter().enumerate() {
        // Generate wavelet at this scale
        let wavelet_data = wavelet.generate(width, n);
        
        // Convolve
        let conv = correlate(signal, &wavelet_data, CorrMode::Full);
        
        // Extract center portion
        let start = conv.len() / 2 - n / 2;
        for i in 0..n {
            if start + i < conv.len() {
                result[si][i] = conv[start + i];
            }
        }
    }
    
    result
}

/// Inverse CWT (simplified)
pub fn icwt(cwt_data: &[Vec<f64>], widths: &[f64]) -> Vec<f64> {
    let n = cwt_data.first().map(|r| r.len()).unwrap_or(0);
    let n_scales = cwt_data.len();
    
    if n_scales == 0 || n == 0 {
        return vec![];
    }
    
    let mut result = vec![0.0; n];
    
    // Simple averaging of scales
    for i in 0..n {
        let mut sum = 0.0;
        for si in 0..n_scales {
            sum += cwt_data[si][i];
        }
        result[i] = sum / n_scales as f64;
    }
    
    result
}

/// Wavelet type
#[derive(Debug, Clone)]
pub enum Wavelet {
    Morlet { omega0: f64 },
    Ricker,
    MexicanHat,
    Daubechies { order: usize },
    Haar,
}

impl Wavelet {
    /// Generate wavelet function values
    pub fn generate(&self, scale: f64, n: usize) -> Vec<f64> {
        match self {
            Wavelet::Morlet { omega0 } => Self::morlet_wavelet(*omega0, scale, n),
            Wavelet::Ricker => Self::ricker_wavelet(scale, n),
            Wavelet::MexicanHat => Self::mexican_hat_wavelet(scale, n),
            Wavelet::Daubechies { order } => Self::daubechies_wavelet(*order, n),
            Wavelet::Haar => Self::haar_wavelet(n),
        }
    }

    fn morlet_wavelet(omega0: f64, scale: f64, n: usize) -> Vec<f64> {
        let t: Vec<f64> = ((0..n).map(|i| (i as f64 - n as f64 / 2.0) / scale).collect());
        let mut result = Vec::with_capacity(n);
        
        for &t_i in &t {
            let envelope = (-t_i.powi(2) / 2.0).exp();
            let carrier = (omega0 * t_i).cos() + (omega0 * t_i).sin();  // Complex exp approximation
            result.push(envelope * carrier);
        }
        
        result
    }

    fn ricker_wavelet(scale: f64, n: usize) -> Vec<f64> {
        let t: Vec<f64> = ((0..n).map(|i| (i as f64 - n as f64 / 2.0) / scale).collect());
        let mut result = Vec::with_capacity(n);
        
        for &t_i in &t {
            let t2 = t_i.powi(2);
            let denom = (1.0 - t2).powi(2);
            if denom.abs() > 1e-10 {
                result.push((1.0 - t2) * (-t2 / 2.0).exp() / denom * 2.0 / 3.0_f64.sqrt());
            } else {
                result.push(0.0);
            }
        }
        
        result
    }

    fn mexican_hat_wavelet(scale: f64, n: usize) -> Vec<f64> {
        // Mexican hat is second derivative of Gaussian = Ricker * constant
        Self::ricker_wavelet(scale, n)
    }

    fn daubechies_wavelet(order: usize, n: usize) -> Vec<f64> {
        // Simplified Daubechies wavelet
        let mut result = vec![0.0; n];
        let half = n / 2;
        
        // Approximation using simplified coefficients
        let coeffs = Self::daubechies_coeffs(order);
        
        for i in 0..half {
            for (j, &c) in coeffs.iter().enumerate() {
                if i * 2 + j < n {
                    result[i * 2 + j] += c;
                }
            }
        }
        
        result
    }

    fn daubechies_coeffs(order: usize) -> Vec<f64> {
        match order {
            1 => vec![0.70710678, 0.70710678],  // Haar
            2 => vec![0.48296291, 0.83651630, 0.22414387, -0.12940952],
            4 => vec![
                0.23037781, 0.71417857, 0.63088077, -0.02798377,
                -0.18703481, 0.03084138, 0.03288301, -0.01059740,
            ],
            _ => vec![0.5, 0.5],  // Fallback to Haar
        }
    }

    fn haar_wavelet(n: usize) -> Vec<f64> {
        let mut result = vec![0.0; n];
        let half = n / 2;
        
        for i in 0..half {
            result[i] = 1.0 / (half as f64).sqrt();
            result[i + half] = -1.0 / (half as f64).sqrt();
        }
        
        result
    }
}

/// Discrete Wavelet Transform (simplified Haar)
pub fn dwt(signal: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = signal.len() / 2;
    let mut approx = Vec::with_capacity(n);
    let mut detail = Vec::with_capacity(n);
    
    for i in 0..n {
        let s0 = signal[2 * i];
        let s1 = signal[2 * i + 1];
        approx.push((s0 + s1) / 2.0_f64.sqrt());
        detail.push((s0 - s1) / 2.0_f64.sqrt());
    }
    
    (approx, detail)
}

/// Inverse DWT
pub fn idwt(approx: &[f64], detail: &[f64]) -> Vec<f64> {
    let n = approx.len();
    let mut signal = vec![0.0; 2 * n];
    
    for i in 0..n {
        let a = approx[i] * 2.0_f64.sqrt();
        let d = detail[i] * 2.0_f64.sqrt();
        signal[2 * i] = (a + d) / 2.0;
        signal[2 * i + 1] = (a - d) / 2.0;
    }
    
    signal
}

// ============================================================================
// Audio Processing
// ============================================================================

/// Generate spectrogram data
pub fn make_spectrogram(signal: &[f64], window_size: usize, hop_size: usize) -> Vec<Vec<f64>> {
    spectrogram(signal, window_size, hop_size, WindowType::Hanning)
}

/// Compute MFCC features (simplified)
pub fn mfcc(signal: &[f64], sample_rate: f64, n_coeffs: usize) -> Vec<f64> {
    // Step 1: FFT
    let spectrum = rfft(signal);
    
    // Step 2: Power spectrum
    let power: Vec<f64> = spectrum.iter().map(|c| c.abs_sqr()).collect();
    
    // Step 3: Mel filterbank (simplified)
    let n_mels = 26.min(power.len());
    let mut mel_spec = vec![0.0; n_mels];
    let mel_bin_size = power.len() / n_mels;
    
    for m in 0..n_mels {
        let start = m * mel_bin_size;
        let end = ((m + 2) * mel_bin_size).min(power.len());
        mel_spec[m] = power[start..end].iter().sum::<f64>() / (end - start) as f64;
        mel_spec[m] = mel_spec[m].max(1e-10).ln();
    }
    
    // Step 4: DCT to get MFCCs
    let mut mfcc = vec![0.0; n_coeffs];
    for k in 0..n_coeffs {
        let mut sum = 0.0;
        for m in 0..n_mels {
            sum += mel_spec[m] * (PI * k as f64 * (m as f64 + 0.5) / n_mels as f64).cos();
        }
        mfcc[k] = sum;
    }
    
    mfcc
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Generate a sine wave
pub fn sine_wave(frequency: f64, duration: f64, sample_rate: f64) -> Vec<f64> {
    let n = (duration * sample_rate) as usize;
    (0..n)
        .map(|i| (2.0 * PI * frequency * i as f64 / sample_rate).sin())
        .collect()
}

/// Generate a cosine wave
pub fn cosine_wave(frequency: f64, duration: f64, sample_rate: f64) -> Vec<f64> {
    let n = (duration * sample_rate) as usize;
    (0..n)
        .map(|i| (2.0 * PI * frequency * i as f64 / sample_rate).cos())
        .collect()
}

/// Generate a square wave
pub fn square_wave(frequency: f64, duration: f64, sample_rate: f64) -> Vec<f64> {
    let n = (duration * sample_rate) as usize;
    (0..n)
        .map(|i| {
            let phase = (2.0 * PI * frequency * i as f64 / sample_rate).sin();
            if phase >= 0.0 { 1.0 } else { -1.0 }
        })
        .collect()
}

/// Generate a sawtooth wave
pub fn sawtooth_wave(frequency: f64, duration: f64, sample_rate: f64) -> Vec<f64> {
    let n = (duration * sample_rate) as usize;
    let period = sample_rate / frequency;
    (0..n)
        .map(|i| 2.0 * ((i as f64 / period) % 1.0) - 1.0)
        .collect()
}

/// Generate white noise
pub fn white_noise(n_samples: usize) -> Vec<f64> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    (0..n_samples).map(|_| rng.gen_range(-1.0..1.0)).collect()
}

/// Generate pink noise (1/f noise approximation)
pub fn pink_noise(n_samples: usize) -> Vec<f64> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    
    let mut white = vec![0.0; n_samples];
    for w in &mut white {
        *w = rng.gen_range(-1.0..1.0);
    }
    
    // Apply 1/f filter
    let b = vec![0.02, 0.05, 0.2];
    let a = vec![1.0, -1.5, 0.7];
    filtfilt(&FilterCoeffs::new(b, a), &white)
}

/// Generate brown noise (1/f^2 noise)
pub fn brown_noise(n_samples: usize) -> Vec<f64> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    
    let mut noise = vec![0.0; n_samples];
    noise[0] = rng.gen_range(-1.0..1.0);
    
    for i in 1..n_samples {
        noise[i] = 0.02 * rng.gen_range(-1.0..1.0) + 0.98 * noise[i - 1];
    }
    
    noise
}

/// Normalize signal to range [-1, 1]
pub fn normalize(signal: &[f64]) -> Vec<f64> {
    let max_val = signal.iter().map(|x| x.abs()).fold(0.0f64, f64::max);
    if max_val > 0.0 {
        signal.iter().map(|x| x / max_val).collect()
    } else {
        signal.to_vec()
    }
}

/// Resample signal to new sample rate
pub fn resample(signal: &[f64], orig_rate: f64, new_rate: f64) -> Vec<f64> {
    let ratio = new_rate / orig_rate;
    let new_len = ((signal.len() as f64) * ratio) as usize;
    let mut result = Vec::with_capacity(new_len);
    
    for i in 0..new_len {
        let src_idx = i as f64 / ratio;
        let src_idx_floor = src_idx as usize;
        let src_idx_ceil = (src_idx_floor + 1).min(signal.len() - 1);
        let frac = src_idx - src_idx_floor as f64;
        
        let val = signal[src_idx_floor] * (1.0 - frac) + signal[src_idx_ceil] * frac;
        result.push(val);
    }
    
    result
}

/// Pad signal to desired length
pub fn pad_signal(signal: &[f64], length: usize, mode: PadMode) -> Vec<f64> {
    let n = signal.len();
    if n >= length {
        return signal[..length.min(n)].to_vec();
    }
    
    let mut result = signal.to_vec();
    let pad_len = length - n;
    
    match mode {
        PadMode::Constant(value) => {
            for _ in 0..pad_len {
                result.push(value);
            }
        }
        PadMode::Edge => {
            let last = *signal.last().unwrap_or(&0.0);
            for _ in 0..pad_len {
                result.push(last);
            }
        }
        PadMode::Reflect => {
            for _ in 0..pad_len {
                let idx = result.len();
                if idx > 0 {
                    result.push(result[idx - 1]);
                }
            }
        }
        PadMode::Symmetric => {
            for _ in 0..pad_len {
                result.push(result[result.len() - pad_len]);
            }
        }
    }
    
    result
}

/// Padding mode
#[derive(Debug, Clone, Copy)]
pub enum PadMode {
    Constant(f64),
    Edge,
    Reflect,
    Symmetric,
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_complex_operations() {
        let a = Complex::new(1.0, 2.0);
        let b = Complex::new(3.0, 4.0);
        let c = a + b;
        assert!((c.re - 4.0).abs() < 1e-6);
        assert!((c.im - 6.0).abs() < 1e-6);
    }

    #[test]
    fn test_complex_multiplication() {
        let a = Complex::new(1.0, 2.0);
        let b = Complex::new(3.0, 4.0);
        let c = a * b;
        assert!((c.re - (-5.0)).abs() < 1e-6);
        assert!((c.im - 10.0).abs() < 1e-6);
    }

    #[test]
    fn test_fft() {
        let signal = vec![1.0, 2.0, 3.0, 4.0];
        let spectrum = fft(&signal);
        assert_eq!(spectrum.len(), 4);
    }

    #[test]
    fn test_rfft() {
        let signal = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let spectrum = rfft(&signal);
        assert_eq!(spectrum.len(), 5);  // n/2 + 1
    }

    #[test]
    fn test_ifft() {
        let signal = vec![1.0, 2.0, 3.0, 4.0];
        let spectrum = fft(&signal);
        let recovered = ifft(&spectrum);
        
        for (a, b) in signal.iter().zip(recovered.iter()) {
            assert!((a - b).abs() < 1e-6);
        }
    }

    #[test]
    fn test_convolve() {
        let signal = vec![1.0, 2.0, 3.0];
        let kernel = vec![0.5, 0.5];
        let result = convolve(&signal, &kernel);
        assert_eq!(result.len(), 4);
        assert!((result[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_moving_average() {
        let signal = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let result = moving_average(&signal, 3);
        assert_eq!(result.len(), 5);
    }

    #[test]
    fn test_ema() {
        let signal = vec![1.0, 2.0, 3.0, 4.0];
        let result = ema(&signal, 0.5);
        assert_eq!(result.len(), 4);
    }

    #[test]
    fn test_sine_wave() {
        let wave = sine_wave(440.0, 0.01, 1000.0);
        assert!(!wave.is_empty());
    }

    #[test]
    fn test_white_noise() {
        let noise = white_noise(100);
        assert_eq!(noise.len(), 100);
    }

    #[test]
    fn test_window_generation() {
        let hamming = WindowType::Hamming.generate(100);
        assert_eq!(hamming.len(), 100);
        
        let hanning = WindowType::Hanning.generate(100);
        assert_eq!(hanning.len(), 100);
    }

    #[test]
    fn test_wavelet_morlet() {
        let wavelet = Wavelet::Morlet { omega0: 5.0 };
        let data = wavelet.generate(1.0, 100);
        assert_eq!(data.len(), 100);
    }

    #[test]
    fn test_wavelet_ricker() {
        let wavelet = Wavelet::Ricker;
        let data = wavelet.generate(1.0, 100);
        assert_eq!(data.len(), 100);
    }

    #[test]
    fn test_dwt() {
        let signal: Vec<f64> = (0..8).map(|i| i as f64).collect();
        let (approx, detail) = dwt(&signal);
        assert_eq!(approx.len(), 4);
        assert_eq!(detail.len(), 4);
    }

    #[test]
    fn test_stft() {
        let signal = sine_wave(440.0, 0.1, 1000.0);
        let spectra = stft(&signal, 256, 128, WindowType::Hanning);
        assert!(!spectra.is_empty());
    }

    #[test]
    fn test_normalize() {
        let signal = vec![2.0, -3.0, 1.0];
        let normalized = normalize(&signal);
        let max = normalized.iter().map(|x| x.abs()).fold(0.0f64, f64::max);
        assert!((max - 1.0).abs() < 1e-6);
    }
}
