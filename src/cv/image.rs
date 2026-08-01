// src/cv/image.rs
//! Comprehensive Image Processing Module for WClang
//! 
//! Provides complete image I/O, color conversions, filtering, morphological operations,
//! edge detection, transformations, histogram operations, drawing primitives, and more.
//! Uses the `image` crate (v0.24) for I/O operations.

use std::f64::consts::PI;
use std::path::Path;
use image::{DynamicImage, GenericImageView, ImageBuffer as ImgBuffer, Rgba, RgbaImage, codecs::png::PngEncoder, codecs::jpeg::JpegEncoder, codecs::bmp::BmpEncoder, codecs::gif::GifEncoder, codecs::tga::TgaEncoder, codecs::tiff::TiffEncoder, ImageEncoder};
use std::fs::File;
use std::io::{BufWriter, Write};

// ============================================================================
// Core Structures
// ============================================================================

/// Image buffer with RGBA pixels
#[derive(Debug, Clone)]
pub struct ImageBuffer {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>, // RGBA format
}

impl ImageBuffer {
    /// Create a new empty image buffer
    pub fn new(width: u32, height: u32) -> Self {
        ImageBuffer {
            width,
            height,
            data: vec![0; (width * height * 4) as usize],
        }
    }

    /// Create from raw RGBA data
    pub fn from_raw(width: u32, height: u32, data: Vec<u8>) -> Self {
        assert_eq!(data.len(), (width * height * 4) as usize, "Data size mismatch");
        ImageBuffer { width, height, data }
    }

    /// Get pixel at (x, y) as RGBA
    pub fn get_pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        Some([self.data[idx], self.data[idx + 1], self.data[idx + 2], self.data[idx + 3]])
    }

    /// Set pixel at (x, y)
    pub fn set_pixel(&mut self, x: u32, y: u32, pixel: [u8; 4]) {
        if x >= self.width || y >= self.height {
            return;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        self.data[idx..idx + 4].copy_from_slice(&pixel);
    }

    /// Get pixel as mutable reference
    pub fn get_pixel_mut(&mut self, x: u32, y: u32) -> Option<&mut [u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y * self.width + x) * 4) as usize;
        unsafe {
            Some(std::slice::from_raw_parts_mut(
                self.data.as_mut_ptr().add(idx),
                4,
            ).try_into().unwrap())
        }
    }

    /// Get grayscale value at (x, y)
    pub fn get_gray(&self, x: u32, y: u32) -> Option<u8> {
        self.get_pixel(x, y).map(|p| ((p[0] as u16 + p[1] as u16 + p[2] as u16) / 3) as u8)
    }

    /// Fill entire image with a color
    pub fn fill(&mut self, color: [u8; 4]) {
        for chunk in self.data.chunks_mut(4) {
            chunk.copy_from_slice(&color);
        }
    }

    /// Create a deep copy
    pub fn clone(&self) -> ImageBuffer {
        ImageBuffer {
            width: self.width,
            height: self.height,
            data: self.data.clone(),
        }
    }

    /// Get total number of pixels
    pub fn len(&self) -> usize {
        (self.width * self.height) as usize
    }

    /// Check if image is empty
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Point structure for geometric operations
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Point { x, y }
    }

    pub fn as_tuple(&self) -> (f64, f64) {
        (self.x, self.y)
    }

    pub fn distance_to(&self, other: &Point) -> f64 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    pub fn rotate(&self, center: &Point, angle: f64) -> Point {
        let cos_a = angle.to_radians().cos();
        let sin_a = angle.to_radians().sin();
        let dx = self.x - center.x;
        let dy = self.y - center.y;
        Point {
            x: center.x + dx * cos_a - dy * sin_a,
            y: center.y + dx * sin_a + dy * cos_a,
        }
    }
}

/// Rectangle structure
#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> Self {
        Rect { x, y, width, height }
    }

    pub fn contains(&self, point: &Point) -> bool {
        point.x >= self.x as f64
            && point.x < (self.x + self.width as i32) as f64
            && point.y >= self.y as f64
            && point.y < (self.y + self.height as i32) as f64
    }
}

/// Size structure
#[derive(Debug, Clone, Copy)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub fn new(width: u32, height: u32) -> Self {
        Size { width, height }
    }
}

/// Scalar color value (RGBA as f64)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scalar {
    pub val: [f64; 4],
}

impl Scalar {
    pub fn new(v0: f64) -> Self {
        Scalar { val: [v0, v0, v0, 255.0] }
    }

    pub fn new2(v0: f64, v1: f64) -> Self {
        Scalar { val: [v0, v1, 0.0, 255.0] }
    }

    pub fn new3(v0: f64, v1: f64, v2: f64) -> Self {
        Scalar { val: [v0, v1, v2, 255.0] }
    }

    pub fn new4(v0: f64, v1: f64, v2: f64, v3: f64) -> Self {
        Scalar { val: [v0, v1, v2, v3] }
    }

    pub fn as_u8_array(&self) -> [u8; 4] {
        [
            self.val[0].clamp(0.0, 255.0) as u8,
            self.val[1].clamp(0.0, 255.0) as u8,
            self.val[2].clamp(0.0, 255.0) as u8,
            self.val[3].clamp(0.0, 255.0) as u8,
        ]
    }

    pub fn to_bgr(&self) -> Self {
        Scalar { val: [self.val[2], self.val[1], self.val[0], self.val[3]] }
    }

    pub fn to_gray(&self) -> f64 {
        (self.val[0] * 0.299 + self.val[1] * 0.587 + self.val[2] * 0.114).clamp(0.0, 255.0)
    }
}

/// Interpolation methods for resizing and transformations
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Interpolation {
    Nearest,
    Linear,
    Cubic,
    Lanczos3,
}

impl Default for Interpolation {
    fn default() -> Self {
        Interpolation::Linear
    }
}

/// Border types for edge handling
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BorderType {
    Constant,
    Replicate,
    Reflect,
    Wrap,
}

impl Default for BorderType {
    fn default() -> Self {
        BorderType::Constant
    }
}

/// Color space enumeration
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ColorSpace {
    Gray,
    RGB,
    HSV,
    Lab,
    YUV,
    CMYK,
}

impl ColorSpace {
    pub fn channels(&self) -> u32 {
        match self {
            ColorSpace::Gray => 1,
            _ => 3,
        }
    }
}

/// Kernel for morphological operations and convolution
#[derive(Debug, Clone)]
pub struct Kernel {
    pub data: Vec<f64>,
    pub rows: i32,
    pub cols: i32,
    pub anchor_x: i32,
    pub anchor_y: i32,
}

impl Kernel {
    pub fn new(rows: i32, cols: i32) -> Self {
        Kernel {
            data: vec![0.0; (rows * cols) as usize],
            rows,
            cols,
            anchor_x: cols / 2,
            anchor_y: rows / 2,
        }
    }

    pub fn from_data(data: Vec<f64>, rows: i32, cols: i32) -> Self {
        assert_eq!(data.len(), (rows * cols) as usize);
        Kernel {
            data,
            rows,
            cols,
            anchor_x: cols / 2,
            anchor_y: rows / 2,
        }
    }

    /// Create a rectangle kernel
    pub fn rectangle(rows: i32, cols: i32) -> Self {
        let mut kernel = Self::new(rows, cols);
        for val in &mut kernel.data {
            *val = 1.0;
        }
        kernel.normalize();
        kernel
    }

    /// Create an ellipse/circle kernel
    pub fn ellipse(rows: i32, cols: i32) -> Self {
        let mut kernel = Self::new(rows, cols);
        let center_x = cols as f64 / 2.0;
        let center_y = rows as f64 / 2.0;
        let radius_x = center_x;
        let radius_y = center_y;

        for y in 0..rows {
            for x in 0..cols {
                let dx = (x as f64 - center_x + 0.5) / radius_x;
                let dy = (y as f64 - center_y + 0.5) / radius_y;
                if dx * dx + dy * dy <= 1.0 {
                    let idx = (y * cols + x) as usize;
                    kernel.data[idx] = 1.0;
                }
            }
        }
        kernel.normalize();
        kernel
    }

    /// Create a cross-shaped kernel
    pub fn cross(rows: i32, cols: i32) -> Self {
        let mut kernel = Self::new(rows, cols);
        let center_x = cols / 2;
        let center_y = rows / 2;

        for y in 0..rows {
            for x in 0..cols {
                if x == center_x || y == center_y {
                    let idx = (y * cols + x) as usize;
                    kernel.data[idx] = 1.0;
                }
            }
        }
        kernel.normalize();
        kernel
    }

    /// Create a Gaussian kernel
    pub fn gaussian(size: i32, sigma: f64) -> Self {
        let mut kernel = Self::new(size, size);
        let center = size / 2;
        let two_sigma_sq = 2.0 * sigma * sigma;
        let mut sum = 0.0;

        for y in 0..size {
            for x in 0..size {
                let dx = (x - center) as f64;
                let dy = (y - center) as f64;
                let value = (-(dx * dx + dy * dy) / two_sigma_sq).exp();
                let idx = (y * size + x) as usize;
                kernel.data[idx] = value;
                sum += value;
            }
        }

        // Normalize
        for val in &mut kernel.data {
            *val /= sum;
        }
        kernel
    }

    /// Normalize kernel to sum to 1
    pub fn normalize(&mut self) {
        let sum: f64 = self.data.iter().sum();
        if sum > 0.0 {
            for val in &mut self.data {
                *val /= sum;
            }
        }
    }

    /// Get value at relative position from anchor
    pub fn get(&self, dy: i32, dx: i32) -> f64 {
        let y = self.anchor_y + dy;
        let x = self.anchor_x + dx;
        if y >= 0 && y < self.rows && x >= 0 && x < self.cols {
            let idx = (y * self.cols + x) as usize;
            self.data[idx]
        } else {
            0.0
        }
    }

    /// Set value at position
    pub fn set(&mut self, row: i32, col: i32, value: f64) {
        if row >= 0 && row < self.rows && col >= 0 && col < self.cols {
            let idx = (row * self.cols + col) as usize;
            self.data[idx] = value;
        }
    }
}

/// Line type for drawing
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LineType {
    Filled,
    Stroke(u32),
}

/// Font for text rendering (simplified)
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Font {
    Simple,
    Serif,
    SansSerif,
}

impl Default for Font {
    fn default() -> Self {
        Font::Simple
    }
}

// ============================================================================
// I/O Operations
// ============================================================================

/// Image information metadata
#[derive(Debug, Clone)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub format: String,
    pub color_type: String,
}

/// Read an image from file
pub fn img_read(path: &str) -> Result<ImageBuffer, String> {
    let img = image::open(path).map_err(|e| format!("Failed to read image: {}", e))?;
    Ok(dynamic_image_to_buffer(img))
}

/// Write an image to file (auto-detects format from extension)
pub fn img_write(path: &str, img: &ImageBuffer) -> Result<(), String> {
    let img_data = buffer_to_dynamic_image(img);
    
    let format = detect_format(path);
    match format {
        "png" => img_data.save_with_format(path, image::ImageFormat::Png)
            .map_err(|e| format!("Failed to write PNG: {}", e)),
        "jpg" | "jpeg" => img_data.save_with_format(path, image::ImageFormat::Jpeg)
            .map_err(|e| format!("Failed to write JPEG: {}", e)),
        "bmp" => img_data.save_with_format(path, image::ImageFormat::Bmp)
            .map_err(|e| format!("Failed to write BMP: {}", e)),
        "gif" => img_data.save_with_format(path, image::ImageFormat::Gif)
            .map_err(|e| format!("Failed to write GIF: {}", e)),
        "tga" => img_data.save_with_format(path, image::ImageFormat::Tga)
            .map_err(|e| format!("Failed to write TGA: {}", e)),
        "tiff" | "tif" => img_data.save_with_format(path, image::ImageFormat::Tiff)
            .map_err(|e| format!("Failed to write TIFF: {}", e)),
        _ => img_data.save(path).map_err(|e| format!("Failed to write image: {}", e)),
    }
}

/// Get image information without loading full data
pub fn img_info(path: &str) -> Result<ImageInfo, String> {
    let img = image::open(path).map_err(|e| format!("Failed to read image: {}", e))?;
    let (width, height) = img.dimensions();
    
    let channels = match img {
        DynamicImage::ImageLuma8(_) => 1,
        DynamicImage::ImageLumaA8(_) => 2,
        DynamicImage::ImageRgb8(_) | DynamicImage::ImageRgb16(_) => 3,
        DynamicImage::ImageRgba8(_) | DynamicImage::ImageRgba16(_) => 4,
        _ => 4,
    };

    let color_type = match channels {
        1 => "Grayscale",
        2 => "Grayscale+Alpha",
        3 => "RGB",
        4 => "RGBA",
        _ => "Unknown",
    }.to_string();

    let format = detect_format(path).to_uppercase();

    Ok(ImageInfo {
        width,
        height,
        channels,
        format,
        color_type,
    })
}

/// Create a thumbnail of an image
pub fn img_thumbnail(path: &str, max_size: u32) -> Result<ImageBuffer, String> {
    let img = image::open(path).map_err(|e| format!("Failed to read image: {}", e))?;
    let thumbnail = img.thumbnail(max_size, max_size);
    Ok(dynamic_image_to_buffer(thumbnail))
}

/// Resize an image with the specified filter
pub fn img_resize(img: &ImageBuffer, width: u32, height: u32, filter: Interpolation) -> ImageBuffer {
    resize_interpolate(img, width, height, filter)
}

/// Convert image between color spaces
pub fn img_convert(img: &ImageBuffer, color_space: ColorSpace) -> ImageBuffer {
    match color_space {
        ColorSpace::Gray => rgb_to_grayscale(img),
        ColorSpace::HSV => rgb_to_hsv(img),
        ColorSpace::Lab => rgb_to_lab(img),
        ColorSpace::YUV => rgb_to_yuv(img),
        ColorSpace::CMYK => rgb_to_cmyk(img),
        ColorSpace::RGB => img.clone(),
    }
}

/// Detect image format from file extension
fn detect_format(path: &str) -> String {
    let path = Path::new(path);
    path.extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_lowercase()
}

// ============================================================================
// Color Conversion
// ============================================================================

/// Convert RGB image to grayscale
pub fn rgb_to_grayscale(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let r = img.data[idx] as f64;
            let g = img.data[idx + 1] as f64;
            let b = img.data[idx + 2] as f64;
            let gray = (0.299 * r + 0.587 * g + 0.114 * b) as u8;
            let out_idx = idx;
            out.data[out_idx] = gray;
            out.data[out_idx + 1] = gray;
            out.data[out_idx + 2] = gray;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// Convert grayscale image to RGB
pub fn grayscale_to_rgb(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let gray = img.data[idx];
            let out_idx = idx;
            out.data[out_idx] = gray;
            out.data[out_idx + 1] = gray;
            out.data[out_idx + 2] = gray;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// Convert RGB to HSV
pub fn rgb_to_hsv(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let r = img.data[idx] as f64 / 255.0;
            let g = img.data[idx + 1] as f64 / 255.0;
            let b = img.data[idx + 2] as f64 / 255.0;

            let max_val = r.max(g).max(b);
            let min_val = r.min(g).min(b);
            let delta = max_val - min_val;

            // Value
            let v = max_val;

            // Saturation
            let s = if max_val > 0.0 { delta / max_val } else { 0.0 };

            // Hue
            let h = if delta < 1e-10 {
                0.0
            } else if max_val - r < 1e-10 {
                60.0 * (((g - b) / delta) % 6.0)
            } else if max_val - g < 1e-10 {
                60.0 * ((b - r) / delta + 2.0)
            } else {
                60.0 * ((r - g) / delta + 4.0)
            };

            let h = if h < 0.0 { h + 360.0 } else { h };

            let out_idx = idx;
            out.data[out_idx] = (h / 360.0 * 255.0) as u8;
            out.data[out_idx + 1] = (s * 255.0) as u8;
            out.data[out_idx + 2] = (v * 255.0) as u8;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// Convert HSV to RGB
pub fn hsv_to_rgb(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let h = img.data[idx] as f64 / 255.0 * 360.0;
            let s = img.data[idx + 1] as f64 / 255.0;
            let v = img.data[idx + 2] as f64 / 255.0;

            let c = v * s;
            let x_offset = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
            let m = v - c;

            let (r_prime, g_prime, b_prime) = if h < 60.0 {
                (c, x_offset, 0.0)
            } else if h < 120.0 {
                (x_offset, c, 0.0)
            } else if h < 180.0 {
                (0.0, c, x_offset)
            } else if h < 240.0 {
                (0.0, x_offset, c)
            } else if h < 300.0 {
                (x_offset, 0.0, c)
            } else {
                (c, 0.0, x_offset)
            };

            let out_idx = idx;
            out.data[out_idx] = ((r_prime + m) * 255.0) as u8;
            out.data[out_idx + 1] = ((g_prime + m) * 255.0) as u8;
            out.data[out_idx + 2] = ((b_prime + m) * 255.0) as u8;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// RGB to CIE Lab color space conversion
pub fn rgb_to_lab(img: &ImageBuffer) -> ImageBuffer {
    // First convert to XYZ, then to Lab
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            
            // RGB to XYZ (sRGB)
            let r = img.data[idx] as f64 / 255.0;
            let g = img.data[idx + 1] as f64 / 255.0;
            let b = img.data[idx + 2] as f64 / 255.0;

            let r = if r > 0.04045 { ((r + 0.055) / 1.055).powf(2.4) } else { r / 12.92 };
            let g = if g > 0.04045 { ((g + 0.055) / 1.055).powf(2.4) } else { g / 12.92 };
            let b = if b > 0.04045 { ((b + 0.055) / 1.055).powf(2.4) } else { b / 12.92 };

            let x = r * 0.4124564 + g * 0.3575761 + b * 0.1804375;
            let y = r * 0.2126729 + g * 0.7151522 + b * 0.0721750;
            let z = r * 0.0193339 + g * 0.1191920 + b * 0.9503041;

            // XYZ to Lab (D65 illuminant)
            let x = x / 0.95047;
            let y = y / 1.00000;
            let z = z / 1.08883;

            let f = |t: f64| if t > 0.008856 { t.powf(1.0/3.0) } else { 7.787 * t + 16.0/116.0 };
            
            let fx = f(x);
            let fy = f(y);
            let fz = f(z);

            let l = 116.0 * fy - 16.0;
            let a = 500.0 * (fx - fy);
            let b_val = 200.0 * (fy - fz);

            let out_idx = idx;
            out.data[out_idx] = (l / 100.0 * 255.0) as u8;
            out.data[out_idx + 1] = ((a + 128.0) / 255.0 * 255.0) as u8;
            out.data[out_idx + 2] = ((b_val + 128.0) / 255.0 * 255.0) as u8;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// RGB to YUV color space conversion
pub fn rgb_to_yuv(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let r = img.data[idx] as f64;
            let g = img.data[idx + 1] as f64;
            let b = img.data[idx + 2] as f64;

            let y_luma = 0.299 * r + 0.587 * g + 0.114 * b;
            let u = -0.147 * r - 0.289 * g + 0.435 * b + 128.0;
            let v = 0.615 * r - 0.515 * g - 0.100 * b + 128.0;

            let out_idx = idx;
            out.data[out_idx] = y_luma as u8;
            out.data[out_idx + 1] = u as u8;
            out.data[out_idx + 2] = v as u8;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// RGB to CMYK color space conversion
pub fn rgb_to_cmyk(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let r = img.data[idx] as f64 / 255.0;
            let g = img.data[idx + 1] as f64 / 255.0;
            let b = img.data[idx + 2] as f64 / 255.0;

            let k = 1.0 - r.max(g).max(b);
            let c = if k < 1.0 { (1.0 - r - k) / (1.0 - k) } else { 0.0 };
            let m = if k < 1.0 { (1.0 - g - k) / (1.0 - k) } else { 0.0 };
            let y_cmyk = if k < 1.0 { (1.0 - b - k) / (1.0 - k) } else { 0.0 };

            let out_idx = idx;
            out.data[out_idx] = (c * 255.0) as u8;
            out.data[out_idx + 1] = (m * 255.0) as u8;
            out.data[out_idx + 2] = (y_cmyk * 255.0) as u8;
            out.data[out_idx + 3] = ((1.0 - k) * 255.0) as u8; // K channel stored in alpha
        }
    }
    out
}

// ============================================================================
// Filtering Operations
// ============================================================================

/// Get pixel value with border handling
fn get_pixel_border(img: &ImageBuffer, x: i32, y: i32, border: BorderType) -> [f64; 4] {
    let (width, height) = (img.width as i32, img.height as i32);
    
    let (nx, ny) = match border {
        BorderType::Constant => {
            if x < 0 || x >= width || y < 0 || y >= height {
                return [0.0, 0.0, 0.0, 255.0];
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

    let idx = ((ny as u32 * img.width + nx as u32) * 4) as usize;
    [
        img.data[idx] as f64,
        img.data[idx + 1] as f64,
        img.data[idx + 2] as f64,
        img.data[idx + 3] as f64,
    ]
}

/// 2D convolution with arbitrary kernel
pub fn conv2d(img: &ImageBuffer, kernel: &Kernel, border: BorderType) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    let half_rows = kernel.rows / 2;
    let half_cols = kernel.cols / 2;

    for y in 0..img.height {
        for x in 0..img.width {
            let mut sum = [0.0, 0.0, 0.0, 0.0];
            
            for ky in -half_rows..=half_rows {
                for kx in -half_cols..=half_cols {
                    let pixel = get_pixel_border(
                        img,
                        x as i32 + kx,
                        y as i32 + ky,
                        border,
                    );
                    let kval = kernel.get(ky, kx);
                    sum[0] += pixel[0] * kval;
                    sum[1] += pixel[1] * kval;
                    sum[2] += pixel[2] * kval;
                    sum[3] += pixel[3] * kval;
                }
            }

            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = sum[0].clamp(0.0, 255.0) as u8;
            out.data[idx + 1] = sum[1].clamp(0.0, 255.0) as u8;
            out.data[idx + 2] = sum[2].clamp(0.0, 255.0) as u8;
            out.data[idx + 3] = sum[3].clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Gaussian blur
pub fn gaussian_blur(img: &ImageBuffer, sigma: f64) -> ImageBuffer {
    let size = ((sigma * 6.0).ceil() as i32 | 1); // Ensure odd
    let kernel = Kernel::gaussian(size, sigma);
    conv2d(img, &kernel, BorderType::Default)
}

/// Median blur
pub fn median_blur(img: &ImageBuffer, ksize: i32) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    let half = ksize / 2;

    for y in 0..img.height {
        for x in 0..img.width {
            let mut values = Vec::with_capacity((ksize * ksize) as usize);
            
            for ky in -half..=half {
                for kx in -half..=half {
                    let pixel = get_pixel_border(img, x as i32 + kx, y as i32 + ky, BorderType::Replicate);
                    let gray = (pixel[0] as u16 + pixel[1] as u16 + pixel[2] as u16) / 3;
                    values.push(gray);
                }
            }

            values.sort();
            let median = values[values.len() / 2] as u8;
            
            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = median;
            out.data[idx + 1] = median;
            out.data[idx + 2] = median;
            out.data[idx + 3] = 255;
        }
    }
    out
}

/// Bilateral filter
pub fn bilateral_filter(img: &ImageBuffer, d: i32, sigma_color: f64, sigma_space: f64) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    let half_d = d / 2;
    let two_sigma_color_sq = 2.0 * sigma_color * sigma_color;
    let two_sigma_space_sq = 2.0 * sigma_space * sigma_space;

    for y in 0..img.height {
        for x in 0..img.width {
            let center_pixel = get_pixel_border(img, x as i32, y as i32, BorderType::Replicate);
            let mut sum = [0.0, 0.0, 0.0, 0.0];
            let mut weight_sum = 0.0;

            for ky in -half_d..=half_d {
                for kx in -half_d..=half_d {
                    let pixel = get_pixel_border(
                        img,
                        x as i32 + kx,
                        y as i32 + ky,
                        BorderType::Replicate,
                    );

                    let color_diff = (pixel[0] - center_pixel[0]).powi(2)
                        + (pixel[1] - center_pixel[1]).powi(2)
                        + (pixel[2] - center_pixel[2]).powi(2);
                    let space_diff = (kx * kx + ky * ky) as f64;

                    let weight = (-color_diff / two_sigma_color_sq - space_diff / two_sigma_space_sq).exp();
                    
                    sum[0] += pixel[0] * weight;
                    sum[1] += pixel[1] * weight;
                    sum[2] += pixel[2] * weight;
                    sum[3] += pixel[3] * weight;
                    weight_sum += weight;
                }
            }

            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = (sum[0] / weight_sum).clamp(0.0, 255.0) as u8;
            out.data[idx + 1] = (sum[1] / weight_sum).clamp(0.0, 255.0) as u8;
            out.data[idx + 2] = (sum[2] / weight_sum).clamp(0.0, 255.0) as u8;
            out.data[idx + 3] = (sum[3] / weight_sum).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

/// Box filter (uniform blur)
pub fn box_filter(img: &ImageBuffer, ksize: i32) -> ImageBuffer {
    let kernel = Kernel::rectangle(ksize, ksize);
    conv2d(img, &kernel, BorderType::Default)
}

/// Sharpen using unsharp masking
pub fn sharpen(img: &ImageBuffer, amount: f64) -> ImageBuffer {
    // Laplacian sharpening kernel
    let kernel = Kernel::from_data(
        vec![
            0.0, -1.0, 0.0,
            -1.0, 5.0, -1.0,
            0.0, -1.0, 0.0,
        ],
        3, 3,
    );
    
    let mut out = ImageBuffer::new(img.width, img.height);
    let blurred = conv2d(img, &kernel, BorderType::Default);

    for i in 0..img.data.len() {
        let diff = img.data[i] as f64 - blurred.data[i] as f64;
        let sharpened = img.data[i] as f64 + amount * diff;
        out.data[i] = sharpened.clamp(0.0, 255.0) as u8;
    }
    out
}

// ============================================================================
// Morphological Operations
// ============================================================================

/// Erosion operation
pub fn erode(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    let half_rows = kernel.rows / 2;
    let half_cols = kernel.cols / 2;

    for y in 0..img.height {
        for x in 0..img.width {
            let mut min_val = [255u8, 255, 255, 255];
            let mut valid = false;

            for ky in -half_rows..=half_rows {
                for kx in -half_cols..=half_cols {
                    if kernel.get(ky, kx) > 0.0 {
                        let pixel = get_pixel_border(img, x as i32 + kx, y as i32 + ky, BorderType::Replicate);
                        min_val[0] = min_val[0].min(pixel[0] as u8);
                        min_val[1] = min_val[1].min(pixel[1] as u8);
                        min_val[2] = min_val[2].min(pixel[2] as u8);
                        valid = true;
                    }
                }
            }

            let idx = ((y * img.width + x) * 4) as usize;
            if valid {
                out.data[idx] = min_val[0];
                out.data[idx + 1] = min_val[1];
                out.data[idx + 2] = min_val[2];
                out.data[idx + 3] = 255;
            }
        }
    }
    out
}

/// Dilation operation
pub fn dilate(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    let half_rows = kernel.rows / 2;
    let half_cols = kernel.cols / 2;

    for y in 0..img.height {
        for x in 0..img.width {
            let mut max_val = [0u8, 0, 0, 255];
            let mut valid = false;

            for ky in -half_rows..=half_rows {
                for kx in -half_cols..=half_cols {
                    if kernel.get(ky, kx) > 0.0 {
                        let pixel = get_pixel_border(img, x as i32 + kx, y as i32 + ky, BorderType::Replicate);
                        max_val[0] = max_val[0].max(pixel[0] as u8);
                        max_val[1] = max_val[1].max(pixel[1] as u8);
                        max_val[2] = max_val[2].max(pixel[2] as u8);
                        valid = true;
                    }
                }
            }

            let idx = ((y * img.width + x) * 4) as usize;
            if valid {
                out.data[idx] = max_val[0];
                out.data[idx + 1] = max_val[1];
                out.data[idx + 2] = max_val[2];
                out.data[idx + 3] = 255;
            }
        }
    }
    out
}

/// Opening: erosion followed by dilation
pub fn open(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let eroded = erode(img, kernel);
    dilate(&eroded, kernel)
}

/// Closing: dilation followed by erosion
pub fn close(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let dilated = dilate(img, kernel);
    erode(&dilated, kernel)
}

/// Morphological gradient (dilate - erode)
pub fn gradient(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let dilated = dilate(img, kernel);
    let eroded = erode(img, kernel);
    
    let mut out = ImageBuffer::new(img.width, img.height);
    for i in 0..img.data.len() {
        let diff = dilated.data[i] as i32 - eroded.data[i] as i32;
        out.data[i] = diff.clamp(0, 255) as u8;
    }
    out
}

/// Top-hat transform: input - opening
pub fn tophat(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let opened = open(img, kernel);
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for i in 0..img.data.len() {
        let diff = img.data[i] as i32 - opened.data[i] as i32;
        out.data[i] = diff.clamp(0, 255) as u8;
    }
    out
}

/// Black-hat transform: closing - input
pub fn blackhat(img: &ImageBuffer, kernel: &Kernel) -> ImageBuffer {
    let closed = close(img, kernel);
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for i in 0..img.data.len() {
        let diff = closed.data[i] as i32 - img.data[i] as i32;
        out.data[i] = diff.clamp(0, 255) as u8;
    }
    out
}

// ============================================================================
// Edge Detection
// ============================================================================

/// Sobel edge detection (gradient magnitude)
pub fn sobel(img: &ImageBuffer) -> ImageBuffer {
    let (gx, gy) = sobel_xy(img);
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for i in 0..img.data.len() / 4 {
        let idx = i * 4;
        let mag = ((gx.data[idx] as f64).hypot(gy.data[idx] as f64)).clamp(0.0, 255.0) as u8;
        out.data[idx] = mag;
        out.data[idx + 1] = mag;
        out.data[idx + 2] = mag;
        out.data[idx + 3] = 255;
    }
    out
}

/// Sobel edge detection with separate x and y gradients
pub fn sobel_xy(img: &ImageBuffer) -> (ImageBuffer, ImageBuffer) {
    let gray = rgb_to_grayscale(img);
    
    // Sobel kernels
    let sobel_x = Kernel::from_data(
        vec![-1.0, 0.0, 1.0, -2.0, 0.0, 2.0, -1.0, 0.0, 1.0],
        3, 3,
    );
    let sobel_y = Kernel::from_data(
        vec![-1.0, -2.0, -1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 1.0],
        3, 3,
    );
    
    let mut gx = ImageBuffer::new(img.width, img.height);
    let mut gy = ImageBuffer::new(img.width, img.height);
    
    for y in 1..img.height - 1 {
        for x in 1..img.width - 1 {
            let mut sum_x = 0.0f64;
            let mut sum_y = 0.0f64;
            
            for ky in -1..=1 {
                for kx in -1..=1 {
                    let pixel = gray.get_gray((x as i32 + kx) as u32, (y as i32 + ky) as u32)
                        .unwrap_or(0) as f64;
                    sum_x += pixel * sobel_x.get(ky, kx);
                    sum_y += pixel * sobel_y.get(ky, kx);
                }
            }
            
            let idx = ((y * img.width + x) * 4) as usize;
            gx.data[idx] = sum_x.abs().clamp(0.0, 255.0) as u8;
            gx.data[idx + 1] = gx.data[idx];
            gx.data[idx + 2] = gx.data[idx];
            gx.data[idx + 3] = 255;
            
            gy.data[idx] = sum_y.abs().clamp(0.0, 255.0) as u8;
            gy.data[idx + 1] = gy.data[idx];
            gy.data[idx + 2] = gy.data[idx];
            gy.data[idx + 3] = 255;
        }
    }
    
    (gx, gy)
}

/// Scharr edge detection
pub fn scharr(img: &ImageBuffer) -> ImageBuffer {
    let gray = rgb_to_grayscale(img);
    
    let scharr_x = Kernel::from_data(
        vec![-3.0, 0.0, 3.0, -10.0, 0.0, 10.0, -3.0, 0.0, 3.0],
        3, 3,
    );
    let scharr_y = Kernel::from_data(
        vec![-3.0, -10.0, -3.0, 0.0, 0.0, 0.0, 3.0, 10.0, 3.0],
        3, 3,
    );
    
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 1..img.height - 1 {
        for x in 1..img.width - 1 {
            let mut sum_x = 0.0f64;
            let mut sum_y = 0.0f64;
            
            for ky in -1..=1 {
                for kx in -1..=1 {
                    let pixel = gray.get_gray((x as i32 + kx) as u32, (y as i32 + ky) as u32)
                        .unwrap_or(0) as f64;
                    sum_x += pixel * scharr_x.get(ky, kx);
                    sum_y += pixel * scharr_y.get(ky, kx);
                }
            }
            
            let mag = (sum_x * sum_x + sum_y * sum_y).sqrt().clamp(0.0, 255.0) as u8;
            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = mag;
            out.data[idx + 1] = mag;
            out.data[idx + 2] = mag;
            out.data[idx + 3] = 255;
        }
    }
    out
}

/// Laplacian of Gaussian edge detection
pub fn laplacian(img: &ImageBuffer, ksize: i32) -> ImageBuffer {
    let blurred = gaussian_blur(img, ksize as f64);
    let gray = rgb_to_grayscale(&blurred);
    
    let lap_kernel = if ksize <= 3 {
        Kernel::from_data(
            vec![0.0, 1.0, 0.0, 1.0, -4.0, 1.0, 0.0, 1.0, 0.0],
            3, 3,
        )
    } else {
        Kernel::from_data(
            vec![
                0.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.0,
                1.0, 2.0, 4.0, 8.0, 4.0, 2.0, 1.0,
                1.0, 4.0, 0.0, -16.0, 0.0, 4.0, 1.0,
                2.0, 8.0, -16.0, -48.0, -16.0, 8.0, 2.0,
                1.0, 4.0, 0.0, -16.0, 0.0, 4.0, 1.0,
                1.0, 2.0, 4.0, 8.0, 4.0, 2.0, 1.0,
                0.0, 1.0, 1.0, 2.0, 1.0, 1.0, 0.0,
            ],
            7, 7,
        )
    };
    
    conv2d(&gray, &lap_kernel, BorderType::Default)
}

/// Canny edge detector with hysteresis thresholding
pub fn canny(img: &ImageBuffer, low_threshold: f64, high_threshold: f64) -> ImageBuffer {
    let (gx_img, gy_img) = sobel_xy(img);
    let gray = rgb_to_grayscale(img);
    
    let width = img.width as usize;
    let height = img.height as usize;
    
    // Compute gradient magnitude and direction
    let mut magnitude = vec![0.0f64; width * height];
    let mut direction = vec![0.0f64; width * height];
    
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let idx = y * width + x;
            let gx = gx_img.data[idx * 4] as f64;
            let gy = gy_img.data[idx * 4] as f64;
            magnitude[idx] = (gx * gx + gy * gy).sqrt();
            direction[idx] = gy.atan2(gx);
        }
    }
    
    // Non-maximum suppression
    let mut suppressed = vec![0.0f64; width * height];
    
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let idx = y * width + x;
            let angle = direction[idx];
            let mag = magnitude[idx];
            
            let q: f64;
            let r: f64;
            
            let angle_deg = (angle * 180.0 / PI).abs();
            
            if angle_deg < 22.5 || angle_deg >= 157.5 {
                q = magnitude[y * width + x + 1];
                r = magnitude[y * width + x - 1];
            } else if angle_deg >= 22.5 && angle_deg < 67.5 {
                q = magnitude[(y + 1) * width + x - 1];
                r = magnitude[(y - 1) * width + x + 1];
            } else if angle_deg >= 67.5 && angle_deg < 112.5 {
                q = magnitude[(y + 1) * width + x];
                r = magnitude[(y - 1) * width + x];
            } else {
                q = magnitude[(y - 1) * width + x - 1];
                r = magnitude[(y + 1) * width + x + 1];
            }
            
            if mag >= q && mag >= r {
                suppressed[idx] = mag;
            }
        }
    }
    
    // Double threshold and edge tracking by hysteresis
    let mut edges = vec![0u8; width * height];
    let low_t = low_threshold;
    let high_t = high_threshold;
    
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let idx = y * width + x;
            
            if suppressed[idx] >= high_t {
                edges[idx] = 255;
            } else if suppressed[idx] >= low_t {
                // Check if connected to strong edge
                let mut connected = false;
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        if dy == 0 && dx == 0 { continue; }
                        let nidx = (y as i32 + dy) as usize * width + (x as i32 + dx) as usize;
                        if nidx < edges.len() && edges[nidx] == 255 {
                            connected = true;
                            break;
                        }
                    }
                    if connected { break; }
                }
                if connected {
                    edges[idx] = 255;
                }
            }
        }
    }
    
    let mut out = ImageBuffer::new(img.width, img.height);
    for i in 0..width * height {
        let idx = i * 4;
        out.data[idx] = edges[i];
        out.data[idx + 1] = edges[i];
        out.data[idx + 2] = edges[i];
        out.data[idx + 3] = 255;
    }
    out
}

/// Prewitt edge detector
pub fn prewitt(img: &ImageBuffer) -> ImageBuffer {
    let gray = rgb_to_grayscale(img);
    
    let prewitt_x = Kernel::from_data(
        vec![-1.0, 0.0, 1.0, -1.0, 0.0, 1.0, -1.0, 0.0, 1.0],
        3, 3,
    );
    let prewitt_y = Kernel::from_data(
        vec![-1.0, -1.0, -1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
        3, 3,
    );
    
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 1..img.height - 1 {
        for x in 1..img.width - 1 {
            let mut sum_x = 0.0f64;
            let mut sum_y = 0.0f64;
            
            for ky in -1..=1 {
                for kx in -1..=1 {
                    let pixel = gray.get_gray((x as i32 + kx) as u32, (y as i32 + ky) as u32)
                        .unwrap_or(0) as f64;
                    sum_x += pixel * prewitt_x.get(ky, kx);
                    sum_y += pixel * prewitt_y.get(ky, kx);
                }
            }
            
            let mag = (sum_x * sum_x + sum_y * sum_y).sqrt().clamp(0.0, 255.0) as u8;
            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = mag;
            out.data[idx + 1] = mag;
            out.data[idx + 2] = mag;
            out.data[idx + 3] = 255;
        }
    }
    out
}

// ============================================================================
// Geometric Transformations
// ============================================================================

/// Flip image horizontally
pub fn flip_horizontal(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let src_idx = ((y * img.width + x) * 4) as usize;
            let dst_idx = ((y * img.width + (img.width - 1 - x)) * 4) as usize;
            out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
        }
    }
    out
}

/// Flip image vertically
pub fn flip_vertical(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        let src_y = img.height - 1 - y;
        for x in 0..img.width {
            let src_idx = ((src_y * img.width + x) * 4) as usize;
            let dst_idx = ((y * img.width + x) * 4) as usize;
            out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
        }
    }
    out
}

/// Flip left-right (alias for flip_horizontal)
pub fn flip_lr(img: &ImageBuffer) -> ImageBuffer {
    flip_horizontal(img)
}

/// Flip up-down (alias for flip_vertical)
pub fn flip_ud(img: &ImageBuffer) -> ImageBuffer {
    flip_vertical(img)
}

/// Rotate image by arbitrary angle (degrees)
pub fn rotate(img: &ImageBuffer, angle: f64) -> ImageBuffer {
    let angle_rad = angle * PI / 180.0;
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    
    let width = img.width as f64;
    let height = img.height as f64;
    
    // Calculate output dimensions
    let corners = [
        (-width / 2.0, -height / 2.0),
        (width / 2.0, -height / 2.0),
        (width / 2.0, height / 2.0),
        (-width / 2.0, height / 2.0),
    ];
    
    let rotated: Vec<(f64, f64)> = corners.iter()
        .map(|(x, y)| {
            (
                x * cos_a - y * sin_a + width / 2.0,
                x * sin_a + y * cos_a + height / 2.0,
            )
        })
        .collect();
    
    let min_x = rotated.iter().map(|p| p.0).fold(f64::INFINITY, f64::min).floor() as i32;
    let max_x = rotated.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).ceil() as i32;
    let min_y = rotated.iter().map(|p| p.1).fold(f64::INFINITY, f64::min).floor() as i32;
    let max_y = rotated.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).ceil() as i32;
    
    let out_width = (max_x - min_x) as u32;
    let out_height = (max_y - min_y) as u32;
    let mut out = ImageBuffer::new(out_width, out_height);
    
    let center_x = width / 2.0;
    let center_y = height / 2.0;
    let offset_x = -min_x as f64;
    let offset_y = -min_y as f64;
    
    for y in 0..out_height {
        for x in 0..out_width {
            // Map output pixel to input coordinates
            let src_x = ((x as f64 - offset_x - center_x) * cos_a + (y as f64 - offset_y - center_y) * sin_a + center_x) as i32;
            let src_y = (-(x as f64 - offset_x - center_x) * sin_a + (y as f64 - offset_y - center_y) * cos_a + center_y) as i32;
            
            if src_x >= 0 && src_x < width as i32 && src_y >= 0 && src_y < height as i32 {
                let src_idx = ((src_y as u32 * img.width + src_x as u32) * 4) as usize;
                let dst_idx = ((y * out_width + x) * 4) as usize;
                out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
            }
        }
    }
    out
}

/// Rotate by 90 degrees multiples
pub fn rotate_90(img: &ImageBuffer, k: i32) -> ImageBuffer {
    let k = ((k % 4) + 4) % 4; // Normalize to 0..3
    
    match k {
        0 => img.clone(),
        1 => rotate_90_cw(img),
        2 => rotate_180(img),
        3 => rotate_90_ccw(img),
        _ => img.clone(),
    }
}

fn rotate_90_cw(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.height, img.width);
    for y in 0..img.height {
        for x in 0..img.width {
            let src_idx = ((y * img.width + x) * 4) as usize;
            let dst_y = x;
            let dst_x = img.height - 1 - y;
            let dst_idx = ((dst_y * img.height + dst_x) * 4) as usize;
            out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
        }
    }
    out
}

fn rotate_90_ccw(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.height, img.width);
    for y in 0..img.height {
        for x in 0..img.width {
            let src_idx = ((y * img.width + x) * 4) as usize;
            let dst_y = img.width - 1 - x;
            let dst_x = y;
            let dst_idx = ((dst_y * img.height + dst_x) * 4) as usize;
            out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
        }
    }
    out
}

fn rotate_180(img: &ImageBuffer) -> ImageBuffer {
    flip_horizontal(&flip_vertical(img))
}

/// Transpose image (flip over diagonal)
pub fn transpose(img: &ImageBuffer) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.height, img.width);
    for y in 0..img.height {
        for x in 0..img.width {
            let src_idx = ((y * img.width + x) * 4) as usize;
            let dst_idx = ((x * img.height + y) * 4) as usize;
            out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
        }
    }
    out
}

/// Crop a region from the image
pub fn crop(img: &ImageBuffer, x: u32, y: u32, width: u32, height: u32) -> ImageBuffer {
    let mut out = ImageBuffer::new(width, height);
    
    for dy in 0..height {
        for dx in 0..width {
            if x + dx < img.width && y + dy < img.height {
                let src_idx = (((y + dy) * img.width + (x + dx)) * 4) as usize;
                let dst_idx = ((dy * width + dx) * 4) as usize;
                out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
            }
        }
    }
    out
}

/// Perspective transform using a 3x3 matrix
pub fn warp_perspective(img: &ImageBuffer, matrix: &[f64; 9], width: u32, height: u32) -> ImageBuffer {
    let mut out = ImageBuffer::new(width, height);
    
    for y in 0..height {
        for x in 0..width {
            // Apply inverse perspective transform
            let wx = matrix[0] * x as f64 + matrix[1] * y as f64 + matrix[2];
            let wy = matrix[3] * x as f64 + matrix[4] * y as f64 + matrix[5];
            let wz = matrix[6] * x as f64 + matrix[7] * y as f64 + matrix[8];
            
            let src_x = wx / wz;
            let src_y = wy / wz;
            
            let src_x_f = src_x.floor() as i32;
            let src_y_f = src_y.floor() as i32;
            
            if src_x_f >= 0 && src_x_f < img.width as i32 - 1
                && src_y_f >= 0 && src_y_f < img.height as i32 - 1 {
                // Bilinear interpolation
                let fx = src_x - src_x_f as f64;
                let fy = src_y - src_y_f as f64;
                
                let p00 = get_pixel_border(img, src_x_f, src_y_f, BorderType::Replicate);
                let p01 = get_pixel_border(img, src_x_f + 1, src_y_f, BorderType::Replicate);
                let p10 = get_pixel_border(img, src_x_f, src_y_f + 1, BorderType::Replicate);
                let p11 = get_pixel_border(img, src_x_f + 1, src_y_f + 1, BorderType::Replicate);
                
                let idx = ((y * width + x) * 4) as usize;
                for c in 0..4 {
                    let val = p00[c] * (1.0 - fx) * (1.0 - fy)
                        + p01[c] * fx * (1.0 - fy)
                        + p10[c] * (1.0 - fx) * fy
                        + p11[c] * fx * fy;
                    out.data[idx + c] = val.clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    out
}

/// Resize with default interpolation
pub fn resize(img: &ImageBuffer, width: u32, height: u32) -> ImageBuffer {
    resize_interpolate(img, width, height, Interpolation::Linear)
}

/// Resize with specified interpolation method
pub fn resize_interpolate(img: &ImageBuffer, width: u32, height: u32, method: Interpolation) -> ImageBuffer {
    if img.width == width && img.height == height {
        return img.clone();
    }
    
    let mut out = ImageBuffer::new(width, height);
    let scale_x = img.width as f64 / width as f64;
    let scale_y = img.height as f64 / height as f64;
    
    for y in 0..height {
        for x in 0..width {
            let src_x = x as f64 * scale_x;
            let src_y = y as f64 * scale_y;
            
            let (r, g, b, a) = match method {
                Interpolation::Nearest => {
                    let px = src_x as i32;
                    let py = src_y as i32;
                    let pixel = get_pixel_border(img, px, py, BorderType::Replicate);
                    (pixel[0] as u8, pixel[1] as u8, pixel[2] as u8, pixel[3] as u8)
                }
                Interpolation::Linear => {
                    let x0 = src_x.floor() as i32;
                    let y0 = src_y.floor() as i32;
                    let fx = src_x - x0 as f64;
                    let fy = src_y - y0 as f64;
                    
                    let p00 = get_pixel_border(img, x0, y0, BorderType::Replicate);
                    let p10 = get_pixel_border(img, x0 + 1, y0, BorderType::Replicate);
                    let p01 = get_pixel_border(img, x0, y0 + 1, BorderType::Replicate);
                    let p11 = get_pixel_border(img, x0 + 1, y0 + 1, BorderType::Replicate);
                    
                    let mut res = [0.0f64; 4];
                    for c in 0..4 {
                        res[c] = p00[c] * (1.0 - fx) * (1.0 - fy)
                            + p10[c] * fx * (1.0 - fy)
                            + p01[c] * (1.0 - fx) * fy
                            + p11[c] * fx * fy;
                    }
                    (res[0] as u8, res[1] as u8, res[2] as u8, res[3] as u8)
                }
                Interpolation::Cubic | Interpolation::Lanczos3 => {
                    // Use bilinear for now as cubic/lanczos require more complex implementation
                    let x0 = src_x.floor() as i32;
                    let y0 = src_y.floor() as i32;
                    let fx = src_x - x0 as f64;
                    let fy = src_y - y0 as f64;
                    
                    let p00 = get_pixel_border(img, x0, y0, BorderType::Replicate);
                    let p10 = get_pixel_border(img, x0 + 1, y0, BorderType::Replicate);
                    let p01 = get_pixel_border(img, x0, y0 + 1, BorderType::Replicate);
                    let p11 = get_pixel_border(img, x0 + 1, y0 + 1, BorderType::Replicate);
                    
                    let mut res = [0.0f64; 4];
                    for c in 0..4 {
                        res[c] = p00[c] * (1.0 - fx) * (1.0 - fy)
                            + p10[c] * fx * (1.0 - fy)
                            + p01[c] * (1.0 - fx) * fy
                            + p11[c] * fx * fy;
                    }
                    (res[0] as u8, res[1] as u8, res[2] as u8, res[3] as u8)
                }
            };
            
            let idx = ((y * width + x) * 4) as usize;
            out.data[idx] = r;
            out.data[idx + 1] = g;
            out.data[idx + 2] = b;
            out.data[idx + 3] = a;
        }
    }
    out
}

// ============================================================================
// Histogram Operations
// ============================================================================

/// Histogram structure
#[derive(Debug, Clone)]
pub struct Histogram {
    pub bins: Vec<Vec<u32>>, // Per-channel bins
    pub channels: u32,
}

impl Histogram {
    pub fn new(channels: u32, bins: usize) -> Self {
        Histogram {
            bins: vec![vec![0u32; bins]; channels as usize],
            channels,
        }
    }
}

/// Calculate histogram for each channel
pub fn calc_histogram(img: &ImageBuffer) -> Histogram {
    let mut hist = Histogram::new(3, 256); // RGB
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            hist.bins[0][img.data[idx] as usize] += 1;
            hist.bins[1][img.data[idx + 1] as usize] += 1;
            hist.bins[2][img.data[idx + 2] as usize] += 1;
        }
    }
    hist
}

/// Histogram equalization
pub fn equalize_hist(img: &ImageBuffer) -> ImageBuffer {
    let hist = calc_histogram(img);
    let total = img.len() as f64;
    
    // Calculate CDF
    let mut cdf = [[0.0; 256]; 3];
    for c in 0..3 {
        cdf[c][0] = hist.bins[c][0] as f64;
        for i in 1..256 {
            cdf[c][i] = cdf[c][i - 1] + hist.bins[c][i] as f64;
        }
        
        // Normalize CDF
        let cdf_min = cdf[c].iter().find(|&&x| x > 0.0).unwrap_or(&0.0);
        for i in 0..256 {
            cdf[c][i] = ((cdf[c][i] - cdf_min) / (total - cdf_min) * 255.0).round();
        }
    }
    
    let mut out = img.clone();
    for i in (0..img.data.len()).step_by(4) {
        out.data[i] = cdf[0][img.data[i] as usize] as u8;
        out.data[i + 1] = cdf[1][img.data[i + 1] as usize] as u8;
        out.data[i + 2] = cdf[2][img.data[i + 2] as usize] as u8;
    }
    out
}

/// CLAHE (Contrast Limited Adaptive Histogram Equalization)
pub fn clahe(img: &ImageBuffer, clip_limit: f64, tile_size: u32) -> ImageBuffer {
    let gray = rgb_to_grayscale(img);
    let mut out = gray.clone();
    let tiles_x = (img.width + tile_size - 1) / tile_size;
    let tiles_y = (img.height + tile_size - 1) / tile_size;
    
    // Calculate histograms and CDFs for each tile
    let mut cdfs: Vec<Vec<Vec<u32>>> = Vec::new();
    
    for ty in 0..tiles_y {
        let mut row = Vec::new();
        for tx in 0..tiles_x {
            let x0 = tx * tile_size;
            let y0 = ty * tile_size;
            let x1 = (x0 + tile_size).min(img.width);
            let y1 = (y0 + tile_size).min(img.height);
            
            let mut hist = vec![0u32; 256];
            for y in y0..y1 {
                for x in x0..x1 {
                    let idx = ((y * img.width + x) * 4) as usize;
                    hist[gray.data[idx] as usize] += 1;
                }
            }
            
            // Clip histogram
            let clip_val = (clip_limit * (x1 - x0) as f64 * (y1 - y0) as f64 / 256.0) as u32;
            let mut excess = 0u32;
            for h in &mut hist {
                if *h > clip_val {
                    excess += *h - clip_val;
                    *h = clip_val;
                }
            }
            
            // Redistribute excess
            let add_val = excess / 256;
            let mut remainder = excess % 256;
            for h in &mut hist {
                *h += add_val;
                if remainder > 0 {
                    *h += 1;
                    remainder -= 1;
                }
            }
            
            // Calculate CDF
            let mut cdf = vec![0u32; 256];
            cdf[0] = hist[0];
            for i in 1..256 {
                cdf[i] = cdf[i - 1] + hist[i];
            }
            row.push(cdf);
        }
        cdfs.push(row);
    }
    
    // Apply equalization with bilinear interpolation
    let half_tile = tile_size as f64 / 2.0;
    
    for y in 0..img.height {
        for x in 0..img.width {
            let tile_x = (x as f64 / tile_size as f64).floor() as u32;
            let tile_y = (y as f64 / tile_size as f64).floor() as u32;
            
            let fx = (x as f64 - (tile_x as f64 + 0.5) * tile_size as f64) / tile_size as f64;
            let fy = (y as f64 - (tile_y as f64 + 0.5) * tile_size as f64) / tile_size as f64;
            
            let tx0 = tile_x.min(tiles_x - 1) as usize;
            let ty0 = tile_y.min(tiles_y - 1) as usize;
            let tx1 = (tx0 + 1).min(tiles_x as usize - 1);
            let ty1 = (ty0 + 1).min(tiles_y as usize - 1);
            
            let v00 = cdfs[ty0][tx0][gray.data[((y * img.width + x) * 4) as usize] as usize] as f64;
            let v01 = cdfs[ty0][tx1][gray.data[((y * img.width + x) * 4) as usize] as usize] as f64;
            let v10 = cdfs[ty1][tx0][gray.data[((y * img.width + x) * 4) as usize] as usize] as f64;
            let v11 = cdfs[ty1][tx1][gray.data[((y * img.width + x) * 4) as usize] as usize] as f64;
            
            let val = (v00 * (1.0 - fx) * (1.0 - fy)
                + v01 * fx * (1.0 - fy)
                + v10 * (1.0 - fx) * fy
                + v11 * fx * fy) as u8;
            
            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = val;
            out.data[idx + 1] = val;
            out.data[idx + 2] = val;
            out.data[idx + 3] = 255;
        }
    }
    grayscale_to_rgb(&out)
}

/// Match source histogram to reference
pub fn match_histogram(src: &ImageBuffer, ref_img: &ImageBuffer) -> ImageBuffer {
    let src_hist = calc_histogram(src);
    let ref_hist = calc_histogram(ref_img);
    
    let total = src.len() as f64;
    
    // Calculate source CDF
    let mut src_cdf = [[0.0; 256]; 3];
    for c in 0..3 {
        src_cdf[c][0] = src_hist.bins[c][0] as f64;
        for i in 1..256 {
            src_cdf[c][i] = src_cdf[c][i - 1] + src_hist.bins[c][i] as f64;
        }
    }
    
    // Calculate reference CDF
    let mut ref_cdf = [[0.0; 256]; 3];
    for c in 0..3 {
        ref_cdf[c][0] = ref_hist.bins[c][0] as f64;
        for i in 1..256 {
            ref_cdf[c][i] = ref_cdf[c][i - 1] + ref_hist.bins[c][i] as f64;
        }
    }
    
    // Build lookup tables
    let mut lut = [[0u8; 256]; 3];
    for c in 0..3 {
        for src_val in 0..256 {
            let src_cdf_val = src_cdf[c][src_val];
            
            // Find closest reference value
            let mut best_idx = 0;
            for ref_val in 0..256 {
                if (ref_cdf[c][ref_val] - src_cdf_val).abs() < (ref_cdf[c][best_idx] - src_cdf_val).abs() {
                    best_idx = ref_val;
                }
            }
            lut[c][src_val] = best_idx as u8;
        }
    }
    
    let mut out = src.clone();
    for i in (0..src.data.len()).step_by(4) {
        out.data[i] = lut[0][src.data[i] as usize];
        out.data[i + 1] = lut[1][src.data[i + 1] as usize];
        out.data[i + 2] = lut[2][src.data[i + 2] as usize];
    }
    out
}

// ============================================================================
// Drawing Functions
// ============================================================================

/// Draw a line on the image
pub fn draw_line(img: &mut ImageBuffer, x1: i32, y1: i32, x2: i32, y2: i32, color: Scalar, thickness: i32) {
    let dx = (x2 - x1).abs();
    let dy = (y2 - y1).abs();
    let sx = if x1 < x2 { 1 } else { -1 };
    let sy = if y1 < y2 { 1 } else { -1 };
    let mut err = dx - dy;
    
    let mut x = x1;
    let mut y = y1;
    let color = color.as_u8_array();
    
    while x != x2 || y != y2 {
        draw_circle_helper(img, x, y, thickness / 2, color, true);
        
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
    draw_circle_helper(img, x2, y2, thickness / 2, color, true);
}

fn draw_circle_helper(img: &mut ImageBuffer, cx: i32, cy: i32, radius: i32, color: [u8; 4], filled: bool) {
    if radius <= 0 {
        if cx >= 0 && cx < img.width as i32 && cy >= 0 && cy < img.height as i32 {
            let idx = ((cy as u32 * img.width + cx as u32) * 4) as usize;
            img.data[idx..idx + 4].copy_from_slice(&color);
        }
        return;
    }
    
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
            
            if filled && dist_sq <= r_sq {
                if px >= 0 && px < img.width as i32 && py >= 0 && py < img.height as i32 {
                    let idx = ((py as u32 * img.width + px as u32) * 4) as usize;
                    img.data[idx..idx + 4].copy_from_slice(&color);
                }
            } else if !filled && (dist_sq - r_sq).abs() <= r {
                if px >= 0 && px < img.width as i32 && py >= 0 && py < img.height as i32 {
                    let idx = ((py as u32 * img.width + px as u32) * 4) as usize;
                    img.data[idx..idx + 4].copy_from_slice(&color);
                }
            }
        }
    }
}

/// Draw a rectangle
pub fn draw_rect(img: &mut ImageBuffer, x: i32, y: i32, width: u32, height: u32, color: Scalar, thickness: i32) {
    let color = color.as_u8_array();
    let x2 = x + width as i32 - 1;
    let y2 = y + height as i32 - 1;
    
    draw_line(img, x, y, x2, y, color, thickness);
    draw_line(img, x2, y, x2, y2, color, thickness);
    draw_line(img, x2, y2, x, y2, color, thickness);
    draw_line(img, x, y2, x, y, color, thickness);
}

/// Draw a circle
pub fn draw_circle(img: &mut ImageBuffer, cx: i32, cy: i32, radius: u32, color: Scalar, thickness: i32) {
    let color_arr = color.as_u8_array();
    draw_circle_helper(img, cx, cy, radius as i32, color_arr, thickness < 0);
}

/// Draw an ellipse
pub fn draw_ellipse(img: &mut ImageBuffer, cx: i32, cy: i32, rx: i32, ry: i32, angle: f64, color: Scalar, thickness: i32) {
    let color = color.as_u8_array();
    let angle_rad = angle * PI / 180.0;
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    
    let mut x = 0i32;
    let mut y = ry;
    let mut px = 0i32;
    let mut py = 2 * rx * rx * y;
    
    ellipse_points(img, cx, cy, x, y, angle, color, thickness);
    
    let mut p = (rx as f64 * rx as f64) as i32 - (ry as f64 * ry as f64 * rx as f64) as i32 + (ry as f64 * rx as f64 / 2.0) as i32;
    
    while px < py {
        x += 1;
        px += 2 * ry * ry;
        if p < 0 {
            p += ry * ry + px;
        } else {
            y -= 1;
            py -= 2 * rx * rx;
            p += ry * ry + px - py;
        }
        ellipse_points(img, cx, cy, x, y, angle, color, thickness);
    }
    
    let p = (rx as f64 * rx as f64) as i32 * ((x as f64 + 0.5) * (x as f64 + 0.5) + (y as f64 - 1.0) * (y as f64 - 1.0))
        - (ry as f64 * ry as f64 * rx as f64) as i32;
    
    while y > 0 {
        y -= 1;
        py -= 2 * rx * rx;
        if p > 0 {
            p += -py + rx * rx;
        } else {
            x += 1;
            px += 2 * ry * ry;
            p += -py + px + rx * rx;
        }
        ellipse_points(img, cx, cy, x, y, angle, color, thickness);
    }
}

fn ellipse_points(img: &mut ImageBuffer, cx: i32, cy: i32, x: i32, y: i32, angle: f64, color: [u8; 4], thickness: i32) {
    let angle_rad = angle * PI / 180.0;
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    
    let points = [
        (cx + x, cy + y),
        (cx - x, cy + y),
        (cx + x, cy - y),
        (cx - x, cy - y),
        (cx + y, cy + x),
        (cx - y, cy + x),
        (cx + y, cy - x),
        (cx - y, cy - x),
    ];
    
    for (px, py) in &points {
        let rx = (*px as f64 - cx as f64) * cos_a - (*py as f64 - cy as f64) * sin_a + cx as f64;
        let ry = (*px as f64 - cx as f64) * sin_a + (*py as f64 - cy as f64) * cos_a + cy as f64;
        let rx = rx as i32;
        let ry = ry as i32;
        
        if rx >= 0 && rx < img.width as i32 && ry >= 0 && ry < img.height as i32 {
            let idx = ((ry as u32 * img.width + rx as u32) * 4) as usize;
            img.data[idx..idx + 4].copy_from_slice(&color);
        }
    }
}

/// Draw text (simplified - uses simple bitmap font)
pub fn draw_text(img: &mut ImageBuffer, text: &str, x: i32, y: i32, _font: Font, size: u32, color: Scalar) {
    let color = color.as_u8_array();
    let scale = size as f64 / 16.0;
    
    // Simple 5x7 font data (ASCII printable characters)
    let font: [[u8; 5]; 95] = [
        [0x00, 0x00, 0x00, 0x00, 0x00], // space
        [0x18, 0x18, 0x18, 0x00, 0x18], // !
        [0x6C, 0x6C, 0x00, 0x00, 0x00], // "
        [0x6C, 0xFE, 0x6C, 0xFE, 0x6C], // #
        [0x30, 0x7C, 0xC0, 0x7C, 0x30], // $
        [0x00, 0xC6, 0xCC, 0xD8, 0x60], // %
        [0x60, 0x98, 0xCC, 0x76, 0x00], // &
        [0x18, 0x18, 0x00, 0x00, 0x00], // '
        [0x30, 0x18, 0x0C, 0x18, 0x30], // (
        [0x0C, 0x18, 0x30, 0x18, 0x0C], // )
        [0x00, 0x6C, 0x38, 0x6C, 0x00], // *
        [0x00, 0x30, 0xFC, 0x30, 0x00], // +
        [0x00, 0x00, 0x60, 0x60, 0xC0], // ,
        [0x00, 0x00, 0xFC, 0x00, 0x00], // -
        [0x00, 0x00, 0x00, 0x00, 0x18], // .
        [0x06, 0x0C, 0x18, 0x30, 0x60], // /
        [0x7C, 0xCE, 0xDE, 0xF6, 0x7C], // 0
        [0x30, 0x70, 0x30, 0x30, 0xFC], // 1
        [0x78, 0xCC, 0x30, 0x60, 0xFC], // 2
        [0x78, 0xCC, 0x38, 0xCC, 0x78], // 3
        [0x1C, 0x3C, 0x6C, 0xFC, 0x0C], // 4
        [0xF8, 0xC0, 0xF8, 0x0C, 0xF8], // 5
        [0x38, 0x60, 0xC0, 0xCC, 0x78], // 6
        [0xFC, 0x0C, 0x18, 0x30, 0x30], // 7
        [0x78, 0xCC, 0x78, 0xCC, 0x78], // 8
        [0x78, 0xCC, 0x7C, 0x0C, 0x38], // 9
        [0x00, 0x00, 0x30, 0x00, 0x00], // :
        [0x00, 0x00, 0x60, 0x00, 0x00], // ;
        [0x18, 0x0C, 0x30, 0x0C, 0x18], // <
        [0x00, 0xFC, 0x00, 0xFC, 0x00], // =
        [0x60, 0x30, 0x18, 0x30, 0x60], // >
        [0x78, 0xCC, 0x18, 0x30, 0x00], // ?
        [0x7C, 0xC6, 0xDE, 0xD6, 0x7C], // @
        [0x30, 0x78, 0xCC, 0xFC, 0xCC], // A
        [0xFC, 0xCC, 0xFC, 0xCC, 0x78], // B
        [0x78, 0xCC, 0xC0, 0xCC, 0x78], // C
        [0xFC, 0xCC, 0xCC, 0xCC, 0xFC], // D
        [0xFC, 0xC0, 0xFC, 0xC0, 0xFC], // E
        [0xFC, 0xC0, 0xFC, 0xC0, 0xC0], // F
        [0x78, 0xCC, 0xC0, 0xCC, 0x78], // G
        [0xCC, 0xCC, 0xFC, 0xCC, 0xCC], // H
        [0xFC, 0x30, 0x30, 0x30, 0xFC], // I
        [0x3C, 0x0C, 0x0C, 0xCC, 0x78], // J
        [0xE0, 0xD8, 0xFC, 0xCC, 0xCC], // K
        [0xC0, 0xC0, 0xC0, 0xC0, 0xFC], // L
        [0xC6, 0xEE, 0xFE, 0xD6, 0xC6], // M
        [0xC6, 0xE6, 0xF6, 0xDE, 0xCE], // N
        [0x78, 0xCC, 0xCC, 0xCC, 0x78], // O
        [0xFC, 0xCC, 0xFC, 0xC0, 0xC0], // P
        [0x78, 0xCC, 0xCC, 0xDC, 0x78], // Q
        [0xFC, 0xCC, 0xFC, 0xCC, 0xCC], // R
        [0x78, 0xCC, 0x70, 0xCC, 0x78], // S
        [0xFC, 0x30, 0x30, 0x30, 0x30], // T
        [0xCC, 0xCC, 0xCC, 0xCC, 0x78], // U
        [0xCC, 0xCC, 0xCC, 0xCC, 0x30], // V
        [0xC6, 0xC6, 0xD6, 0xFE, 0x6C], // W
        [0xCC, 0xCC, 0x78, 0x30, 0xCC], // X
        [0xCC, 0xCC, 0x78, 0x30, 0x30], // Y
        [0xFC, 0x0C, 0x18, 0x30, 0xFC], // Z
        [0x78, 0x60, 0x60, 0x60, 0x78], // [
        [0x60, 0x30, 0x18, 0x0C, 0x06], // backslash
        [0x78, 0x18, 0x18, 0x18, 0x78], // ]
        [0x6C, 0x38, 0x00, 0x00, 0x00], // ^
        [0x00, 0x00, 0x00, 0x00, 0xFC], // _
        [0x30, 0x30, 0x00, 0x00, 0x00], // `
    ];
    
    let mut cur_x = x;
    
    for ch in text.chars() {
        let char_idx = match ch {
            ' '..='`' => ch as usize - ' ' as usize,
            'A'..='Z' => ch as usize - 'A' as usize + 32,
            _ => continue,
        };
        
        if char_idx < font.len() {
            let char_data = font[char_idx];
            for row in 0..7 {
                for col in 0..5 {
                    if (char_data[col] & (1 << row)) != 0 {
                        for sy in 0..scale as i32 {
                            for sx in 0..scale as i32 {
                                let px = cur_x + col as i32 * scale as i32 + sx;
                                let py = y + row as i32 * scale as i32 + sy;
                                if px >= 0 && px < img.width as i32 && py >= 0 && py < img.height as i32 {
                                    let idx = ((py as u32 * img.width + px as u32) * 4) as usize;
                                    img.data[idx..idx + 4].copy_from_slice(&color);
                                }
                            }
                        }
                    }
                }
            }
        }
        cur_x += (5 * scale as i32 + scale as i32 / 2) as i32;
    }
}

/// Draw a polygon
pub fn draw_polygon(img: &mut ImageBuffer, points: &[Point], color: Scalar, thickness: i32) {
    if points.len() < 2 { return; }
    
    let color_arr = color.as_u8_array();
    
    for i in 0..points.len() {
        let p1 = &points[i];
        let p2 = if i + 1 < points.len() { &points[i + 1] } else { &points[0] };
        draw_line(
            img,
            p1.x as i32,
            p1.y as i32,
            p2.x as i32,
            p2.y as i32,
            color,
            thickness,
        );
    }
}

// ============================================================================
// Image Filters
// ============================================================================

/// Adjust brightness
pub fn adjust_brightness(img: &ImageBuffer, factor: f64) -> ImageBuffer {
    let mut out = img.clone();
    for i in (0..img.data.len()).step_by(4) {
        out.data[i] = (img.data[i] as f64 * factor).clamp(0.0, 255.0) as u8;
        out.data[i + 1] = (img.data[i + 1] as f64 * factor).clamp(0.0, 255.0) as u8;
        out.data[i + 2] = (img.data[i + 2] as f64 * factor).clamp(0.0, 255.0) as u8;
    }
    out
}

/// Adjust contrast
pub fn adjust_contrast(img: &ImageBuffer, factor: f64) -> ImageBuffer {
    let mut out = img.clone();
    for i in (0..img.data.len()).step_by(4) {
        out.data[i] = (((img.data[i] as f64 - 128.0) * factor + 128.0).clamp(0.0, 255.0)) as u8;
        out.data[i + 1] = (((img.data[i + 1] as f64 - 128.0) * factor + 128.0).clamp(0.0, 255.0)) as u8;
        out.data[i + 2] = (((img.data[i + 2] as f64 - 128.0) * factor + 128.0).clamp(0.0, 255.0)) as u8;
    }
    out
}

/// Gamma correction
pub fn adjust_gamma(img: &ImageBuffer, gamma: f64) -> ImageBuffer {
    let mut out = img.clone();
    let inv_gamma = 1.0 / gamma;
    
    for i in (0..img.data.len()).step_by(4) {
        out.data[i] = (255.0 * (img.data[i] as f64 / 255.0).powf(inv_gamma)) as u8;
        out.data[i + 1] = (255.0 * (img.data[i + 1] as f64 / 255.0).powf(inv_gamma)) as u8;
        out.data[i + 2] = (255.0 * (img.data[i + 2] as f64 / 255.0).powf(inv_gamma)) as u8;
    }
    out
}

/// Adjust saturation
pub fn adjust_saturation(img: &ImageBuffer, factor: f64) -> ImageBuffer {
    let hsv = rgb_to_hsv(img);
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let h = img.data[idx] as f64 / 255.0 * 360.0;
            let s = (hsv.data[idx + 1] as f64 / 255.0 * factor).clamp(0.0, 1.0);
            let v = hsv.data[idx + 2] as f64 / 255.0;

            let c = v * s;
            let x_offset = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
            let m = v - c;

            let (r_prime, g_prime, b_prime) = if h < 60.0 {
                (c, x_offset, 0.0)
            } else if h < 120.0 {
                (x_offset, c, 0.0)
            } else if h < 180.0 {
                (0.0, c, x_offset)
            } else if h < 240.0 {
                (0.0, x_offset, c)
            } else if h < 300.0 {
                (x_offset, 0.0, c)
            } else {
                (c, 0.0, x_offset)
            };

            let out_idx = idx;
            out.data[out_idx] = ((r_prime + m) * 255.0) as u8;
            out.data[out_idx + 1] = ((g_prime + m) * 255.0) as u8;
            out.data[out_idx + 2] = ((b_prime + m) * 255.0) as u8;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// Adjust hue
pub fn adjust_hue(img: &ImageBuffer, shift: f64) -> ImageBuffer {
    let hsv = rgb_to_hsv(img);
    let mut out = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let h = ((hsv.data[idx] as f64 / 255.0 * 360.0 + shift) % 360.0 + 360.0) % 360.0;
            let s = hsv.data[idx + 1] as f64 / 255.0;
            let v = hsv.data[idx + 2] as f64 / 255.0;

            let c = v * s;
            let x_offset = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
            let m = v - c;

            let (r_prime, g_prime, b_prime) = if h < 60.0 {
                (c, x_offset, 0.0)
            } else if h < 120.0 {
                (x_offset, c, 0.0)
            } else if h < 180.0 {
                (0.0, c, x_offset)
            } else if h < 240.0 {
                (0.0, x_offset, c)
            } else if h < 300.0 {
                (x_offset, 0.0, c)
            } else {
                (c, 0.0, x_offset)
            };

            let out_idx = idx;
            out.data[out_idx] = ((r_prime + m) * 255.0) as u8;
            out.data[out_idx + 1] = ((g_prime + m) * 255.0) as u8;
            out.data[out_idx + 2] = ((b_prime + m) * 255.0) as u8;
            out.data[out_idx + 3] = 255;
        }
    }
    out
}

/// Invert colors
pub fn invert(img: &ImageBuffer) -> ImageBuffer {
    let mut out = img.clone();
    for i in (0..img.data.len()).step_by(4) {
        out.data[i] = 255 - img.data[i];
        out.data[i + 1] = 255 - img.data[i + 1];
        out.data[i + 2] = 255 - img.data[i + 2];
    }
    out
}

/// Apply sepia tone
pub fn sepia(img: &ImageBuffer) -> ImageBuffer {
    let mut out = img.clone();
    
    for i in (0..img.data.len()).step_by(4) {
        let r = img.data[i] as f64;
        let g = img.data[i + 1] as f64;
        let b = img.data[i + 2] as f64;
        
        out.data[i] = (0.393 * r + 0.769 * g + 0.189 * b).clamp(0.0, 255.0) as u8;
        out.data[i + 1] = (0.349 * r + 0.686 * g + 0.168 * b).clamp(0.0, 255.0) as u8;
        out.data[i + 2] = (0.272 * r + 0.534 * g + 0.131 * b).clamp(0.0, 255.0) as u8;
    }
    out
}

/// Vignette effect
pub fn vignette(img: &ImageBuffer, strength: f64) -> ImageBuffer {
    let mut out = img.clone();
    let center_x = img.width as f64 / 2.0;
    let center_y = img.height as f64 / 2.0;
    let max_dist = (center_x * center_x + center_y * center_y).sqrt();
    
    for y in 0..img.height {
        for x in 0..img.width {
            let dx = x as f64 - center_x;
            let dy = y as f64 - center_y;
            let dist = (dx * dx + dy * dy).sqrt() / max_dist;
            let factor = 1.0 - strength * dist * dist;
            
            let idx = ((y * img.width + x) * 4) as usize;
            out.data[idx] = (img.data[idx] as f64 * factor) as u8;
            out.data[idx + 1] = (img.data[idx + 1] as f64 * factor) as u8;
            out.data[idx + 2] = (img.data[idx + 2] as f64 * factor) as u8;
        }
    }
    out
}

// ============================================================================
// Frequency Domain Operations
// ============================================================================

/// Discrete Fourier Transform (simplified 2D DFT)
pub fn dft(img: &ImageBuffer) -> Vec<Vec<complex::Complex<f64>>> {
    let gray = rgb_to_grayscale(img);
    let width = img.width as usize;
    let height = img.height as usize;
    
    let mut result = vec![vec![complex::Complex::new(0.0, 0.0); width]; height];
    
    for u in 0..height {
        for v in 0..width {
            let mut sum = complex::Complex::new(0.0, 0.0);
            for y in 0..height {
                for x in 0..width {
                    let pixel = gray.get_gray(x as u32, y as u32).unwrap_or(0) as f64;
                    let angle = -2.0 * PI * ((u * y / height + v * x / width) as f64);
                    let exp = complex::Complex::new(angle.cos(), angle.sin());
                    sum = sum + exp * pixel;
                }
            }
            result[u][v] = sum;
        }
    }
    result
}

/// Inverse DFT
pub fn idft(fft: &[Vec<complex::Complex<f64>>]) -> ImageBuffer {
    let height = fft.len();
    let width = if height > 0 { fft[0].len() } else { 0 };
    
    let mut result = vec![vec![0.0; width]; height];
    
    for y in 0..height {
        for x in 0..width {
            let mut sum = complex::Complex::new(0.0, 0.0);
            for u in 0..height {
                for v in 0..width {
                    let angle = 2.0 * PI * ((u * y / height + v * x / width) as f64);
                    let exp = complex::Complex::new(angle.cos(), angle.sin());
                    sum = sum + fft[u][v] * exp;
                }
            }
            result[y][x] = sum.re / (height as f64 * width as f64);
        }
    }
    
    let mut img = ImageBuffer::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let idx = ((y * width + x) * 4) as usize;
            let val = result[y][x].clamp(0.0, 255.0) as u8;
            img.data[idx] = val;
            img.data[idx + 1] = val;
            img.data[idx + 2] = val;
            img.data[idx + 3] = 255;
        }
    }
    img
}

/// Discrete Cosine Transform (simplified)
pub fn dct(img: &ImageBuffer) -> Vec<Vec<f64>> {
    let gray = rgb_to_grayscale(img);
    let width = img.width as usize;
    let height = img.height as usize;
    
    let mut result = vec![vec![0.0; width]; height];
    
    for u in 0..height {
        for v in 0..width {
            let mut sum = 0.0f64;
            for y in 0..height {
                for x in 0..width {
                    let pixel = gray.get_gray(x as u32, y as u32).unwrap_or(0) as f64;
                    let cu = if u == 0 { 1.0 / (width as f64).sqrt() } else { 1.0 };
                    let cv = if v == 0 { 1.0 / (height as f64).sqrt() } else { 1.0 };
                    let angle = PI * (2.0 * x as f64 * v as f64 + u as f64 * 2.0 * y as f64) 
                        / (2.0 * width as f64);
                    sum += pixel * angle.cos();
                }
            }
            result[u][v] = sum * 2.0;
        }
    }
    result
}

/// Apply frequency domain filter (simplified)
pub fn apply_frequency_filter(img: &ImageBuffer, filter_fn: fn(usize, usize, usize, usize) -> f64) -> ImageBuffer {
    let dft_result = dft(img);
    let height = dft_result.len();
    let width = if height > 0 { dft_result[0].len() } else { 0 };
    
    let mut filtered = vec![vec![complex::Complex::new(0.0, 0.0); width]; height];
    
    for y in 0..height {
        for x in 0..width {
            let factor = filter_fn(x, y, width, height);
            filtered[y][x] = dft_result[y][x] * factor;
        }
    }
    
    idft(&filtered)
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Split image into separate channels
pub fn split_channels(img: &ImageBuffer) -> (ImageBuffer, ImageBuffer, ImageBuffer, ImageBuffer) {
    let mut r = ImageBuffer::new(img.width, img.height);
    let mut g = ImageBuffer::new(img.width, img.height);
    let mut b = ImageBuffer::new(img.width, img.height);
    let mut a = ImageBuffer::new(img.width, img.height);
    
    for y in 0..img.height {
        for x in 0..img.width {
            let idx = ((y * img.width + x) * 4) as usize;
            let r_idx = ((y * r.width + x) * 4) as usize;
            let g_idx = ((y * g.width + x) * 4) as usize;
            let b_idx = ((y * b.width + x) * 4) as usize;
            let a_idx = ((y * a.width + x) * 4) as usize;
            
            r.data[r_idx] = img.data[idx];
            r.data[r_idx + 1] = img.data[idx];
            r.data[r_idx + 2] = img.data[idx];
            r.data[r_idx + 3] = 255;
            
            g.data[g_idx] = img.data[idx + 1];
            g.data[g_idx + 1] = img.data[idx + 1];
            g.data[g_idx + 2] = img.data[idx + 1];
            g.data[g_idx + 3] = 255;
            
            b.data[b_idx] = img.data[idx + 2];
            b.data[b_idx + 1] = img.data[idx + 2];
            b.data[b_idx + 2] = img.data[idx + 2];
            b.data[b_idx + 3] = 255;
            
            a.data[a_idx] = img.data[idx + 3];
            a.data[a_idx + 1] = img.data[idx + 3];
            a.data[a_idx + 2] = img.data[idx + 3];
            a.data[a_idx + 3] = 255;
        }
    }
    (r, g, b, a)
}

/// Merge channels into a single image
pub fn merge_channels(r: &ImageBuffer, g: &ImageBuffer, b: &ImageBuffer) -> ImageBuffer {
    assert_eq!(r.width, g.width);
    assert_eq!(r.width, b.width);
    assert_eq!(r.height, g.height);
    assert_eq!(r.height, b.height);
    
    let mut out = ImageBuffer::new(r.width, r.height);
    
    for y in 0..r.height {
        for x in 0..r.width {
            let r_idx = ((y * r.width + x) * 4) as usize;
            let g_idx = ((y * g.width + x) * 4) as usize;
            let b_idx = ((y * b.width + x) * 4) as usize;
            let out_idx = ((y * out.width + x) * 4) as usize;
            
            out.data[out_idx] = r.data[r_idx]; // R
            out.data[out_idx + 1] = g.data[g_idx]; // G
            out.data[out_idx + 2] = b.data[b_idx]; // B
            out.data[out_idx + 3] = 255; // A
        }
    }
    out
}

/// Add border to image
pub fn add_border(img: &ImageBuffer, size: u32, color: Scalar) -> ImageBuffer {
    let mut out = ImageBuffer::new(img.width + 2 * size, img.height + 2 * size);
    let color = color.as_u8_array();
    
    // Fill border
    out.fill(color);
    
    // Copy original image
    for y in 0..img.height {
        for x in 0..img.width {
            let src_idx = ((y * img.width + x) * 4) as usize;
            let dst_idx = (((y + size) * out.width + (x + size)) * 4) as usize;
            out.data[dst_idx..dst_idx + 4].copy_from_slice(&img.data[src_idx..src_idx + 4]);
        }
    }
    out
}

/// Alpha blend two images
pub fn blend(img1: &ImageBuffer, img2: &ImageBuffer, alpha: f64) -> ImageBuffer {
    assert_eq!(img1.width, img2.width);
    assert_eq!(img1.height, img2.height);
    
    let mut out = ImageBuffer::new(img1.width, img1.height);
    
    for i in (0..img1.data.len()).step_by(4) {
        let a1 = (alpha * img1.data[i + 3] as f64 / 255.0) as f64;
        let a2 = ((1.0 - alpha) * img2.data[i + 3] as f64 / 255.0) as f64;
        let total_a = a1 + a2;
        
        out.data[i] = ((img1.data[i] as f64 * a1 + img2.data[i] as f64 * a2) / total_a) as u8;
        out.data[i + 1] = ((img1.data[i + 1] as f64 * a1 + img2.data[i + 1] as f64 * a2) / total_a) as u8;
        out.data[i + 2] = ((img1.data[i + 2] as f64 * a1 + img2.data[i + 2] as f64 * a2) / total_a) as u8;
        out.data[i + 3] = (total_a * 255.0).clamp(0.0, 255.0) as u8;
    }
    out
}

/// Alpha compositing
pub fn alpha_composite(bg: &ImageBuffer, fg: &ImageBuffer) -> ImageBuffer {
    assert_eq!(bg.width, fg.width);
    assert_eq!(bg.height, fg.height);
    
    let mut out = ImageBuffer::new(bg.width, bg.height);
    
    for i in (0..bg.data.len()).step_by(4) {
        let alpha_fg = fg.data[i + 3] as f64 / 255.0;
        let alpha_bg = bg.data[i + 3] as f64 / 255.0;
        let alpha_out = alpha_fg + alpha_bg * (1.0 - alpha_fg);
        
        if alpha_out > 0.0 {
            out.data[i] = ((fg.data[i] as f64 * alpha_fg + bg.data[i] as f64 * alpha_bg * (1.0 - alpha_fg)) / alpha_out) as u8;
            out.data[i + 1] = ((fg.data[i + 1] as f64 * alpha_fg + bg.data[i + 1] as f64 * alpha_bg * (1.0 - alpha_fg)) / alpha_out) as u8;
            out.data[i + 2] = ((fg.data[i + 2] as f64 * alpha_fg + bg.data[i + 2] as f64 * alpha_bg * (1.0 - alpha_fg)) / alpha_out) as u8;
            out.data[i + 3] = (alpha_out * 255.0) as u8;
        } else {
            out.data[i] = 0;
            out.data[i + 1] = 0;
            out.data[i + 2] = 0;
            out.data[i + 3] = 0;
        }
    }
    out
}

/// Calculate PSNR (Peak Signal-to-Noise Ratio)
pub fn psnr(img1: &ImageBuffer, img2: &ImageBuffer) -> f64 {
    assert_eq!(img1.width, img2.width);
    assert_eq!(img1.height, img2.height);
    
    let mut mse = 0.0f64;
    let count = img1.len();
    
    for i in (0..img1.data.len()).step_by(4) {
        let diff = (img1.data[i] as f64 - img2.data[i] as f64).powi(2);
        mse += diff;
    }
    mse /= count as f64;
    
    if mse < 1e-10 {
        f64::INFINITY
    } else {
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

/// Calculate SSIM (Structural Similarity Index) - simplified
pub fn ssim(img1: &ImageBuffer, img2: &ImageBuffer) -> f64 {
    assert_eq!(img1.width, img2.width);
    assert_eq!(img1.height, img2.height);
    
    let gray1 = rgb_to_grayscale(img1);
    let gray2 = rgb_to_grayscale(img2);
    
    let n = gray1.len();
    let mut sum1 = 0i64;
    let mut sum2 = 0i64;
    let mut sum12 = 0i64;
    let mut sum1_sq = 0i64;
    let mut sum2_sq = 0i64;
    
    for i in (0..gray1.data.len()).step_by(4) {
        let x = gray1.data[i] as i64;
        let y = gray2.data[i] as i64;
        sum1 += x;
        sum2 += y;
        sum12 += x * y;
        sum1_sq += x * x;
        sum2_sq += y * y;
    }
    
    let n = n as f64;
    let mu1 = sum1 as f64 / n;
    let mu2 = sum2 as f64 / n;
    let sigma1_sq = (sum1_sq as f64 / n) - mu1 * mu1;
    let sigma2_sq = (sum2_sq as f64 / n) - mu2 * mu2;
    let sigma12 = (sum12 as f64 / n) - mu1 * mu2;
    
    let c1 = 6.5025; // (0.01 * 255)^2
    let c2 = 58.5225; // (0.03 * 255)^2
    
    let numerator = (2.0 * mu1 * mu2 + c1) * (2.0 * sigma12 + c2);
    let denominator = (mu1 * mu1 + mu2 * mu2 + c1) * (sigma1_sq + sigma2_sq + c2);
    
    numerator / denominator
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Convert DynamicImage to ImageBuffer
fn dynamic_image_to_buffer(img: DynamicImage) -> ImageBuffer {
    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    ImageBuffer {
        width,
        height,
        data: rgba.into_raw(),
    }
}

/// Convert ImageBuffer to DynamicImage
fn buffer_to_dynamic_image(img: &ImageBuffer) -> DynamicImage {
    let buffer: RgbaImage = ImgBuffer::from_raw(img.width, img.height, img.data.clone())
        .expect("Invalid image buffer dimensions");
    DynamicImage::ImageRgba8(buffer)
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_image_buffer_creation() {
        let img = ImageBuffer::new(100, 100);
        assert_eq!(img.width, 100);
        assert_eq!(img.height, 100);
        assert_eq!(img.data.len(), 100 * 100 * 4);
    }

    #[test]
    fn test_pixel_operations() {
        let mut img = ImageBuffer::new(10, 10);
        img.set_pixel(5, 5, [255, 128, 64, 255]);
        let pixel = img.get_pixel(5, 5);
        assert!(pixel.is_some());
        assert_eq!(pixel.unwrap(), [255, 128, 64, 255]);
    }

    #[test]
    fn test_rgb_to_grayscale() {
        let mut img = ImageBuffer::new(2, 1);
        img.set_pixel(0, 0, [255, 255, 255, 255]);
        let gray = rgb_to_grayscale(&img);
        assert_eq!(gray.get_gray(0, 0), Some(255));
    }

    #[test]
    fn test_flip_horizontal() {
        let mut img = ImageBuffer::new(2, 1);
        img.set_pixel(0, 0, [100, 0, 0, 255]);
        img.set_pixel(1, 0, [200, 0, 0, 255]);
        let flipped = flip_horizontal(&img);
        assert_eq!(flipped.get_pixel(0, 0).unwrap()[0], 200);
        assert_eq!(flipped.get_pixel(1, 0).unwrap()[0], 100);
    }

    #[test]
    fn test_rotate_90() {
        let mut img = ImageBuffer::new(3, 2);
        img.set_pixel(0, 0, [100, 0, 0, 255]);
        img.set_pixel(1, 0, [150, 0, 0, 255]);
        img.set_pixel(2, 0, [200, 0, 0, 255]);
        img.set_pixel(0, 1, [50, 0, 0, 255]);
        img.set_pixel(1, 1, [100, 0, 0, 255]);
        img.set_pixel(2, 1, [150, 0, 0, 255]);
        
        let rotated = rotate_90(&img, 1);
        assert_eq!(rotated.width, 2);
        assert_eq!(rotated.height, 3);
    }

    #[test]
    fn test_histogram() {
        let img = ImageBuffer::new(10, 10);
        let hist = calc_histogram(&img);
        assert_eq!(hist.channels, 3);
        assert_eq!(hist.bins[0].len(), 256);
    }

    #[test]
    fn test_kernel_creation() {
        let kernel = Kernel::rectangle(3, 3);
        assert_eq!(kernel.rows, 3);
        assert_eq!(kernel.cols, 3);
        assert!((kernel.data.iter().sum::<f64>() - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_scalar_conversion() {
        let scalar = Scalar::new3(128.0, 64.0, 32.0);
        let arr = scalar.as_u8_array();
        assert_eq!(arr, [128, 64, 32, 255]);
    }

    #[test]
    fn test_invert() {
        let mut img = ImageBuffer::new(2, 1);
        img.set_pixel(0, 0, [0, 0, 0, 255]);
        img.set_pixel(1, 0, [255, 255, 255, 255]);
        let inverted = invert(&img);
        assert_eq!(inverted.get_pixel(0, 0).unwrap()[0], 255);
        assert_eq!(inverted.get_pixel(1, 0).unwrap()[0], 0);
    }

    #[test]
    fn test_resize() {
        let img = ImageBuffer::new(100, 100);
        let resized = resize(&img, 50, 50);
        assert_eq!(resized.width, 50);
        assert_eq!(resized.height, 50);
    }

    #[test]
    fn test_crop() {
        let mut img = ImageBuffer::new(100, 100);
        img.set_pixel(50, 50, [255, 0, 0, 255]);
        let cropped = crop(&img, 25, 25, 50, 50);
        assert_eq!(cropped.width, 50);
        assert_eq!(cropped.height, 50);
    }
}

// Simple complex number module
mod complex {
    use std::ops::{Add, Mul, Sub};

    #[derive(Debug, Clone, Copy)]
    pub struct Complex<T> {
        pub re: T,
        pub im: T,
    }

    impl<T: Copy> Complex<T> {
        pub fn new(re: T, im: T) -> Self {
            Complex { re, im }
        }
    }

    impl Complex<f64> {
        pub fn abs(&self) -> f64 {
            (self.re * self.re + self.im * self.im).sqrt()
        }
    }

    impl Add for Complex<f64> {
        type Output = Complex<f64>;
        fn add(self, other: Complex<f64>) -> Complex<f64> {
            Complex::new(self.re + other.re, self.im + other.im)
        }
    }

    impl Sub for Complex<f64> {
        type Output = Complex<f64>;
        fn sub(self, other: Complex<f64>) -> Complex<f64> {
            Complex::new(self.re - other.re, self.im - other.im)
        }
    }

    impl Mul for Complex<f64> {
        type Output = Complex<f64>;
        fn mul(self, other: Complex<f64>) -> Complex<f64> {
            Complex::new(
                self.re * other.re - self.im * other.im,
                self.re * other.im + self.im * other.re,
            )
        }
    }

    impl Mul<f64> for Complex<f64> {
        type Output = Complex<f64>;
        fn mul(self, scalar: f64) -> Complex<f64> {
            Complex::new(self.re * scalar, self.im * scalar)
        }
    }
}
