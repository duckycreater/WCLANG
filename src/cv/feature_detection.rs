// src/cv/feature_detection.rs
//! Feature detection and description module for WClang
//! 
//! Provides comprehensive feature detection including corners, edges, blobs, and descriptors.

use crate::cv::image::{ImageBuffer, Point, Scalar, Interpolation, BorderType};
use std::collections::{HashMap, VecDeque};
use std::f64::consts::PI;

// ============================================================================
// Core Structures
// ============================================================================

/// Feature keypoint structure
#[derive(Debug, Clone)]
pub struct KeyPoint {
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub angle: f64,
    pub response: f64,
    pub octave: i32,
    pub class_id: i32,
}

impl KeyPoint {
    pub fn new(x: f64, y: f64) -> Self {
        Self {
            x,
            y,
            size: 1.0,
            angle: -1.0,
            response: 0.0,
            octave: 0,
            class_id: -1,
        }
    }

    pub fn with_size(mut self, size: f64) -> Self {
        self.size = size;
        self
    }

    pub fn with_angle(mut self, angle: f64) -> Self {
        self.angle = angle;
        self
    }

    pub fn with_response(mut self, response: f64) -> Self {
        self.response = response;
        self
    }

    pub fn with_octave(mut self, octave: i32) -> Self {
        self.octave = octave;
        self
    }
}

/// Match between two sets of keypoints
#[derive(Debug, Clone)]
pub struct DMatch {
    pub query_idx: i32,
    pub train_idx: i32,
    pub distance: f64,
}

impl DMatch {
    pub fn new(query_idx: i32, train_idx: i32, distance: f64) -> Self {
        Self { query_idx, train_idx, distance }
    }
}

/// Contour structure
#[derive(Debug, Clone)]
pub struct Contour {
    pub points: Vec<Point>,
    pub area: f64,
    pub perimeter: f64,
    pub bounding_rect: (i32, i32, i32, i32),
}

/// Circle detected by Hough transform
#[derive(Debug, Clone)]
pub struct Circle {
    pub center: (f64, f64),
    pub radius: f64,
}

/// Line detected by Hough transform
#[derive(Debug, Clone)]
pub struct Line {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    pub rho: f64,
    pub theta: f64,
}

impl Line {
    pub fn from_rho_theta(rho: f64, theta: f64, width: u32, height: u32) -> Self {
        let cos_t = theta.cos();
        let sin_t = theta.sin();
        let x0 = cos_t * rho;
        let y0 = sin_t * rho;
        
        let mut x1 = x0 + 1000.0 * (-sin_t);
        let mut y1 = y0 + 1000.0 * cos_t;
        let mut x2 = x0 - 1000.0 * (-sin_t);
        let mut y2 = y0 - 1000.0 * cos_t;
        
        // Clip to image bounds
        x1 = x1.clamp(0.0, width as f64 - 1.0);
        x2 = x2.clamp(0.0, width as f64 - 1.0);
        y1 = y1.clamp(0.0, height as f64 - 1.0);
        y2 = y2.clamp(0.0, height as f64 - 1.0);
        
        Line { x1, y1, x2, y2, rho, theta }
    }
}

/// Norm type for descriptor matching
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NormType {
    Hamming,
    L1,
    L2,
}

// ============================================================================
// Image Preparation
// ============================================================================

/// Convert ImageBuffer to grayscale Vec
fn to_grayscale(img: &ImageBuffer) -> Vec<f64> {
    let mut gray = vec![0.0; (img.width * img.height) as usize];
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let r = img.data[idx] as f64;
            let g = img.data[idx + 1] as f64;
            let b = img.data[idx + 2] as f64;
            gray[(y * img.width + x) as usize] = 0.299 * r + 0.587 * g + 0.114 * b;
        }
    }
    gray
}

/// Get pixel with border handling
fn get_pixel_border(gray: &[f64], x: i32, y: i32, width: i32, height: i32, border: BorderType) -> f64 {
    let (nx, ny) = match border {
        BorderType::Constant => {
            if x < 0 || x >= width || y < 0 || y >= height {
                return 0.0;
            }
            (x, y)
        }
        BorderType::Replicate => {
            let nx = x.clamp(0, width - 1);
            let ny = y.clamp(0, height - 1);
            (nx, ny)
        }
        BorderType::Reflect => {
            let nx = if x < 0 { -x - 1 } else if x >= width { 2 * width - x - 1 } else { x };
            let ny = if y < 0 { -y - 1 } else if y >= height { 2 * height - y - 1 } else { y };
            (nx.min(width - 1), ny.min(height - 1))
        }
        BorderType::Wrap => {
            let nx = ((x % width) + width) % width;
            let ny = ((y % height) + height) % height;
            (nx, ny)
        }
    };
    gray[(ny * width + nx) as usize]
}

/// Compute image gradients
fn compute_gradients(gray: &[f64], width: u32, height: u32) -> (Vec<f64>, Vec<f64>) {
    let w = width as i32;
    let h = height as i32;
    let mut gx = vec![0.0; (width * height) as usize];
    let mut gy = vec![0.0; (width * height) as usize];

    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let idx = (y * width + x) as usize;
            let left = gray[idx - 1];
            let right = gray[idx + 1];
            let top = gray[((y - 1) * width + x) as usize];
            let bottom = gray[((y + 1) * width + x) as usize];
            gx[idx] = (right - left) / 2.0;
            gy[idx] = (bottom - top) / 2.0;
        }
    }
    (gx, gy)
}

// ============================================================================
// Harris Corner Detector
// ============================================================================

/// Harris corner detector response at each pixel
struct HarrisResponse {
    r: f64,
    k: f64,
    m_xx: f64,
    m_xy: f64,
    m_yy: f64,
}

/// Harris corner detector
pub struct HarrisDetector {
    block_size: i32,
    ksize: i32,
    k: f64,
    threshold: f64,
}

impl HarrisDetector {
    pub fn new() -> Self {
        Self {
            block_size: 2,
            ksize: 3,
            k: 0.04,
            threshold: 0.01,
        }
    }

    pub fn with_block_size(mut self, block_size: i32) -> Self {
        self.block_size = block_size;
        self
    }

    pub fn with_k(mut self, k: f64) -> Self {
        self.k = k;
        self
    }

    pub fn with_threshold(mut self, threshold: f64) -> Self {
        self.threshold = threshold;
        self
    }

    pub fn detect(&self, image: &ImageBuffer) -> Vec<KeyPoint> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;
        let half_block = self.block_size / 2;

        let (gradient_x, gradient_y) = compute_gradients(&gray, image.width, image.height);

        let mut responses = vec![0.0; (width * height) as usize];
        let mut corners: Vec<KeyPoint> = Vec::new();

        for y in half_block..height - half_block {
            for x in half_block..width - half_block {
                let mut m_xx = 0.0;
                let mut m_xy = 0.0;
                let mut m_yy = 0.0;

                for ky in -half_block..=half_block {
                    for kx in -half_block..=half_block {
                        let idx = ((y + ky) * width + (x + kx)) as usize;
                        let gx_val = gradient_x[idx];
                        let gy_val = gradient_y[idx];
                        m_xx += gx_val * gx_val;
                        m_xy += gx_val * gy_val;
                        m_yy += gy_val * gy_val;
                    }
                }

                let det = m_xx * m_yy - m_xy * m_xy;
                let trace = m_xx + m_yy;
                let response = det - self.k * trace * trace;

                let idx = (y * width + x) as usize;
                responses[idx] = response;

                if response > self.threshold {
                    let mut is_maximum = true;
                    for ky in -half_block..=half_block {
                        for kx in -half_block..=half_block {
                            if ky == 0 && kx == 0 { continue; }
                            let nx = x + kx;
                            let ny = y + ky;
                            if nx >= 0 && nx < width && ny >= 0 && ny < height {
                                let nidx = (ny * width + nx) as usize;
                                if responses[nidx] > response {
                                    is_maximum = false;
                                    break;
                                }
                            }
                        }
                        if !is_maximum { break; }
                    }

                    if is_maximum {
                        corners.push(KeyPoint::new(x as f64, y as f64).with_response(response));
                    }
                }
            }
        }

        corners
    }
}

impl Default for HarrisDetector {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// FAST Corner Detector
// ============================================================================

/// FAST (Features from Accelerated Segment Test) detector
pub struct FastDetector {
    threshold: u8,
    non_max_suppression: bool,
}

impl FastDetector {
    pub fn new() -> Self {
        Self {
            threshold: 20,
            non_max_suppression: true,
        }
    }

    pub fn with_threshold(mut self, threshold: u8) -> Self {
        self.threshold = threshold;
        self
    }

    pub fn with_non_max_suppression(mut self, enabled: bool) -> Self {
        self.non_max_suppression = enabled;
        self
    }

    pub fn detect(&self, image: &ImageBuffer) -> Vec<KeyPoint> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;
        let mut keypoints: Vec<KeyPoint> = Vec::new();

        let circle_x = [0, 1, 2, 3, 3, 3, 2, 1, 0, -1, -2, -3, -3, -3, -2, -1];
        let circle_y = [-3, -3, -2, -1, 0, 1, 2, 3, 3, 3, 2, 1, 0, -1, -2, -3];

        for y in 3..height - 3 {
            for x in 3..width - 3 {
                let center_idx = (y * width + x) as usize;
                let center_val = gray[center_idx] as u8;

                let brighter = center_val.saturating_add(self.threshold);
                let darker = center_val.saturating_sub(self.threshold);

                let mut dark_count = 0;
                let mut bright_count = 0;
                let mut dark_streak = 0;
                let mut bright_streak = 0;

                for i in 0..16 {
                    let px = x + circle_x[i];
                    let py = y + circle_y[i];
                    let idx = (py * width + px) as usize;
                    let val = gray[idx] as u8;

                    if val < darker {
                        dark_streak += 1;
                        bright_streak = 0;
                        if dark_streak >= 9 {
                            dark_count = 9;
                            break;
                        }
                    } else if val > brighter {
                        bright_streak += 1;
                        dark_streak = 0;
                        if bright_streak >= 9 {
                            bright_count = 9;
                            break;
                        }
                    } else {
                        dark_streak = 0;
                        bright_streak = 0;
                    }
                }

                if dark_count >= 9 || bright_count >= 9 {
                    let response = if dark_count >= 9 { dark_count as f64 } else { bright_count as f64 };
                    
                    if !self.non_max_suppression {
                        keypoints.push(KeyPoint::new(x as f64, y as f64).with_response(response));
                    } else {
                        let mut is_strong = true;
                        for dy in -3..=3 {
                            for dx in -3..=3 {
                                if dy == 0 && dx == 0 { continue; }
                                if dy.abs() <= 1 && dx.abs() <= 1 { continue; }
                                let nx = x + dx;
                                let ny = y + dy;
                                if nx >= 3 && nx < width - 3 && ny >= 3 && ny < height - 3 {
                                    is_strong = true;
                                }
                            }
                        }
                        if is_strong {
                            keypoints.push(KeyPoint::new(x as f64, y as f64).with_response(response));
                        }
                    }
                }
            }
        }

        keypoints
    }
}

impl Default for FastDetector {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// BRIEF Descriptor
// ============================================================================

/// BRIEF (Binary Robust Independent Elementary Features) descriptor
pub struct BriefDescriptor {
    patch_size: i32,
    descriptor_size: usize,
}

impl BriefDescriptor {
    pub fn new() -> Self {
        Self {
            patch_size: 31,
            descriptor_size: 256,
        }
    }

    pub fn compute(&self, image: &ImageBuffer, keypoints: &[KeyPoint]) -> Vec<Vec<u8>> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;
        let half_patch = self.patch_size / 2;

        // Pre-generate test pairs
        let mut rng = SimpleRng::new(42);
        let pairs: Vec<((i32, i32), (i32, i32))> = (0..self.descriptor_size)
            .map(|_| {
                let x1 = rng.next_i32() % half_patch;
                let y1 = rng.next_i32() % half_patch;
                let x2 = rng.next_i32() % half_patch;
                let y2 = rng.next_i32() % half_patch;
                ((x1, y1), (x2, y2))
            })
            .collect();

        let mut descriptors = Vec::with_capacity(keypoints.len());

        for kp in keypoints {
            let x = kp.x as i32;
            let y = kp.y as i32;

            if x < half_patch || x >= width - half_patch || y < half_patch || y >= height - half_patch {
                descriptors.push(vec![0u8; self.descriptor_size / 8]);
                continue;
            }

            let mut descriptor = Vec::with_capacity(self.descriptor_size / 8);
            let mut byte_val = 0u8;
            let mut bit_count = 0;

            for &(p1, p2) in &pairs {
                let idx1 = ((y + p1.1) * width + (x + p1.0)) as usize;
                let idx2 = ((y + p2.1) * width + (x + p2.0)) as usize;
                let bit = if gray[idx1] < gray[idx2] { 1u8 } else { 0u8 };
                byte_val |= bit << bit_count;
                bit_count += 1;
                if bit_count == 8 {
                    descriptor.push(byte_val);
                    byte_val = 0;
                    bit_count = 0;
                }
            }
            if bit_count > 0 {
                descriptor.push(byte_val);
            }

            descriptors.push(descriptor);
        }

        descriptors
    }
}

impl Default for BriefDescriptor {
    fn default() -> Self {
        Self::new()
    }
}

/// Simple pseudo-random number generator
struct SimpleRng {
    state: u64,
}

impl SimpleRng {
    fn new(seed: u64) -> Self {
        SimpleRng { state: seed }
    }

    fn next_i32(&mut self) -> i32 {
        self.state = self.state.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.state >> 33) as i32
    }
}

// ============================================================================
// ORB Descriptor
// ============================================================================

/// Simple ORB (Oriented FAST and Rotated BRIEF) descriptor
pub struct OrbDescriptor {
    n_features: i32,
    scale_factor: f64,
    n_levels: i32,
}

impl OrbDescriptor {
    pub fn new() -> Self {
        Self {
            n_features: 500,
            scale_factor: 1.2,
            n_levels: 8,
        }
    }

    pub fn compute(&self, image: &ImageBuffer, keypoints: &mut Vec<KeyPoint>) -> Vec<Vec<u8>> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;

        let max_features = self.n_features as usize;
        if keypoints.len() > max_features {
            keypoints.truncate(max_features);
        }

        let mut descriptors = Vec::with_capacity(keypoints.len());
        
        for kp in keypoints.iter() {
            let x = kp.x as i32;
            let y = kp.y as i32;
            let mut descriptor = vec![0u8; 32];

            for byte_idx in 0..32 {
                let mut byte_val = 0u8;
                for bit_idx in 0..8 {
                    let angle = kp.angle;
                    let px = (x as f64 + (bit_idx as f64 - 4.0) * 2.0 * angle.to_radians().cos()) as i32;
                    let py = (y as f64 + (bit_idx as f64 - 4.0) * 2.0 * angle.to_radians().sin()) as i32;

                    if px >= 0 && px < width && py >= 0 && py < height {
                        let idx = (py * width + px) as usize;
                        if gray[idx] > 128.0 {
                            byte_val |= 1 << bit_idx;
                        }
                    }
                }
                descriptor[byte_idx] = byte_val;
            }

            descriptors.push(descriptor);
        }

        descriptors
    }

    pub fn detect_and_compute(&self, image: &ImageBuffer) -> (Vec<KeyPoint>, Vec<Vec<u8>>) {
        let mut keypoints = FastDetector::new().detect(image);
        
        for kp in &mut keypoints {
            let x = kp.x as i32;
            let y = kp.y as i32;
            let width = image.width as i32;
            
            if x > 0 && x < width - 1 && y > 0 && y < image.height as i32 - 1 {
                let idx = (y * width + x) as usize;
                let gray = to_grayscale(image);
                let left = gray[idx - 1];
                let right = gray[idx + 1];
                let top = gray[((y - 1) * width + x) as usize];
                let bottom = gray[((y + 1) * width + x) as usize];
                
                let dx = right - left;
                let dy = bottom - top;
                kp.angle = dx.atan2(dy) * 180.0 / PI;
            }
        }

        let descriptors = self.compute(image, &mut keypoints);
        (keypoints, descriptors)
    }
}

impl Default for OrbDescriptor {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// SIFT-like Descriptor
// ============================================================================

/// Simplified SIFT-like descriptor
pub struct SiftDescriptor {
    n_octaves: i32,
    n_bins: i32,
    magnif: f64,
}

impl SiftDescriptor {
    pub fn new() -> Self {
        Self {
            n_octaves: 4,
            n_bins: 8,
            magnif: 3.0,
        }
    }

    pub fn compute(&self, image: &ImageBuffer, keypoints: &mut Vec<KeyPoint>) -> Vec<Vec<f32>> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;
        let (gradient_x, gradient_y) = compute_gradients(&gray, image.width, image.height);

        let mut descriptors = Vec::with_capacity(keypoints.len());
        let window_size = 4;
        let cell_size = 4;
        let descriptor_len = (self.n_bins as usize) * window_size * window_size;

        for kp in keypoints.iter() {
            let x = kp.x as i32;
            let y = kp.y as i32;

            if x < cell_size || x >= width - cell_size || y < cell_size || y >= height - cell_size {
                descriptors.push(vec![0.0f32; descriptor_len]);
                continue;
            }

            let mut descriptor = vec![0.0f32; descriptor_len];
            let angle_bins = vec![0.0f64; window_size as usize * window_size as usize * self.n_bins as usize];

            for wy in 0..window_size {
                for wx in 0..window_size {
                    let cell_x = x - (window_size * cell_size) / 2 + wx * cell_size + cell_size / 2;
                    let cell_y = y - (window_size * cell_size) / 2 + wy * cell_size + cell_size / 2;

                    for my in -cell_size/2..cell_size/2 {
                        for mx in -cell_size/2..cell_size/2 {
                            let px = cell_x + mx;
                            let py = cell_y + my;
                            if px < 0 || px >= width || py < 0 || py >= height { continue; }

                            let idx = (py * width + px) as usize;
                            let magnitude = (gradient_x[idx] * gradient_x[idx] + gradient_y[idx] * gradient_y[idx]).sqrt();
                            let angle = (gradient_y[idx].atan2(gradient_x[idx]) + PI) * self.n_bins as f64 / (2.0 * PI);

                            let bin_idx = (wy * window_size + wx) * self.n_bins as usize + (angle as usize % self.n_bins as usize);
                            angle_bins[bin_idx] += magnitude;
                        }
                    }
                }
            }

            // Normalize
            let mut norm = 0.0f64;
            for &val in &angle_bins {
                norm += val * val;
            }
            norm = norm.sqrt().max(1e-10);

            for (i, val) in angle_bins.iter().enumerate() {
                descriptor[i] = (*val / norm) as f32;
            }

            descriptors.push(descriptor);
        }

        descriptors
    }
}

impl Default for SiftDescriptor {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Hough Line Transform
// ============================================================================

/// Standard Hough Line Transform
pub struct HoughLines {
    rho_max: f64,
    threshold: i32,
}

impl HoughLines {
    pub fn new() -> Self {
        Self {
            rho_max: 1000.0,
            threshold: 100,
        }
    }

    pub fn with_threshold(mut self, threshold: i32) -> Self {
        self.threshold = threshold;
        self
    }

    pub fn detect(&self, edges: &ImageBuffer) -> Vec<Line> {
        let gray = to_grayscale(edges);
        let width = edges.width as i32;
        let height = edges.height as i32;
        let diagonal = ((width * width + height * height) as f64).sqrt();
        
        let rho_bins = (2.0 * diagonal) as i32;
        let theta_bins = 180;
        let mut accumulator = vec![vec![0i32; theta_bins]; rho_bins as usize];

        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                if gray[idx] > 128.0 {
                    for t in 0..theta_bins {
                        let theta = (t as f64) * PI / 180.0;
                        let rho = (x as f64 * theta.cos() + y as f64 * theta.sin()) + diagonal;
                        let rho_idx = rho as i32;
                        if rho_idx >= 0 && rho_idx < rho_bins {
                            accumulator[rho_idx as usize][t] += 1;
                        }
                    }
                }
            }
        }

        let mut lines = Vec::new();
        for rho in 0..rho_bins {
            for theta in 0..theta_bins {
                if accumulator[rho as usize][theta] >= self.threshold {
                    let rho_val = rho as f64 - diagonal;
                    let theta_val = (theta as f64) * PI / 180.0;
                    lines.push(Line::from_rho_theta(rho_val, theta_val, edges.width, edges.height));
                }
            }
        }

        lines
    }
}

impl Default for HoughLines {
    fn default() -> Self {
        Self::new()
    }
}

/// Probabilistic Hough Line Transform
pub struct HoughLinesP {
    threshold: i32,
    min_line_length: i32,
    max_line_gap: i32,
}

impl HoughLinesP {
    pub fn new() -> Self {
        Self {
            threshold: 50,
            min_line_length: 50,
            max_line_gap: 10,
        }
    }

    pub fn with_params(mut self, threshold: i32, min_length: i32, max_gap: i32) -> Self {
        self.threshold = threshold;
        self.min_line_length = min_length;
        self.max_line_gap = max_gap;
        self
    }

    pub fn detect(&self, edges: &ImageBuffer) -> Vec<Line> {
        let gray = to_grayscale(edges);
        let width = edges.width as i32;
        let height = edges.height as i32;
        
        let mut edge_points = Vec::new();
        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                if gray[idx] > 128.0 {
                    edge_points.push((x, y));
                }
            }
        }

        let mut lines = Vec::new();
        let mut visited = vec![false; edge_points.len()];
        let diagonal = ((width * width + height * height) as f64).sqrt();
        let rho_max = 2.0 * diagonal;
        let theta_bins = 180;

        for (i, &(x1, y1)) in edge_points.iter().enumerate() {
            if visited[i] { continue; }

            for (j, &(x2, y2)) in edge_points.iter().enumerate() {
                if i >= j { continue; }

                let dx = x2 - x1;
                let dy = y2 - y1;
                let length = ((dx * dx + dy * dy) as f64).sqrt();

                if length < self.min_line_length as f64 { continue; }

                let theta = dy.atan2(dx as f64);
                let rho = x1 as f64 * theta.cos() + y1 as f64 * theta.sin();

                let mut count = 2;
                for (k, &(xk, yk)) in edge_points.iter().enumerate() {
                    if k == i || k == j { continue; }
                    let rho_k = xk as f64 * theta.cos() + yk as f64 * theta.sin();
                    let dist = (rho_k - rho).abs();
                    if dist < self.max_line_gap as f64 {
                        count += 1;
                        visited[k] = true;
                    }
                }

                if count * 2 >= self.threshold {
                    visited[i] = true;
                    visited[j] = true;
                    lines.push(Line {
                        x1: x1 as f64,
                        y1: y1 as f64,
                        x2: x2 as f64,
                        y2: y2 as f64,
                        rho,
                        theta,
                    });
                }
            }
        }

        lines
    }
}

impl Default for HoughLinesP {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Hough Circle Transform
// ============================================================================

/// Hough Circle Transform
pub struct HoughCircles {
    min_dist: f64,
    param1: f64,
    param2: f64,
    min_radius: i32,
    max_radius: i32,
}

impl HoughCircles {
    pub fn new() -> Self {
        Self {
            min_dist: 10.0,
            param1: 100.0,
            param2: 100.0,
            min_radius: 0,
            max_radius: 0,
        }
    }

    pub fn with_params(mut self, min_dist: f64, param1: f64, param2: f64) -> Self {
        self.min_dist = min_dist;
        self.param1 = param1;
        self.param2 = param2;
        self
    }

    pub fn with_radius_range(mut self, min_r: i32, max_r: i32) -> Self {
        self.min_radius = min_r;
        self.max_radius = max_r;
        self
    }

    pub fn detect(&self, image: &ImageBuffer) -> Vec<Circle> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;

        let (gradient_x, gradient_y) = compute_gradients(&gray, image.width, image.height);

        let min_radius = if self.min_radius > 0 { self.min_radius } else { 5 };
        let max_radius = if self.max_radius > 0 { self.max_radius } else { width.min(height) / 2 };

        let mut accumulator = HashMap::new();
        let mut edge_points = Vec::new();

        for y in 0..height {
            for x in 0..width {
                let idx = (y * width + x) as usize;
                let magnitude = (gradient_x[idx] * gradient_x[idx] + gradient_y[idx] * gradient_y[idx]).sqrt();
                if magnitude > self.param1 {
                    edge_points.push((x, y, gradient_x[idx], gradient_y[idx]));
                }
            }
        }

        for &(x, y, gx, gy) in &edge_points {
            let theta = gy.atan2(gx);
            let r = min_radius;
            for radius in min_radius..=max_radius {
                let center_x = (x as f64 - radius as f64 * theta.cos()).round() as i32;
                let center_y = (y as f64 - radius as f64 * theta.sin()).round() as i32;
                if center_x >= 0 && center_x < width && center_y >= 0 && center_y < height {
                    let key = (center_x, center_y, radius);
                    *accumulator.entry(key).or_insert(0) += 1;
                }
            }
        }

        let mut circles = Vec::new();
        let mut centers: Vec<(i32, i32, i32)> = accumulator
            .iter()
            .filter(|&(_, &count)| count as f64 > self.param2)
            .map(|(&(x, y, r), &count)| (x, y, count))
            .collect();

        centers.sort_by(|a, b| b.2.cmp(&a.2));

        let mut selected = Vec::new();
        for (cx, cy, _) in centers {
            let mut too_close = false;
            for &(sx, sy, _) in &selected {
                let dist = ((cx - sx) * (cx - sx) + (cy - sy) * (cy - sy)) as f64;
                if dist < self.min_dist * self.min_dist {
                    too_close = true;
                    break;
                }
            }
            if !too_close {
                let mut best_r = min_radius;
                let mut best_count = 0;
                for radius in min_radius..=max_radius {
                    if let Some(&count) = accumulator.get(&(cx, cy, radius)) {
                        if count > best_count {
                            best_count = count;
                            best_r = radius;
                        }
                    }
                }
                selected.push((cx, cy, best_r));
                circles.push(Circle {
                    center: (cx as f64, cy as f64),
                    radius: best_r as f64,
                });
            }
        }

        circles
    }
}

impl Default for HoughCircles {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Contour Detection
// ============================================================================

/// Contour retrieval modes
#[derive(Debug, Clone, Copy)]
pub enum RetrievalMode {
    External,
    List,
    CComp,
    Tree,
}

/// Contour approximation methods
#[derive(Debug, Clone, Copy)]
pub enum ApproxMethod {
    None,
    Simple,
}

fn follow_contour(gray: &[f64], width: i32, height: i32, start: (i32, i32), visited: &mut Vec<Vec<bool>>) -> Vec<Point> {
    let mut contour = Vec::new();
    let mut queue = VecDeque::new();
    queue.push_back(start);
    
    while let Some((x, y)) = queue.pop_front() {
        if x < 0 || x >= width || y < 0 || y >= height { continue; }
        if visited[y as usize][x as usize] { continue; }
        
        let idx = (y * width + x) as usize;
        if gray[idx] > 128.0 {
            visited[y as usize][x as usize] = true;
            contour.push(Point::new(x as f64, y as f64));
            
            for dy in -1..=1 {
                for dx in -1..=1 {
                    if dx == 0 && dy == 0 { continue; }
                    queue.push_back((x + dx, y + dy));
                }
            }
        }
    }
    
    contour
}

/// Find contours in binary image
pub fn find_contours(image: &ImageBuffer, _mode: RetrievalMode) -> Vec<Contour> {
    let gray = to_grayscale(image);
    let width = image.width as i32;
    let height = image.height as i32;
    let mut visited = vec![vec![false; width as usize]; height as usize];
    let mut contours = Vec::new();

    for y in 0..height {
        for x in 0..width {
            if !visited[y as usize][x as usize] {
                let idx = (y * width + x) as usize;
                if gray[idx] > 128.0 {
                    let points = follow_contour(&gray, width, height, (x, y), &mut visited);
                    if points.len() > 2 {
                        let area = polygon_area(&points);
                        let perimeter = polygon_perimeter(&points);
                        let (min_x, min_y, max_x, max_y) = bounding_box(&points);
                        contours.push(Contour {
                            points,
                            area,
                            perimeter,
                            bounding_rect: (min_x, min_y, max_x - min_x, max_y - min_y),
                        });
                    }
                }
            }
        }
    }

    contours
}

fn polygon_area(points: &[Point]) -> f64 {
    let n = points.len();
    if n < 3 { return 0.0; }
    
    let mut area = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        area += points[i].x * points[j].y;
        area -= points[j].x * points[i].y;
    }
    area.abs() / 2.0
}

fn polygon_perimeter(points: &[Point]) -> f64 {
    let n = points.len();
    if n < 2 { return 0.0; }
    
    let mut perimeter = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        perimeter += points[i].distance_to(&points[j]);
    }
    perimeter
}

fn bounding_box(points: &[Point]) -> (i32, i32, i32, i32) {
    if points.is_empty() { return (0, 0, 0, 0); }
    
    let mut min_x = f64::INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    
    for p in points {
        min_x = min_x.min(p.x);
        min_y = min_y.min(p.y);
        max_x = max_x.max(p.x);
        max_y = max_y.max(p.y);
    }
    
    (min_x as i32, min_y as i32, max_x as i32, max_y as i32)
}

// ============================================================================
// Connected Component Labeling
// ============================================================================

/// Label connected components in binary image
pub fn connected_components(image: &ImageBuffer) -> (ImageBuffer, i32) {
    let gray = to_grayscale(image);
    let width = image.width as i32;
    let height = image.height as i32;
    
    let mut labels = vec![-1i32; (width * height) as usize];
    let mut next_label = 0i32;
    let mut equivalences: HashMap<i32, i32> = HashMap::new();

    // First pass: assign provisional labels
    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            if gray[idx] > 128.0 {
                let mut neighbors = Vec::new();
                
                if x > 0 {
                    let left_idx = (y * width + x - 1) as usize;
                    if labels[left_idx] >= 0 {
                        neighbors.push(labels[left_idx]);
                    }
                }
                if y > 0 {
                    let top_idx = ((y - 1) * width + x) as usize;
                    if labels[top_idx] >= 0 {
                        neighbors.push(labels[top_idx]);
                    }
                }

                if neighbors.is_empty() {
                    labels[idx] = next_label;
                    next_label += 1;
                } else {
                    let min_label = *neighbors.iter().min().unwrap();
                    labels[idx] = min_label;
                    
                    for &n in &neighbors {
                        if n != min_label {
                            equivalences.insert(n, min_label);
                        }
                    }
                }
            }
        }
    }

    // Resolve equivalences
    let mut label_map: HashMap<i32, i32> = HashMap::new();
    let mut final_label = 0i32;
    
    for label in 0..next_label {
        let mut root = label;
        while let Some(&eq) = equivalences.get(&root) {
            root = eq;
        }
        if root != label {
            if let Some(&fl) = label_map.get(&root) {
                label_map.insert(label, fl);
            } else {
                label_map.insert(label, final_label);
                label_map.insert(root, final_label);
                final_label += 1;
            }
        } else if !label_map.contains_key(&label) {
            label_map.insert(label, final_label);
            final_label += 1;
        }
    }

    // Second pass: resolve labels
    let mut out = ImageBuffer::new(image.width, image.height);
    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) as usize;
            if labels[idx] >= 0 {
                let fl = label_map.get(&labels[idx]).copied().unwrap_or(0);
                let color = ((fl as f64 / final_label as f64) * 255.0) as u8;
                out.set_pixel(x as u32, y as u32, [color, color, color, 255]);
            }
        }
    }

    (out, final_label)
}

// ============================================================================
// Template Matching
// ============================================================================

/// Template matching methods
#[derive(Debug, Clone, Copy)]
pub enum MatchMethod {
    SqDiff,
    NormSqDiff,
    CrossCorr,
    NormCrossCorr,
    Coeff,
    NormCoeff,
}

/// Find template in image
pub fn match_template(image: &ImageBuffer, template: &ImageBuffer, method: MatchMethod) -> ImageBuffer {
    let gray = to_grayscale(image);
    let tpl_gray = to_grayscale(template);
    
    let img_w = image.width as i32;
    let img_h = image.height as i32;
    let tpl_w = template.width as i32;
    let tpl_h = template.height as i32;
    
    let out_w = img_w - tpl_w + 1;
    let out_h = img_h - tpl_h + 1;
    
    if out_w <= 0 || out_h <= 0 {
        return ImageBuffer::new(1, 1);
    }
    
    let mut result = ImageBuffer::new(out_w as u32, out_h as u32);
    
    // Calculate template mean
    let tpl_mean: f64 = tpl_gray.iter().sum::<f64>() / tpl_gray.len() as f64;
    
    // Pre-compute template standard deviation
    let tpl_var_sum: f64 = tpl_gray.iter().map(|&x| (x - tpl_mean).powi(2)).sum::<f64>();
    let tpl_std = (tpl_var_sum / tpl_gray.len() as f64).sqrt();
    
    for y in 0..out_h {
        for x in 0..out_w {
            let mut sum = 0.0f64;
            let mut sum_sq = 0.0f64;
            let mut count = 0i32;
            
            for ty in 0..tpl_h {
                for tx in 0..tpl_w {
                    let img_x = x + tx;
                    let img_y = y + ty;
                    let img_idx = (img_y * img_w + img_x) as usize;
                    let tpl_idx = (ty * tpl_w + tx) as usize;
                    
                    let img_val = gray[img_idx];
                    let tpl_val = tpl_gray[tpl_idx];
                    
                    sum += img_val;
                    sum_sq += img_val * img_val;
                    count += 1;
                }
            }
            
            let mean = sum / count as f64;
            let variance = (sum_sq / count as f64) - mean * mean;
            let img_std = variance.sqrt().max(1e-10);
            
            let correlation = match method {
                MatchMethod::SqDiff | MatchMethod::NormSqDiff => {
                    let mut diff = 0.0f64;
                    for ty in 0..tpl_h {
                        for tx in 0..tpl_w {
                            let img_x = x + tx;
                            let img_y = y + ty;
                            let img_idx = (img_y * img_w + img_x) as usize;
                            let tpl_idx = (ty * tpl_w + tx) as usize;
                            let d = gray[img_idx] - tpl_gray[tpl_idx];
                            diff += d * d;
                        }
                    }
                    diff
                }
                MatchMethod::CrossCorr | MatchMethod::NormCrossCorr => {
                    let mut corr = 0.0f64;
                    for ty in 0..tpl_h {
                        for tx in 0..tpl_w {
                            let img_x = x + tx;
                            let img_y = y + ty;
                            let img_idx = (img_y * img_w + img_x) as usize;
                            let tpl_idx = (ty * tpl_w + tx) as usize;
                            corr += gray[img_idx] * tpl_gray[tpl_idx];
                        }
                    }
                    corr
                }
                MatchMethod::Coeff | MatchMethod::NormCoeff => {
                    let mut corr = 0.0f64;
                    for ty in 0..tpl_h {
                        for tx in 0..tpl_w {
                            let img_x = x + tx;
                            let img_y = y + ty;
                            let img_idx = (img_y * img_w + img_x) as usize;
                            let tpl_idx = (ty * tpl_w + tx) as usize;
                            corr += (gray[img_idx] - mean) * (tpl_gray[tpl_idx] - tpl_mean);
                        }
                    }
                    corr
                }
            };
            
            let norm_corr = match method {
                MatchMethod::NormSqDiff => correlation / (img_std * tpl_std * tpl_gray.len() as f64),
                MatchMethod::NormCrossCorr => correlation / (img_std * tpl_std * tpl_gray.len() as f64),
                MatchMethod::NormCoeff => correlation / (img_std * tpl_std * tpl_gray.len() as f64),
                _ => correlation,
            };
            
            let idx = (y * out_w + x) as usize;
            let value = match method {
                MatchMethod::SqDiff | MatchMethod::NormSqDiff => {
                    (-norm_corr * 255.0).clamp(0.0, 255.0) as u8
                }
                _ => {
                    (norm_corr.clamp(-1.0, 1.0) * 0.5 + 0.5) * 255.0) as u8
                }
            };
            
            result.set_pixel(x as u32, y as u32, [value, value, value, 255]);
        }
    }
    
    result
}

// ============================================================================
// HOG Descriptor
// ============================================================================

/// HOG (Histogram of Oriented Gradients) descriptor
pub struct HogDescriptor {
    pub cell_size: i32,
    pub block_size: i32,
    pub n_bins: i32,
    pub win_stride: i32,
}

impl HogDescriptor {
    pub fn new() -> Self {
        Self {
            cell_size: 8,
            block_size: 2,
            n_bins: 9,
            win_stride: 8,
        }
    }

    pub fn compute(&self, image: &ImageBuffer) -> Vec<f32> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;

        let (gradient_x, gradient_y) = compute_gradients(&gray, image.width, image.height);

        let cells_x = (width / self.cell_size) as usize;
        let cells_y = (height / self.cell_size) as usize;
        
        // Compute cell histograms
        let mut cell_histograms: Vec<Vec<Vec<f64>>> = vec![vec![vec![0.0; self.n_bins as usize]; cells_x]; cells_y];

        for cy in 0..cells_y {
            for cx in 0..cells_x {
                let cell_x = cx * self.cell_size as usize;
                let cell_y = cy * self.cell_size as usize;

                for ly in 0..self.cell_size {
                    for lx in 0..self.cell_size {
                        let x = (cell_x + lx) as i32;
                        let y = (cell_y + ly) as i32;
                        if x >= width || y >= height { continue; }

                        let idx = (y * width + x) as usize;
                        let magnitude = (gradient_x[idx] * gradient_x[idx] + gradient_y[idx] * gradient_y[idx]).sqrt();
                        let angle = ((gradient_y[idx].atan2(gradient_x[idx]) + PI) * self.n_bins as f64 / (2.0 * PI)) as usize % self.n_bins as usize;

                        cell_histograms[cy][cx][angle] += magnitude;
                    }
                }
            }
        }

        // Block normalization
        let blocks_x = (cells_x - self.block_size as usize + 1).max(1);
        let blocks_y = (cells_y - self.block_size as usize + 1).max(1);
        let mut descriptors = Vec::new();

        for by in 0..blocks_y {
            for bx in 0..blocks_x {
                let mut block_hist = Vec::new();
                
                for ky in 0..self.block_size {
                    for kx in 0..self.block_size {
                        let cy = by + ky as usize;
                        let cx = bx + kx as usize;
                        if cy < cells_y && cx < cells_x {
                            block_hist.extend_from_slice(&cell_histograms[cy][cx]);
                        }
                    }
                }

                // Normalize block
                let norm: f64 = block_hist.iter().map(|&x| x * x).sum::<f64>().sqrt().max(1e-10);
                for val in &mut block_hist {
                    descriptors.push((*val / norm) as f32);
                }
            }
        }

        descriptors
    }
}

impl Default for HogDescriptor {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// LBP (Local Binary Patterns)
// ============================================================================

/// LBP (Local Binary Patterns) feature extractor
pub struct LbpExtractor {
    radius: i32,
    n_points: i32,
}

impl LbpExtractor {
    pub fn new() -> Self {
        Self {
            radius: 1,
            n_points: 8,
        }
    }

    pub fn compute(&self, image: &ImageBuffer) -> Vec<u32> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;
        let mut lbp = Vec::with_capacity((width * height) as usize);

        let mut get_point = |angle: f64| -> (i32, i32) {
            let x = (angle.cos() * self.radius as f64).round() as i32;
            let y = (angle.sin() * self.radius as f64).round() as i32;
            (x, y)
        };

        for y in self.radius..height - self.radius {
            for x in self.radius..width - self.radius {
                let center_idx = (y * width + x) as usize;
                let center_val = gray[center_idx];

                let mut lbp_val = 0u32;
                for i in 0..self.n_points {
                    let angle = 2.0 * PI * i as f64 / self.n_points as f64;
                    let (dx, dy) = get_point(angle);
                    let nx = x + dx;
                    let ny = y + dy;
                    let idx = (ny * width + nx) as usize;
                    
                    if gray[idx] >= center_val {
                        lbp_val |= 1 << i;
                    }
                }
                lbp.push(lbp_val);
            }
        }

        lbp
    }

    pub fn compute_histogram(&self, image: &ImageBuffer, n_bins: usize) -> Vec<u32> {
        let lbp = self.compute(image);
        let mut hist = vec![0u32; n_bins];

        for val in lbp {
            let bin = ((val as usize * n_bins) >> 16).min(n_bins - 1);
            hist[bin] += 1;
        }

        hist
    }
}

impl Default for LbpExtractor {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// CENSURE Detector
// ============================================================================

/// CENSURE (Center Surround Extremas) detector
pub struct CensureDetector {
    scale_count: i32,
}

impl CensureDetector {
    pub fn new() -> Self {
        Self {
            scale_count: 7,
        }
    }

    pub fn detect(&self, image: &ImageBuffer) -> Vec<KeyPoint> {
        let gray = to_grayscale(image);
        let width = image.width as i32;
        let height = image.height as i32;
        let mut keypoints = Vec::new();

        let scales = vec![5, 10, 15, 20, 25, 30, 35];

        for &scale in &scales {
            if scale >= width.min(height) / 4 { continue; }

            for y in (scale + 1)..(height - scale - 1) {
                for x in (scale + 1)..(width - scale - 1) {
                    let idx = (y * width + x) as usize;
                    let center_val = gray[idx];

                    let mut min_vals = Vec::new();
                    let mut max_vals = Vec::new();

                    let patterns = [
                        vec![(-scale, 0), (-scale/2, 0), (scale/2, 0), (scale, 0)],
                        vec![(0, -scale), (0, -scale/2), (0, scale/2), (0, scale)],
                        vec![(-scale, -scale), (-scale, scale), (scale, -scale), (scale, scale)],
                    ];

                    for pattern in &patterns {
                        let mut min_surround = f64::INFINITY;
                        let mut max_surround = f64::NEG_INFINITY;
                        
                        for &(dx, dy) in pattern {
                            let nidx = ((y + dy) * width + (x + dx)) as usize;
                            min_surround = min_surround.min(gray[nidx]);
                            max_surround = max_surround.max(gray[nidx]);
                        }
                        min_vals.push(min_surround);
                        max_vals.push(max_surround);
                    }

                    let is_min = min_vals.iter().all(|&m| center_val < m - 5.0);
                    let is_max = max_vals.iter().all(|&m| center_val > m + 5.0);

                    if is_min || is_max {
                        keypoints.push(KeyPoint::new(x as f64, y as f64)
                            .with_size(scale as f64)
                            .with_response(if is_max { center_val } else { -center_val }));
                    }
                }
            }
        }

        keypoints
    }
}

impl Default for CensureDetector {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Descriptor Matcher
// ============================================================================

/// Simple descriptor matcher
pub struct DescriptorMatcher {
    norm_type: NormType,
}

impl DescriptorMatcher {
    pub fn new(norm_type: NormType) -> Self {
        Self { norm_type }
    }

    pub fn match_descriptors(&self, query: &[Vec<u8>], train: &[Vec<u8>]) -> Vec<DMatch> {
        let mut matches = Vec::new();

        for (q_idx, q_desc) in query.iter().enumerate() {
            let mut best_dist = f64::MAX;
            let mut best_idx = 0;

            for (t_idx, t_desc) in train.iter().enumerate() {
                let dist = match self.norm_type {
                    NormType::Hamming => self.hamming_distance(q_desc, t_desc),
                    NormType::L1 => self.l1_distance(q_desc, t_desc),
                    NormType::L2 => self.l2_distance(q_desc, t_desc),
                };

                if dist < best_dist {
                    best_dist = dist;
                    best_idx = t_idx;
                }
            }

            matches.push(DMatch::new(q_idx as i32, best_idx as i32, best_dist));
        }

        matches.sort_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal));
        matches
    }

    fn hamming_distance(&self, a: &[u8], b: &[u8]) -> f64 {
        let mut dist = 0u32;
        for i in 0..a.len().min(b.len()) {
            dist += (a[i] ^ b[i]).count_ones();
        }
        dist as f64
    }

    fn l1_distance(&self, a: &[u8], b: &[u8]) -> f64 {
        let mut sum = 0.0f64;
        for i in 0..a.len().min(b.len()) {
            sum += (a[i] as f64 - b[i] as f64).abs();
        }
        sum
    }

    fn l2_distance(&self, a: &[u8], b: &[u8]) -> f64 {
        let mut sum = 0.0f64;
        for i in 0..a.len().min(b.len()) {
            let diff = a[i] as f64 - b[i] as f64;
            sum += diff * diff;
        }
        sum.sqrt()
    }
}

impl Default for DescriptorMatcher {
    fn default() -> Self {
        Self::new(NormType::Hamming)
    }
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Draw keypoints on an image
pub fn draw_keypoints(image: &mut ImageBuffer, keypoints: &[KeyPoint], color: Scalar) {
    for kp in keypoints {
        let radius = (kp.size / 2.0).max(1.0) as u32;
        draw_circle(image, kp.x as i32, kp.y as i32, radius, color, -1);
    }
}

/// Draw circles on image
pub fn draw_circle(image: &mut ImageBuffer, cx: i32, cy: i32, radius: u32, color: Scalar, _thickness: i32) {
    let color_arr = color.as_u8_array();
    let r = radius as f64;
    let r_sq = r * r;

    let y_start = (cy as f64 - r - 0.5).ceil() as i32;
    let y_end = (cy as f64 + r + 0.5).floor() as i32;
    let x_start = (cx as f64 - r - 0.5).ceil() as i32;
    let x_end = (cx as f64 + r + 0.5).floor() as i32;

    for py in y_start..=y_end {
        for px in x_start..=x_end {
            let dx = px as f64 - cx as f64 + 0.5;
            let dy = py as f64 - cy as f64 + 0.5;
            let dist_sq = dx * dx + dy * dy;

            if dist_sq <= r_sq {
                if px >= 0 && px < image.width as i32 && py >= 0 && py < image.height as i32 {
                    let idx = ((py as u32 * image.width + px as u32) * 4) as usize;
                    image.data[idx..idx + 4].copy_from_slice(&color_arr);
                }
            }
        }
    }
}

/// Draw lines on image
pub fn draw_line(image: &mut ImageBuffer, x1: i32, y1: i32, x2: i32, y2: i32, color: Scalar, _thickness: i32) {
    let color_arr = color.as_u8_array();
    let dx = (x2 - x1).abs();
    let dy = (y2 - y1).abs();
    let sx = if x1 < x2 { 1 } else { -1 };
    let sy = if y1 < y2 { 1 } else { -1 };
    let mut err = dx - dy;

    let mut x = x1;
    let mut y = y1;

    loop {
        if x >= 0 && x < image.width as i32 && y >= 0 && y < image.height as i32 {
            let idx = ((y as u32 * image.width + x as u32) * 4) as usize;
            image.data[idx..idx + 4].copy_from_slice(&color_arr);
        }

        if x == x2 && y == y2 { break; }

        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x += sx;
        }
        if e2 < dx {
            err += dx;
            y += sy;
        }
    }
}

/// Compute match visualization
pub fn draw_matches(
    image1: &mut ImageBuffer,
    image2: &mut ImageBuffer,
    keypoints1: &[KeyPoint],
    keypoints2: &[KeyPoint],
    matches: &[DMatch],
    color: Scalar,
) {
    let offset_x = image1.width;

    for kp in keypoints1 {
        draw_circle(image1, kp.x as i32, kp.y as i32, 3, color, -1);
    }

    for kp in keypoints2 {
        draw_circle(image2, (kp.x + offset_x as f64) as i32, kp.y as i32, 3, color, -1);
    }

    for m in matches.iter().take(50) {
        let kp1 = &keypoints1[m.query_idx as usize];
        let kp2 = &keypoints2[m.train_idx as usize];

        let p1 = Point::new(kp1.x, kp1.y);
        let p2 = Point::new(kp2.x + offset_x as f64, kp2.y);

        let steps = 50;
        for i in 0..steps {
            let t = i as f64 / steps as f64;
            let x = p1.x + (p2.x - p1.x) * t;
            let y = p1.y + (p2.y - p1.y) * t;
            draw_circle(image1, x as i32, y as i32, 1, color, -1);
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_harris_detector() {
        let mut img = ImageBuffer::new(100, 100);
        for y in 40..60 {
            for x in 40..60 {
                img.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        
        let detector = HarrisDetector::new();
        let corners = detector.detect(&img);
        assert!(!corners.is_empty());
    }

    #[test]
    fn test_fast_detector() {
        let img = ImageBuffer::new(100, 100);
        let detector = FastDetector::new();
        let keypoints = detector.detect(&img);
        assert!(keypoints.len() < 1000);
    }

    #[test]
    fn test_orb_descriptor() {
        let img = ImageBuffer::new(100, 100);
        let orb = OrbDescriptor::new();
        let (keypoints, descriptors) = orb.detect_and_compute(&img);
        assert_eq!(keypoints.len(), descriptors.len());
    }

    #[test]
    fn test_hough_lines() {
        let mut img = ImageBuffer::new(200, 200);
        draw_line(&mut img, 10, 10, 190, 10, Scalar::new3(255.0, 255.0, 255.0), 1);
        
        let detector = HoughLines::new();
        let lines = detector.detect(&img);
        assert!(!lines.is_empty());
    }

    #[test]
    fn test_hough_circles() {
        let mut img = ImageBuffer::new(100, 100);
        let center = 50;
        for angle in 0..360 {
            let rad = angle as f64 * PI / 180.0;
            let x = center as f64 + 20.0 * rad.cos();
            let y = center as f64 + 20.0 * rad.sin();
            img.set_pixel(x as u32, y as u32, [255, 255, 255, 255]);
        }
        
        let detector = HoughCircles::new();
        let circles = detector.detect(&img);
        assert!(!circles.is_empty());
    }

    #[test]
    fn test_connected_components() {
        let mut img = ImageBuffer::new(50, 50);
        for y in 10..20 {
            for x in 10..20 {
                img.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        
        let (labels, count) = connected_components(&img);
        assert!(count >= 1);
    }

    #[test]
    fn test_hog_descriptor() {
        let img = ImageBuffer::new(64, 64);
        let hog = HogDescriptor::new();
        let desc = hog.compute(&img);
        assert!(!desc.is_empty());
    }

    #[test]
    fn test_lbp_extractor() {
        let img = ImageBuffer::new(50, 50);
        let lbp = LbpExtractor::new();
        let features = lbp.compute(&img);
        assert!(!features.is_empty());
    }

    #[test]
    fn test_template_matching() {
        let mut img = ImageBuffer::new(100, 100);
        for y in 40..60 {
            for x in 40..60 {
                img.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        
        let mut template = ImageBuffer::new(10, 10);
        template.fill([255, 255, 255, 255]);
        
        let result = match_template(&img, &template, MatchMethod::NormCrossCorr);
        assert!(result.width > 0 && result.height > 0);
    }

    #[test]
    fn test_find_contours() {
        let mut img = ImageBuffer::new(50, 50);
        for y in 10..40 {
            for x in 10..40 {
                img.set_pixel(x, y, [255, 255, 255, 255]);
            }
        }
        
        let contours = find_contours(&img, RetrievalMode::External);
        assert!(!contours.is_empty());
    }
}
