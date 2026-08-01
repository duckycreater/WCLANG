// src/data/statistics.rs
//! Statistics Module for WClang
//! 
//! Provides statistical functions and probability distributions:
//! - Descriptive statistics (mean, median, mode, std, variance, skewness, kurtosis)
//! - Hypothesis testing (t-test, chi-square, KS-test, Mann-Whitney, correlation)
//! - Probability distributions (Normal, Uniform, Exponential, Gamma, Beta, Chi2, t, F, Poisson, Binomial, Bernoulli)
//! - Resampling methods (Bootstrap, Jackknife, Permutation test)
//! - Regression (Linear, Logistic, Multiple)

use std::f64::consts::PI;

// ============================================================================
// Descriptive Statistics
// ============================================================================

/// Calculate mean of a dataset
pub fn mean(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    data.iter().sum::<f64>() / data.len() as f64
}

/// Calculate median of a dataset
pub fn median(data: &mut [f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    data.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mid = data.len() / 2;
    if data.len() % 2 == 0 {
        (data[mid - 1] + data[mid]) / 2.0
    } else {
        data[mid]
    }
}

/// Calculate mode of a dataset
pub fn mode(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    // Convert to integers for counting (rounded values)
    let mut rounded: Vec<i64> = data.iter().map(|&x| (x * 1000.0) as i64).collect();
    let mut counts = std::collections::HashMap::new();
    for &x in &rounded {
        *counts.entry(x).or_insert(0) += 1;
    }
    counts
        .into_iter()
        .max_by_key(|&(_, count)| count)
        .map(|(x, _)| x as f64 / 1000.0)
        .unwrap_or(f64::NAN)
}

/// Calculate variance (sample variance)
pub fn variance(data: &[f64]) -> f64 {
    if data.len() < 2 {
        return f64::NAN;
    }
    let m = mean(data);
    let sum_sq: f64 = data.iter().map(|x| (x - m).powi(2)).sum();
    sum_sq / (data.len() - 1) as f64
}

/// Calculate population variance
pub fn population_variance(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    let m = mean(data);
    let sum_sq: f64 = data.iter().map(|x| (x - m).powi(2)).sum();
    sum_sq / data.len() as f64
}

/// Calculate standard deviation (sample)
pub fn std_dev(data: &[f64]) -> f64 {
    variance(data).sqrt()
}

/// Calculate population standard deviation
pub fn pop_std_dev(data: &[f64]) -> f64 {
    population_variance(data).sqrt()
}

/// Calculate covariance
pub fn covariance(x: &[f64], y: &[f64]) -> f64 {
    if x.len() != y.len() || x.len() < 2 {
        return f64::NAN;
    }
    let mx = mean(x);
    let my = mean(y);
    let n = x.len() as f64;
    x.iter()
        .zip(y.iter())
        .map(|(&xi, &yi)| (xi - mx) * (yi - my))
        .sum::<f64>()
        / (n - 1.0)
}

/// Calculate correlation coefficient (Pearson)
pub fn correlation(x: &[f64], y: &[f64]) -> f64 {
    let cov = covariance(x, y);
    let sx = std_dev(x);
    let sy = std_dev(y);
    if sx == 0.0 || sy == 0.0 {
        return f64::NAN;
    }
    cov / (sx * sy)
}

/// Calculate Spearman rank correlation
pub fn spearman_correlation(x: &[f64], y: &[f64]) -> f64 {
    if x.len() != y.len() || x.len() < 2 {
        return f64::NAN;
    }
    
    let ranks_x = rank_data(x);
    let ranks_y = rank_data(y);
    
    correlation(&ranks_x, &ranks_y)
}

/// Rank data (average rank for ties)
fn rank_data(data: &[f64]) -> Vec<f64> {
    let n = data.len();
    let mut indexed: Vec<(usize, f64)> = data.iter().enumerate().map(|(i, &v)| (i, v)).collect();
    indexed.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    
    let mut ranks = vec![0.0; n];
    let mut i = 0;
    
    while i < n {
        let mut j = i;
        while j < n && indexed[j].1 == indexed[i].1 {
            j += 1;
        }
        // Average rank for ties
        let avg_rank = (i + j + 1) as f64 / 2.0;
        for k in i..j {
            ranks[indexed[k].0] = avg_rank;
        }
        i = j;
    }
    
    ranks
}

/// Calculate quantiles
pub fn quantile(data: &mut [f64], q: f64) -> f64 {
    if data.is_empty() || q < 0.0 || q > 1.0 {
        return f64::NAN;
    }
    data.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let pos = q * (data.len() - 1) as f64;
    let idx = pos as usize;
    let frac = pos - idx as f64;
    if idx + 1 < data.len() {
        data[idx] * (1.0 - frac) + data[idx + 1] * frac
    } else {
        data[idx]
    }
}

/// Calculate IQR (Interquartile Range)
pub fn iqr(data: &mut [f64]) -> f64 {
    quantile(data, 0.75) - quantile(data, 0.25)
}

/// Calculate five-number summary
pub fn five_number_summary(data: &mut [f64]) -> (f64, f64, f64, f64, f64) {
    let min_val = data.iter().cloned().fold(f64::INFINITY, f64::min);
    let q1 = quantile(data, 0.25);
    let med = median(data);
    let q3 = quantile(data, 0.75);
    let max_val = data.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    (min_val, q1, med, q3, max_val)
}

/// Calculate skewness
pub fn skewness(data: &[f64]) -> f64 {
    if data.len() < 3 {
        return f64::NAN;
    }
    let m = mean(data);
    let s = std_dev(data);
    if s == 0.0 {
        return f64::NAN;
    }
    let n = data.len() as f64;
    let sum: f64 = data.iter().map(|x| ((x - m) / s).powi(3)).sum();
    n / ((n - 1.0) * (n - 2.0)) * sum
}

/// Calculate kurtosis (excess kurtosis)
pub fn kurtosis(data: &[f64]) -> f64 {
    if data.len() < 4 {
        return f64::NAN;
    }
    let m = mean(data);
    let s = std_dev(data);
    if s == 0.0 {
        return f64::NAN;
    }
    let n = data.len() as f64;
    let sum: f64 = data.iter().map(|x| ((x - m) / s).powi(4)).sum();
    let k = (n * (n + 1.0)) / ((n - 1.0) * (n - 2.0) * (n - 3.0)) * sum;
    let corr = 3.0 * (n - 1.0).powi(2) / ((n - 2.0) * (n - 3.0));
    k - corr
}

/// Calculate percentile
pub fn percentile(data: &mut [f64], p: f64) -> f64 {
    quantile(data, p / 100.0)
}

/// Calculate range
pub fn range(data: &[f64]) -> f64 {
    if data.is_empty() {
        return f64::NAN;
    }
    let min = data.iter().cloned().fold(f64::INFINITY, f64::min);
    let max = data.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    max - min
}

/// Coefficient of variation
pub fn coefficient_of_variation(data: &[f64]) -> f64 {
    let m = mean(data);
    if m == 0.0 {
        return f64::NAN;
    }
    std_dev(data) / m.abs()
}

// ============================================================================
// Summary Statistics
// ============================================================================

/// Summary statistics
#[derive(Debug, Clone)]
pub struct SummaryStats {
    pub count: usize,
    pub mean: f64,
    pub std: f64,
    pub min: f64,
    pub q25: f64,
    pub median: f64,
    pub q75: f64,
    pub max: f64,
    pub skewness: f64,
    pub kurtosis: f64,
    pub variance: f64,
    pub range: f64,
    pub iqr: f64,
}

impl SummaryStats {
    pub fn from_data(data: &mut [f64]) -> Self {
        let count = data.len();
        let mean = mean(data);
        let std = std_dev(data);
        let variance = variance(data);
        let min = *data.iter().min_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&f64::NAN);
        let max = *data.iter().max_by(|a, b| a.partial_cmp(b).unwrap()).unwrap_or(&f64::NAN);
        let q25 = quantile(data, 0.25);
        let median = median(data);
        let q75 = quantile(data, 0.75);
        let skew = skewness(data);
        let kurt = kurtosis(data);
        
        SummaryStats {
            count,
            mean,
            std,
            min,
            q25,
            median,
            q75,
            max,
            skewness: skew,
            kurtosis: kurt,
            variance,
            range: max - min,
            iqr: q75 - q25,
        }
    }
}

impl std::fmt::Display for SummaryStats {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "Summary Statistics:")?;
        writeln!(f, "  Count: {}", self.count)?;
        writeln!(f, "  Mean: {:.6}", self.mean)?;
        writeln!(f, "  Std Dev: {:.6}", self.std)?;
        writeln!(f, "  Min: {:.6}", self.min)?;
        writeln!(f, "  25%: {:.6}", self.q25)?;
        writeln!(f, "  Median: {:.6}", self.median)?;
        writeln!(f, "  75%: {:.6}", self.q75)?;
        writeln!(f, "  Max: {:.6}", self.max)?;
        writeln!(f, "  Skewness: {:.6}", self.skewness)?;
        writeln!(f, "  Kurtosis: {:.6}", self.kurtosis)
    }
}

// ============================================================================
// Probability Distributions
// ============================================================================

/// Uniform distribution
#[derive(Debug, Clone)]
pub struct Uniform {
    pub min: f64,
    pub max: f64,
}

impl Uniform {
    pub fn new(min: f64, max: f64) -> Self {
        Uniform { min, max }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        if x >= self.min && x <= self.max {
            1.0 / (self.max - self.min)
        } else {
            0.0
        }
    }
    
    pub fn cdf(&self, x: f64) -> f64 {
        if x < self.min {
            0.0
        } else if x > self.max {
            1.0
        } else {
            (x - self.min) / (self.max - self.min)
        }
    }
    
    pub fn sample(&self) -> f64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        self.min + rng.gen::<f64>() * (self.max - self.min)
    }

    pub fn mean(&self) -> f64 {
        (self.min + self.max) / 2.0
    }

    pub fn variance(&self) -> f64 {
        (self.max - self.min).powi(2) / 12.0
    }
}

/// Normal (Gaussian) distribution
#[derive(Debug, Clone)]
pub struct Normal {
    pub mean: f64,
    pub std: f64,
}

impl Normal {
    pub fn new(mean: f64, std: f64) -> Self {
        Normal { mean, std }
    }
    
    /// Create standard normal distribution
    pub fn standard() -> Self {
        Normal { mean: 0.0, std: 1.0 }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        let z = (x - self.mean) / self.std;
        (-0.5 * z * z).exp() / (self.std * (2.0 * PI).sqrt())
    }
    
    pub fn cdf(&self, x: f64) -> f64 {
        // Approximation using error function
        let z = (x - self.mean) / (self.std * std::f64::consts::SQRT_2);
        Self::erfc_approx(-z) / 2.0
    }

    /// Complementary CDF
    pub fn cdfc(&self, x: f64) -> f64 {
        1.0 - self.cdf(x)
    }
    
    /// Inverse CDF (quantile function) - approximation
    pub fn inv_cdf(&self, p: f64) -> f64 {
        if p <= 0.0 { return f64::NEG_INFINITY; }
        if p >= 1.0 { return f64::INFINITY; }
        
        // Rational approximation for standard normal
        let p = if p > 0.5 { 1.0 - p } else { p };
        let t = (-2.0 * p.ln()).sqrt();
        
        let c0 = 2.515517_f64;
        let c1 = 0.802853_f64;
        let c2 = 0.010328_f64;
        let d1 = 1.432788_f64;
        let d2 = 0.189269_f64;
        let d3 = 0.001308_f64;
        
        let z = t - (c0 + c1 * t + c2 * t * t) / (1.0 + d1 * t + d2 * t * t + d3 * t * t * t);
        
        self.mean + z * self.std
    }
    
    /// Error function approximation
    fn erfc_approx(x: f64) -> f64 {
        // Approximation from Numerical Recipes
        let t = 1.0 / (1.0 + 0.5 * x.abs());
        let tau = t * (-x * x - 1.26551223_f64 
            + t * (1.00002368_f64 
            + t * (0.37409196_f64 
            + t * (0.09678418_f64 
            + t * (-0.18628806_f64 
            + t * (0.27886807_f64 
            + t * (-1.13520398_f64 
            + t * (1.48851587_f64 
            + t * (-0.82215223_f64 
            + t * 0.17087277_f64)))))))));
        if x >= 0.0 { tau } else { 2.0 - tau }
    }
    
    pub fn sample(&self) -> f64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        // Box-Muller transform
        let u1: f64 = rng.gen();
        let u2: f64 = rng.gen();
        let z = (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos();
        self.mean + z * self.std
    }

    pub fn mean(&self) -> f64 {
        self.mean
    }

    pub fn variance(&self) -> f64 {
        self.std.powi(2)
    }
}

/// Exponential distribution
#[derive(Debug, Clone)]
pub struct Exponential {
    pub lambda: f64,
}

impl Exponential {
    pub fn new(lambda: f64) -> Self {
        Exponential { lambda: lambda.abs() }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else {
            self.lambda * (-self.lambda * x).exp()
        }
    }
    
    pub fn cdf(&self, x: f64) -> f64 {
        if x < 0.0 {
            0.0
        } else {
            1.0 - (-self.lambda * x).exp()
        }
    }
    
    pub fn sample(&self) -> f64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let u: f64 = rng.gen();
        -(1.0 / self.lambda) * (1.0 - u).ln()
    }

    pub fn mean(&self) -> f64 {
        1.0 / self.lambda
    }

    pub fn variance(&self) -> f64 {
        1.0 / self.lambda.powi(2)
    }
}

/// Gamma distribution
#[derive(Debug, Clone)]
pub struct Gamma {
    pub shape: f64,  // alpha
    pub scale: f64,  // theta (1/rate beta)
}

impl Gamma {
    pub fn new(shape: f64, scale: f64) -> Self {
        Gamma { shape: shape.abs(), scale: scale.abs() }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            let g = Self::gamma(self.shape);
            if g == 0.0 { return 0.0; }
            (x / self.scale).powi(2) * (-x / self.scale).exp() / (self.scale * g)
        }
    }
    
    pub fn cdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            Self::incomplete_gamma(self.shape, x / self.scale)
        }
    }
    
    pub fn sample(&self) -> f64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        
        if self.shape < 1.0 {
            let u: f64 = rng.gen();
            return self.sample() * u.powf(1.0 / self.shape);
        }
        
        let d = self.shape - 1.0 / 3.0;
        let c = 1.0 / (9.0 * d).sqrt();
        
        loop {
            let x: f64 = rng.gen::<f64>();
            let v = 1.0 + c * (x * 2.0 - 1.0);
            if v <= 0.0 { continue; }
            
            let v = v.powi(3);
            let u: f64 = rng.gen();
            
            if u < 1.0 - 0.0331 * (x.powi(2) + x.powi(4)) {
                return d * v * self.scale;
            }
            
            if v.ln() < x.powi(2) / 2.0 + d * (1.0 - v + v.ln()) {
                return d * v * self.scale;
            }
        }
    }

    pub fn mean(&self) -> f64 {
        self.shape * self.scale
    }

    pub fn variance(&self) -> f64 {
        self.shape * self.scale.powi(2)
    }

    fn gamma(x: f64) -> f64 {
        // Lanczos approximation
        if x <= 0.0 { return 0.0; }
        if x < 1.0 { return Self::gamma(x + 1.0) / x; }
        
        let g = 7.0;
        let c = [0.99999999999980993_f64, 676.5203681218851_f64, -1259.1392167224028_f64,
            771.32342877765313_f64, -176.61502916214059_f64, 12.507343278686905_f64,
            -0.13857109526572012_f64, 9.9843695780195716e-6_f64, 1.5056327351493116e-7_f64];
        
        let mut sum = c[0];
        for i in 1..(g as usize + 2) {
            sum += c[i] / (x + i as f64);
        }
        
        let t = x + g - 0.5;
        (2.0 * PI).sqrt() * t.powf(x + 0.5) * (-t).exp() * sum
    }

    fn incomplete_gamma(a: f64, x: f64) -> f64 {
        // Series expansion for small x, continued fraction for large x
        if x < 0.0 { return 0.0; }
        if x == 0.0 { return 0.0; }
        
        if x < a + 1.0 {
            // Series
            let mut sum = 1.0 / a;
            let mut term = 1.0 / a;
            for n in 1..100 {
                term *= x / (a + n as f64);
                sum += term;
                if term.abs() < 1e-10 { break; }
            }
            return sum * (-x).exp() * Self::gamma(a).powf(-1.0) * x.powf(a);
        } else {
            // Continued fraction
            let mut f = 1.0;
            let mut c = 1.0;
            let mut d = 1.0 / (x + 1.0 - a);
            let mut h = d;
            
            for i in 1..100 {
                let an = -i as f64 * (i as f64 - a);
                let bn = x + 2.0 * i as f64 + 1.0 - a;
                d = bn + an * d;
                if d.abs() < 1e-30 { d = 1e-30; }
                c = bn + an / c;
                if c.abs() < 1e-30 { c = 1e-30; }
                d = 1.0 / d;
                let del = d * c;
                h *= del;
                if del.abs() < 1e-10 { break; }
            }
            
            return 1.0 - Self::gamma(a).powf(-1.0) * (-x).exp() * x.powf(a) * h;
        }
    }
}

/// Beta distribution
#[derive(Debug, Clone)]
pub struct Beta {
    pub alpha: f64,
    pub beta: f64,
}

impl Beta {
    pub fn new(alpha: f64, beta: f64) -> Self {
        Beta { alpha: alpha.abs(), beta: beta.abs() }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 || x >= 1.0 {
            0.0
        } else {
            let g_ab = Gamma::gamma(self.alpha + self.beta);
            let g_a = Gamma::gamma(self.alpha);
            let g_b = Gamma::gamma(self.beta);
            if g_ab == 0.0 || g_a == 0.0 || g_b == 0.0 { return 0.0; }
            
            x.powf(self.alpha - 1.0) * (1.0 - x).powf(self.beta - 1.0) * g_ab / (g_a * g_b)
        }
    }
    
    pub fn sample(&self) -> f64 {
        let x = Gamma::new(self.alpha, 1.0).sample();
        let y = Gamma::new(self.beta, 1.0).sample();
        x / (x + y)
    }

    pub fn mean(&self) -> f64 {
        self.alpha / (self.alpha + self.beta)
    }

    pub fn variance(&self) -> f64 {
        let ab = self.alpha + self.beta;
        self.alpha * self.beta / (ab.powi(2) * (ab + 1.0))
    }
}

/// Chi-squared distribution
#[derive(Debug, Clone)]
pub struct ChiSquared {
    pub df: f64,
}

impl ChiSquared {
    pub fn new(df: f64) -> Self {
        ChiSquared { df: df.abs() }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            Gamma::new(self.df / 2.0, 2.0).pdf(x)
        }
    }
    
    pub fn cdf(&self, x: f64) -> f64 {
        Gamma::new(self.df / 2.0, 2.0).cdf(x)
    }
    
    pub fn sample(&self) -> f64 {
        Gamma::new(self.df / 2.0, 2.0).sample()
    }

    pub fn mean(&self) -> f64 {
        self.df
    }

    pub fn variance(&self) -> f64 {
        2.0 * self.df
    }
}

/// Student's t-distribution
#[derive(Debug, Clone)]
pub struct TDist {
    pub df: f64,
}

impl TDist {
    pub fn new(df: f64) -> Self {
        TDist { df: df.abs() }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        let g_ab = Gamma::gamma((self.df + 1.0) / 2.0);
        let g_a = Gamma::gamma(self.df / 2.0);
        if g_ab == 0.0 || g_a == 0.0 { return 0.0; }
        
        let coef = g_ab / (g_a * (self.df * PI).sqrt());
        coef * (1.0 + x * x / self.df).powf(-(self.df + 1.0) / 2.0)
    }
    
    pub fn cdf(&self, x: f64) -> f64 {
        let h = self.df / 2.0;
        let g_h = Gamma::gamma(h);
        let g_hh = Gamma::gamma(h + 0.5);
        if g_h == 0.0 || g_hh == 0.0 { return 0.5; }
        
        // Regularized incomplete beta function
        let z = self.df / (self.df + x * x);
        let incomplete = Self::incomplete_beta(h + 0.5, 0.5, z);
        
        if x >= 0.0 {
            1.0 - 0.5 * incomplete
        } else {
            0.5 * incomplete
        }
    }
    
    fn incomplete_beta(a: f64, b: f64, x: f64) -> f64 {
        // Simplified beta incomplete function
        if x == 0.0 { return 0.0; }
        if x == 1.0 { return 1.0; }
        
        let mut sum = 0.0;
        let mut term = 1.0;
        
        for n in 0..100 {
            term *= (a + n as f64) / (a + b + n as f64) * x;
            sum += term / (a + n as f64 + 1.0);
            if term.abs() < 1e-10 { break; }
        }
        
        sum * x.powf(a)
    }
    
    pub fn sample(&self) -> f64 {
        let normal = Normal::new(0.0, 1.0);
        let chi = ChiSquared::new(self.df).sample();
        normal.sample() / (chi / self.df).sqrt()
    }

    pub fn mean(&self) -> f64 {
        if self.df > 1.0 { 0.0 } else { f64::NAN }
    }

    pub fn variance(&self) -> f64 {
        if self.df > 2.0 { 
            self.df / (self.df - 2.0) 
        } else {
            f64::INFINITY
        }
    }

    /// Inverse CDF (quantile function) - approximation using Newton-Raphson
    pub fn inv_cdf(&self, p: f64) -> f64 {
        if p <= 0.0 { return f64::NEG_INFINITY; }
        if p >= 1.0 { return f64::INFINITY; }
        
        // Use normal approximation for large df, Newton-Raphson refinement
        let df = self.df;
        
        // Initial guess using normal approximation
        let mut x = if p < 0.5 {
            -Normal::standard().inv_cdf(p)
        } else {
            Normal::standard().inv_cdf(1.0 - p)
        };
        
        // Newton-Raphson iteration to refine
        for _ in 0..20 {
            let cdf_x = self.cdf(x);
            let diff = cdf_x - p;
            if diff.abs() < 1e-10 {
                break;
            }
            
            // pdf derivative (approximate)
            let pdf_x = self.pdf(x);
            if pdf_x.abs() < 1e-12 {
                break;
            }
            
            x -= diff / pdf_x;
        }
        
        x
    }
}

/// F-distribution
#[derive(Debug, Clone)]
pub struct FDist {
    pub df1: f64,
    pub df2: f64,
}

impl FDist {
    pub fn new(df1: f64, df2: f64) -> Self {
        FDist { df1: df1.abs(), df2: df2.abs() }
    }
    
    pub fn pdf(&self, x: f64) -> f64 {
        if x <= 0.0 {
            0.0
        } else {
            let g_ab = Gamma::gamma((self.df1 + self.df2) / 2.0);
            let g_a = Gamma::gamma(self.df1 / 2.0);
            let g_b = Gamma::gamma(self.df2 / 2.0);
            if g_ab == 0.0 || g_a == 0.0 || g_b == 0.0 { return 0.0; }
            
            let coef = (self.df1 / self.df2).powf(self.df1 / 2.0) * g_ab / (g_a * g_b);
            coef * x.powf(self.df1 / 2.0 - 1.0) / (1.0 + self.df1 * x / self.df2).powf((self.df1 + self.df2) / 2.0)
        }
    }
    
    pub fn sample(&self) -> f64 {
        let chi1 = ChiSquared::new(self.df1).sample();
        let chi2 = ChiSquared::new(self.df2).sample();
        (chi1 / self.df1) / (chi2 / self.df2)
    }

    pub fn mean(&self) -> f64 {
        if self.df2 > 2.0 { self.df2 / (self.df2 - 2.0) } else { f64::NAN }
    }

    pub fn variance(&self) -> f64 {
        if self.df2 > 4.0 {
            2.0 * self.df2.powi(2) * (self.df1 + self.df2 - 2.0) / 
            (self.df1 * (self.df2 - 2.0).powi(2) * (self.df2 - 4.0))
        } else {
            f64::INFINITY
        }
    }
}

/// Binomial distribution
#[derive(Debug, Clone)]
pub struct Binomial {
    pub n: u64,
    pub p: f64,
}

impl Binomial {
    pub fn new(n: u64, p: f64) -> Self {
        Binomial { n, p: p.clamp(0.0, 1.0) }
    }
    
    pub fn pmf(&self, k: u64) -> f64 {
        if k > self.n {
            return 0.0;
        }
        binomial_coef(self.n, k) * self.p.powi(k as i32) * (1.0 - self.p).powi((self.n - k) as i32)
    }
    
    pub fn cdf(&self, k: u64) -> f64 {
        (0..=k).map(|i| self.pmf(i)).sum()
    }
    
    pub fn sample(&self) -> u64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let u: f64 = rng.gen();
        let mut cum_prob = 0.0;
        
        for k in 0..=self.n {
            cum_prob += self.pmf(k);
            if u < cum_prob {
                return k;
            }
        }
        self.n
    }

    pub fn mean(&self) -> f64 {
        self.n as f64 * self.p
    }

    pub fn variance(&self) -> f64 {
        self.n as f64 * self.p * (1.0 - self.p)
    }
}

/// Bernoulli distribution
#[derive(Debug, Clone)]
pub struct Bernoulli {
    pub p: f64,
}

impl Bernoulli {
    pub fn new(p: f64) -> Self {
        Bernoulli { p: p.clamp(0.0, 1.0) }
    }
    
    pub fn pmf(&self, k: u64) -> f64 {
        match k {
            0 => 1.0 - self.p,
            1 => self.p,
            _ => 0.0,
        }
    }
    
    pub fn cdf(&self, k: u64) -> f64 {
        match k {
            0 => 1.0 - self.p,
            i if i >= 1 => 1.0,
            _ => 0.0,
        }
    }
    
    pub fn sample(&self) -> u64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        if rng.gen::<f64>() < self.p { 1 } else { 0 }
    }

    pub fn mean(&self) -> f64 {
        self.p
    }

    pub fn variance(&self) -> f64 {
        self.p * (1.0 - self.p)
    }
}

/// Poisson distribution
#[derive(Debug, Clone)]
pub struct Poisson {
    pub lambda: f64,
}

impl Poisson {
    pub fn new(lambda: f64) -> Self {
        Poisson { lambda: lambda.abs() }
    }
    
    pub fn pmf(&self, k: u64) -> f64 {
        if self.lambda == 0.0 && k == 0 {
            return 1.0;
        }
        let factorial = (1..=k.max(1)).product::<u64>() as f64;
        self.lambda.powi(k as i32) * (-self.lambda).exp() / factorial
    }
    
    pub fn cdf(&self, k: u64) -> f64 {
        (0..=k).map(|i| self.pmf(i)).sum()
    }
    
    pub fn sample(&self) -> u64 {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        
        // Inverse transform sampling
        let u: f64 = rng.gen();
        let mut cum_prob = 0.0;
        
        for k in 0..1000 {
            cum_prob += self.pmf(k);
            if u < cum_prob {
                return k;
            }
        }
        0
    }

    pub fn mean(&self) -> f64 {
        self.lambda
    }

    pub fn variance(&self) -> f64 {
        self.lambda
    }
}

// ============================================================================
// Hypothesis Testing
// ============================================================================

/// T-test result
#[derive(Debug)]
pub struct TTestResult {
    pub t_statistic: f64,
    pub p_value: f64,
    pub df: f64,
    pub significant: bool,
    pub confidence_interval: (f64, f64),
}

/// Perform a one-sample t-test
pub fn t_test_one_sample(sample: &[f64], mu0: f64) -> TTestResult {
    let n = sample.len() as f64;
    let m = mean(sample);
    let s = std_dev(sample);
    
    if s == 0.0 || n < 2.0 {
        return TTestResult {
            t_statistic: f64::NAN,
            p_value: 1.0,
            df: n - 1.0,
            significant: false,
            confidence_interval: (f64::NAN, f64::NAN),
        };
    }
    
    let se = s / n.sqrt();
    let t = (m - mu0) / se;
    let df = n - 1.0;
    
    // Approximate p-value using normal approximation for large df
    let p = 2.0 * (1.0 - Normal::standard().cdf(t.abs()));
    
    // 95% confidence interval
    let t_crit = TDist::new(df).inv_cdf(0.975);
    let ci = (m - t_crit * se, m + t_crit * se);
    
    TTestResult {
        t_statistic: t,
        p_value: p,
        df,
        significant: p < 0.05,
        confidence_interval: ci,
    }
}

/// Perform a two-sample t-test (Welch's t-test)
pub fn t_test_two_sample(sample1: &[f64], sample2: &[f64]) -> TTestResult {
    let n1 = sample1.len() as f64;
    let n2 = sample2.len() as f64;
    let m1 = mean(sample1);
    let m2 = mean(sample2);
    let v1 = variance(sample1);
    let v2 = variance(sample2);
    
    let se = (v1 / n1 + v2 / n2).sqrt();
    if se == 0.0 {
        return TTestResult {
            t_statistic: f64::NAN,
            p_value: 1.0,
            df: n1 + n2 - 2.0,
            significant: false,
            confidence_interval: (f64::NAN, f64::NAN),
        };
    }
    
    let t = (m1 - m2) / se;
    let df = (v1 / n1 + v2 / n2).powi(2) / 
        ((v1 / n1).powi(2) / (n1 - 1.0) + (v2 / n2).powi(2) / (n2 - 1.0));
    
    let p = 2.0 * (1.0 - Normal::standard().cdf(t.abs()));
    
    // 95% confidence interval for difference
    let t_crit = TDist::new(df).inv_cdf(0.975);
    let diff = m1 - m2;
    let ci = (diff - t_crit * se, diff + t_crit * se);
    
    TTestResult {
        t_statistic: t,
        p_value: p,
        df,
        significant: p < 0.05,
        confidence_interval: ci,
    }
}

/// Chi-squared test result
#[derive(Debug)]
pub struct ChiSquareResult {
    pub chi_squared: f64,
    pub p_value: f64,
    pub df: usize,
    pub significant: bool,
}

/// Chi-squared test for independence
pub fn chi_squared_test(observed: &[Vec<u64>]) -> ChiSquareResult {
    let rows = observed.len();
    let cols = observed.first().map(|r| r.len()).unwrap_or(0);
    
    if rows == 0 || cols == 0 {
        return ChiSquareResult {
            chi_squared: f64::NAN,
            p_value: 1.0,
            df: 0,
            significant: false,
        };
    }
    
    // Calculate expected frequencies
    let row_totals: Vec<u64> = observed.iter().map(|r| r.iter().sum()).collect();
    let col_totals: Vec<u64> = (0..cols)
        .map(|c| observed.iter().map(|r| r[c]).sum())
        .collect();
    let total: u64 = row_totals.iter().sum();
    
    let mut chi_sq = 0.0;
    for i in 0..rows {
        for j in 0..cols {
            let expected = (row_totals[i] as f64 * col_totals[j] as f64) / total as f64;
            if expected > 0.0 {
                let diff = observed[i][j] as f64 - expected;
                chi_sq += diff * diff / expected;
            }
        }
    }
    
    let df = (rows - 1) * (cols - 1);
    // Approximate p-value using chi-squared distribution
    let p = 1.0 - ChiSquared::new(df as f64).cdf(chi_sq);
    
    ChiSquareResult {
        chi_squared: chi_sq,
        p_value: p,
        df,
        significant: p < 0.05,
    }
}

/// Kolmogorov-Smirnov test result
#[derive(Debug)]
pub struct KSResult {
    pub statistic: f64,
    pub p_value: f64,
    pub significant: bool,
}

/// Kolmogorov-Smirnov test for normality
pub fn ks_test(sample: &[f64]) -> KSResult {
    let n = sample.len() as f64;
    if n < 1.0 {
        return KSResult { statistic: f64::NAN, p_value: 1.0, significant: false };
    }
    
    let m = mean(sample);
    let s = std_dev(sample);
    
    // Standardize and sort
    let mut sorted: Vec<f64> = sample.iter().map(|&x| (x - m) / s).collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    
    // Calculate max difference from standard normal CDF
    let mut max_diff: f64 = 0.0;
    for (i, &x) in sorted.iter().enumerate() {
        let cdf_empirical = (i + 1) as f64 / n;
        let cdf_theoretical = Normal::standard().cdf(x);
        let diff = (cdf_empirical - cdf_theoretical).abs();
        max_diff = max_diff.max(diff);
    }
    
    // Approximate p-value using asymptotic distribution
    // sqrt(n) * D converges to Kolmogorov distribution
    let adjusted_stat = max_diff;
    let p_val = kolmogorov_pvalue(adjusted_stat, n as usize);
    
    KSResult {
        statistic: adjusted_stat,
        p_value: p_val,
        significant: p_val < 0.05,
    }
}

/// Kolmogorov p-value helper function
fn kolmogorov_pvalue(d: f64, n: usize) -> f64 {
    // Approximation of Kolmogorov distribution
    if n > 100 {
        // Asymptotic approximation
        let lambda = (n as f64 + 0.12 + 0.11 / (n as f64).sqrt()) * d;
        let p = 1.0 - kolmogorov_asymptotic(lambda);
        return p;
    }
    
    // Direct calculation for smaller n
    let mut p = 0.0;
    let m = n as i64;
    
    let max_j = (m as f64 * (1.0 - d)).floor() as i64;
    for j in 1..=max_j.max(1) {
        let j_u64 = j as u64;
        let term = binomial_coef(m as u64, j_u64);
        let power = (j as f64 * d).floor();
        p += (-1.0_f64).powi((j - 1) as i32) * term * (1.0 - d - j as f64 / m as f64).powf(m as f64 - j as f64 + power);
    }
    
    p.max(0.0)
}

fn kolmogorov_asymptotic(lambda: f64) -> f64 {
    let lambda = lambda.max(0.0);
    if lambda < 1.0 {
        let sum: f64 = (1..20).map(|i| {
            (-i as f64 * i as f64 * lambda * lambda).exp() * (-1.0_f64).powi(i - 1)
        }).sum();
        return (8.0 * lambda * sum).max(0.0);
    }
    
    // For larger lambda
    let mut sum: f64 = (-2.0 * lambda * lambda).exp();
    for i in 1..10 {
        sum += 2.0 * (-2.0 * lambda * lambda * i as f64 * i as f64).exp() * (-1.0_f64).powi(i + 1);
    }
    sum.max(0.0)
}

impl ChiSquareResult {
    fn kolmogorov_pvalue(_d: f64, _n: usize) -> f64 {
        // Deprecated - use the standalone function
        0.0
    }
    
    fn kolmogorov_asymptotic(_lambda: f64) -> f64 {
        // Deprecated - use the standalone function
        0.0
    }
}

/// Mann-Whitney U test result
#[derive(Debug)]
pub struct MannWhitneyResult {
    pub u_statistic: f64,
    pub p_value: f64,
    pub significant: bool,
}

/// Mann-Whitney U test (non-parametric test for two independent samples)
pub fn mann_whitney_test(sample1: &[f64], sample2: &[f64]) -> MannWhitneyResult {
    let n1 = sample1.len();
    let n2 = sample2.len();
    
    if n1 == 0 || n2 == 0 {
        return MannWhitneyResult {
            u_statistic: f64::NAN,
            p_value: 1.0,
            significant: false,
        };
    }
    
    // Combine and rank
    let mut combined: Vec<(usize, f64)> = Vec::new();
    combined.extend(sample1.iter().enumerate().map(|(_, &v)| (0, v)));
    combined.extend(sample2.iter().enumerate().map(|(_, &v)| (1, v)));
    combined.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
    
    // Calculate ranks with tie handling
    let mut ranks = vec![0.0; n1 + n2];
    let mut i = 0;
    while i < combined.len() {
        let mut j = i;
        while j < combined.len() && combined[j].1 == combined[i].1 {
            j += 1;
        }
        let avg_rank = (i + j + 1) as f64 / 2.0;
        for k in i..j {
            ranks[k] = avg_rank;
        }
        i = j;
    }
    
    // Calculate U statistics
    let mut r1 = 0.0;
    let mut r2 = 0.0;
    for (idx, &(group, _)) in combined.iter().enumerate() {
        if group == 0 {
            r1 += ranks[idx];
        } else {
            r2 += ranks[idx];
        }
    }
    
    let u1 = r1 - (n1 as f64 * (n1 as f64 + 1.0)) / 2.0;
    let u2 = r2 - (n2 as f64 * (n2 as f64 + 1.0)) / 2.0;
    let u = u1.min(u2);
    
    // Normal approximation for larger samples
    let n = (n1 + n2) as f64;
    let mu_u = n1 as f64 * n2 as f64 / 2.0;
    let sigma_u = (n1 as f64 * n2 as f64 * (n + 1.0) / 12.0).sqrt();
    
    let z = (u - mu_u) / sigma_u;
    let p = 2.0 * Normal::standard().cdfc(z.abs());
    
    MannWhitneyResult {
        u_statistic: u,
        p_value: p,
        significant: p < 0.05,
    }
}

// ============================================================================
// Regression
// ============================================================================

/// Linear regression result
#[derive(Debug)]
pub struct LinearRegressionResult {
    pub coefficients: Vec<f64>,
    pub intercept: f64,
    pub r_squared: f64,
    pub adjusted_r_squared: f64,
    pub standard_errors: Vec<f64>,
    pub residuals: Vec<f64>,
    pub predictions: Vec<f64>,
}

/// Simple and multiple linear regression
pub fn linear_regression(x: &[Vec<f64>], y: &[f64]) -> Result<LinearRegressionResult, String> {
    let n = y.len();
    let p = x.first().map(|row| row.len()).unwrap_or(0) + 1; // +1 for intercept
    
    if x.len() != n {
        return Err("Number of rows in X must match length of y".to_string());
    }
    if n < p {
        return Err("Not enough data points for regression".to_string());
    }
    
    // Build design matrix with intercept
    let mut x_aug: Vec<Vec<f64>> = x.iter()
        .map(|row| {
            let mut aug_row = vec![1.0];
            aug_row.extend(row.iter().copied());
            aug_row
        })
        .collect();
    
    // Solve using normal equations: (X'X)^-1 X'y
    let num_params = x.first().map(|row| row.len()).unwrap_or(0) + 1;
    let xtx = LinearRegressionResult::mat_mul_transpose(&x_aug);
    let xty: Vec<f64> = (0..num_params).map(|j| {
        x_aug.iter().zip(y.iter()).map(|(row, &yi)| row[j] * yi).sum()
    }).collect();
    
    // Gaussian elimination to solve
    let coeffs = LinearRegressionResult::solve_linear_system(&xtx, &xty)?;
    
    let intercept = coeffs[0];
    let coefficients = coeffs[1..].to_vec();
    
    // Calculate predictions and residuals
    let mut predictions = Vec::with_capacity(n);
    let mut residuals = Vec::with_capacity(n);
    
    for (i, row) in x.iter().enumerate() {
        let mut pred = intercept;
        for (j, &xj) in row.iter().enumerate() {
            pred += coefficients[j] * xj;
        }
        predictions.push(pred);
        residuals.push(y[i] - pred);
    }
    
    // Calculate R-squared
    let y_mean = mean(y);
    let ss_tot: f64 = y.iter().map(|&yi| (yi - y_mean).powi(2)).sum();
    let ss_res: f64 = residuals.iter().map(|&r| r.powi(2)).sum();
    let r_squared = if ss_tot > 0.0 { 1.0 - ss_res / ss_tot } else { 0.0 };
    let adjusted_r_squared = 1.0 - (1.0 - r_squared) * (n - 1) as f64 / (n - p) as f64;
    
    // Calculate standard errors
    let mse = ss_res / (n - p) as f64;
    let var_coeffs: Vec<f64> = (0..p).map(|j| {
        xtx.iter().map(|row| row[j]).sum::<f64>() * mse
    }).collect();
    let standard_errors: Vec<f64> = var_coeffs.iter().map(|&v| v.sqrt()).collect();
    
    Ok(LinearRegressionResult {
        coefficients,
        intercept,
        r_squared,
        adjusted_r_squared,
        standard_errors,
        residuals,
        predictions,
    })
}

impl LinearRegressionResult {
    fn mat_mul_transpose(x: &[Vec<f64>]) -> Vec<Vec<f64>> {
        let n = x[0].len();
        let m = x.len();
        let mut result = vec![vec![0.0; n]; n];
        
        for i in 0..n {
            for j in 0..n {
                for k in 0..m {
                    result[i][j] += x[k][i] * x[k][j];
                }
            }
        }
        result
    }
    
    fn solve_linear_system(a: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, String> {
        let n = b.len();
        let mut augmented: Vec<Vec<f64>> = a.iter()
            .zip(b.iter())
            .map(|(row, &bi)| {
                let mut aug_row = row.clone();
                aug_row.push(bi);
                aug_row
            })
            .collect();
        
        // Forward elimination with partial pivoting
        for col in 0..n {
            // Find pivot
            let mut max_row = col;
            let mut max_val = augmented[col][col].abs();
            for row in (col + 1)..n {
                if augmented[row][col].abs() > max_val {
                    max_val = augmented[row][col].abs();
                    max_row = row;
                }
            }
            
            if max_val < 1e-12 {
                return Err("Matrix is singular or near-singular".to_string());
            }
            
            // Swap rows
            augmented.swap(col, max_row);
            
            // Eliminate
            let pivot = augmented[col][col];
            for row in (col + 1)..n {
                let factor = augmented[row][col] / pivot;
                for j in col..=n {
                    augmented[row][j] -= factor * augmented[col][j];
                }
            }
        }
        
        // Back substitution
        let mut x = vec![0.0; n];
        for i in (0..n).rev() {
            x[i] = augmented[i][n];
            for j in (i + 1)..n {
                x[i] -= augmented[i][j] * x[j];
            }
            x[i] /= augmented[i][i];
        }
        
        Ok(x)
    }
}

/// Logistic regression result
#[derive(Debug)]
pub struct LogisticRegressionResult {
    pub coefficients: Vec<f64>,
    pub intercept: f64,
    pub log_likelihood: f64,
    pub predictions: Vec<f64>,
}

/// Binary logistic regression
pub fn logistic_regression(x: &[Vec<f64>], y: &[f64], max_iter: usize, learning_rate: f64) -> Result<LogisticRegressionResult, String> {
    let n = y.len();
    let p = x.first().map(|row| row.len()).unwrap_or(0);
    
    if x.len() != n {
        return Err("Number of rows in X must match length of y".to_string());
    }
    
    // Initialize coefficients
    let mut coef = vec![0.0; p + 1]; // +1 for intercept
    
    // Gradient descent
    for _iter in 0..max_iter {
        let mut gradient = vec![0.0; p + 1];
        
        for i in 0..n {
            // Calculate prediction
            let mut z = coef[0];
            for j in 0..p {
                z += coef[j + 1] * x[i][j];
            }
            let pred = 1.0 / (1.0 + (-z).exp());
            
            // Calculate gradient
            let err = pred - y[i];
            gradient[0] += err;
            for j in 0..p {
                gradient[j + 1] += err * x[i][j];
            }
        }
        
        // Update coefficients
        let m = n as f64;
        for j in 0..=p {
            coef[j] -= learning_rate * gradient[j] / m;
        }
    }
    
    // Calculate predictions
    let intercept = coef[0];
    let coefficients = coef[1..].to_vec();
    let mut predictions = Vec::with_capacity(n);
    let mut log_likelihood = 0.0;
    
    for i in 0..n {
        let mut z = intercept;
        for j in 0..p {
            z += coefficients[j] * x[i][j];
        }
        let pred = 1.0 / (1.0 + (-z).exp());
        predictions.push(pred);
        
        // Log-likelihood
        let p_safe = pred.max(1e-15).min(1.0 - 1e-15);
        log_likelihood += y[i] * p_safe.ln() + (1.0 - y[i]) * (1.0 - p_safe).ln();
    }
    
    Ok(LogisticRegressionResult {
        coefficients,
        intercept,
        log_likelihood,
        predictions,
    })
}

// ============================================================================
// Resampling Methods
// ============================================================================

/// Bootstrap result
#[derive(Debug)]
pub struct BootstrapResult {
    pub estimate: f64,
    pub standard_error: f64,
    pub confidence_interval: (f64, f64),
    pub bootstrap_samples: Vec<f64>,
}

/// Bootstrap resampling
pub fn bootstrap<F>(
    data: &[f64],
    statistic: F,
    n_bootstrap: usize,
    confidence_level: f64,
) -> BootstrapResult
where
    F: Fn(&[f64]) -> f64 + Copy,
{
    use rand::Rng;
    let mut rng = rand::thread_rng();
    
    let original_stat = statistic(data);
    let n = data.len();
    
    let mut bootstrap_samples = Vec::with_capacity(n_bootstrap);
    
    for _ in 0..n_bootstrap {
        // Resample with replacement
        let mut resample = Vec::with_capacity(n);
        for _ in 0..n {
            let idx = rng.gen_range(0..n);
            resample.push(data[idx]);
        }
        bootstrap_samples.push(statistic(&resample));
    }
    
    let bootstrap_std = std_dev(&bootstrap_samples);
    
    // Percentile confidence interval
    let alpha = 1.0 - confidence_level;
    let mut sorted = bootstrap_samples.clone();
    let lower = quantile(&mut sorted, alpha / 2.0);
    let upper = quantile(&mut sorted, 1.0 - alpha / 2.0);
    
    BootstrapResult {
        estimate: original_stat,
        standard_error: bootstrap_std,
        confidence_interval: (lower, upper),
        bootstrap_samples,
    }
}

/// Jackknife resampling
pub fn jackknife<F>(data: &[f64], statistic: F) -> (f64, f64)
where
    F: Fn(&[f64]) -> f64 + Copy,
{
    let n = data.len();
    if n <= 1 {
        return (f64::NAN, f64::NAN);
    }
    
    // Calculate leave-one-out estimates
    let mut loo_estimates = Vec::with_capacity(n);
    for i in 0..n {
        let loo: Vec<f64> = data.iter().enumerate()
            .filter(|(j, _)| *j != i)
            .map(|(_, &v)| v)
            .collect();
        loo_estimates.push(statistic(&loo));
    }
    
    let theta_dot = mean(&loo_estimates);
    let std_err = ((n as f64 - 1.0) / n as f64 * loo_estimates.iter()
        .map(|&t| (t - theta_dot).powi(2))
        .sum::<f64>()).sqrt();
    
    (theta_dot, std_err)
}

/// Permutation test result
#[derive(Debug)]
pub struct PermutationTestResult {
    pub observed_statistic: f64,
    pub p_value: f64,
    pub n_permutations: usize,
    pub significant: bool,
}

/// Permutation test for two independent samples
pub fn permutation_test<F>(
    sample1: &[f64],
    sample2: &[f64],
    statistic: F,
    n_permutations: usize,
) -> PermutationTestResult
where
    F: Fn(&[f64], &[f64]) -> f64 + Copy,
{
    use rand::Rng;
    let mut rng = rand::thread_rng();
    
    let observed = statistic(sample1, sample2);
    let combined_len = sample1.len() + sample2.len();
    let combined: Vec<f64> = sample1.iter().chain(sample2.iter()).copied().collect();
    
    let mut perm_stats = Vec::with_capacity(n_permutations);
    
    for _ in 0..n_permutations {
        // Shuffle combined data
        let mut shuffled = combined.clone();
        for i in (1..combined_len).rev() {
            let j = rng.gen_range(0..=i);
            shuffled.swap(i, j);
        }
        
        let perm1 = &shuffled[..sample1.len()];
        let perm2 = &shuffled[sample1.len()..];
        perm_stats.push(statistic(perm1, perm2));
    }
    
    let count_extreme = perm_stats.iter().filter(|&&s| s >= observed).count();
    let p_value = count_extreme as f64 / n_permutations as f64;
    
    PermutationTestResult {
        observed_statistic: observed,
        p_value,
        n_permutations,
        significant: p_value < 0.05,
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

fn binomial_coef(n: u64, k: u64) -> f64 {
    if k > n {
        return 0.0;
    }
    let k = k.min(n - k);
    (k.max(1)..=n).product::<u64>() as f64 /
    (1..=k).product::<u64>() as f64
}

/// Distribution module for creating distribution objects
pub mod dist {
    pub use super::*;
    
    /// Create a normal distribution
    pub fn norm(mean: f64, std: f64) -> Normal {
        Normal::new(mean, std)
    }
    
    /// Create a uniform distribution
    pub fn uniform(min: f64, max: f64) -> Uniform {
        Uniform::new(min, max)
    }
    
    /// Create a gamma distribution
    pub fn gamma(shape: f64, scale: f64) -> Gamma {
        Gamma::new(shape, scale)
    }
    
    /// Create an exponential distribution
    pub fn exponential(lambda: f64) -> Exponential {
        Exponential::new(lambda)
    }
    
    /// Create a chi-squared distribution
    pub fn chi2(df: f64) -> ChiSquared {
        ChiSquared::new(df)
    }
    
    /// Create a t-distribution
    pub fn t(df: f64) -> TDist {
        TDist::new(df)
    }
    
    /// Create an F-distribution
    pub fn f(df1: f64, df2: f64) -> FDist {
        FDist::new(df1, df2)
    }
    
    /// Create a Poisson distribution
    pub fn poisson(lambda: f64) -> Poisson {
        Poisson::new(lambda)
    }
    
    /// Create a binomial distribution
    pub fn binomial(n: u64, p: f64) -> Binomial {
        Binomial::new(n, p)
    }
    
    /// Create a Bernoulli distribution
    pub fn bernoulli(p: f64) -> Bernoulli {
        Bernoulli::new(p)
    }
    
    /// Create a beta distribution
    pub fn beta(alpha: f64, beta: f64) -> Beta {
        Beta::new(alpha, beta)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mean() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        assert!((mean(&data) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn test_median() {
        let mut data = vec![3.0, 1.0, 2.0, 5.0, 4.0];
        assert!((median(&mut data.clone()) - 3.0).abs() < 1e-6);
    }

    #[test]
    fn test_variance() {
        let data = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        let var = variance(&data);
        assert!((var - 4.57142857).abs() < 1e-3);
    }

    #[test]
    fn test_uniform() {
        let dist = Uniform::new(0.0, 1.0);
        assert!((dist.pdf(0.5) - 1.0).abs() < 1e-6);
        assert!((dist.cdf(0.5) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn test_normal() {
        let dist = Normal::new(0.0, 1.0);
        assert!((dist.pdf(0.0) - 0.39894228).abs() < 1e-3);
    }

    #[test]
    fn test_summary_stats() {
        let mut data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let stats = SummaryStats::from_data(&mut data);
        assert_eq!(stats.count, 5);
        assert!((stats.mean - 3.0).abs() < 1e-6);
    }

    #[test]
    fn test_correlation() {
        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let y = vec![2.0, 4.0, 6.0, 8.0, 10.0];
        let corr = correlation(&x, &y);
        assert!((corr - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_t_test() {
        let sample = vec![5.0, 6.0, 7.0, 8.0, 9.0];
        let result = t_test_one_sample(&sample, 5.0);
        assert!(result.p_value > 0.05 || !result.significant);
    }

    #[test]
    fn test_bootstrap() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
        let result = bootstrap(&data, mean, 100, 0.95);
        assert!(result.estimate > 0.0);
        assert!(result.confidence_interval.0 < result.confidence_interval.1);
    }
}
