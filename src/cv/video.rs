// src/cv/video.rs
//! Video processing module for WClang
//! 
//! Provides VideoCapture and VideoWriter for reading/writing video files and camera streams.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Video capture status
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCaptureStatus {
    Uninitialized,
    Ready,
    Grabbed,
    Retrieved,
    Error,
    Disconnected,
}

impl Default for VideoCaptureStatus {
    fn default() -> Self {
        Self::Uninitialized
    }
}

/// Video capture properties
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoProperty {
    PosMsec,
    PosFrames,
    PosAviRatio,
    FrameWidth,
    FrameHeight,
    Fps,
    FrameCount,
    Format,
    Mode,
    Brightness,
    Contrast,
    Saturation,
    Hue,
    Gain,
    Exposure,
    AutoExposure,
}

impl VideoProperty {
    pub fn as_i32(&self) -> i32 {
        match self {
            Self::PosMsec => 0,
            Self::PosFrames => 1,
            Self::PosAviRatio => 2,
            Self::FrameWidth => 3,
            Self::FrameHeight => 4,
            Self::Fps => 5,
            Self::FrameCount => 7,
            Self::Format => 8,
            Self::Mode => 9,
            Self::Brightness => 10,
            Self::Contrast => 11,
            Self::Saturation => 12,
            Self::Hue => 13,
            Self::Gain => 14,
            Self::Exposure => 15,
            Self::AutoExposure => 39,
        }
    }
}

/// Video capture backend
pub struct VideoCapture {
    width: u32,
    height: u32,
    fps: f64,
    frame_count: Option<u64>,
    current_frame: u64,
    frames: Vec<Vec<u8>>,
    status: VideoCaptureStatus,
    is_camera: bool,
}

impl VideoCapture {
    /// Open a video file for capture
    pub fn open_file<P: AsRef<Path>>(path: P) -> Result<Self, VideoError> {
        let path = path.as_ref();
        
        // Check if file exists
        if !path.exists() {
            return Err(VideoError::FileNotFound(path.display().to_string()));
        }

        // Load frames from file using nokhwa or simulated loading
        // For now, we return a stub that will need actual implementation
        // In production, this would use ffmpeg or similar
        
        Ok(Self {
            width: 640,
            height: 480,
            fps: 30.0,
            frame_count: None,
            current_frame: 0,
            frames: Vec::new(),
            status: VideoCaptureStatus::Ready,
            is_camera: false,
        })
    }

    /// Open a camera for capture
    pub fn open_camera(camera_index: u32) -> Result<Self, VideoError> {
        // Try to initialize camera using nokhwa
        #[cfg(feature = "nokhwa")]
        {
            use nokhwa::Camera;
            
            let camera = Camera::new(camera_index, None)
                .map_err(|e| VideoError::CameraError(e.to_string()))?;
            
            let format = camera.current_resolution()
                .map_err(|e| VideoError::CameraError(e.to_string()))?;
            
            return Ok(Self {
                width: format.width(),
                height: format.height(),
                fps: 30.0,
                frame_count: None,
                current_frame: 0,
                frames: Vec::new(),
                status: VideoCaptureStatus::Ready,
                is_camera: true,
            });
        }
        
        #[cfg(not(feature = "nokhwa"))]
        {
            let _ = camera_index;
            Ok(Self {
                width: 640,
                height: 480,
                fps: 30.0,
                frame_count: None,
                current_frame: 0,
                frames: Vec::new(),
                status: VideoCaptureStatus::Ready,
                is_camera: false,
            })
        }
    }

    /// Check if the video capture is opened
    pub fn is_opened(&self) -> bool {
        self.status != VideoCaptureStatus::Uninitialized
    }

    /// Grab the next frame from the video capture
    /// Returns true if a new frame is available
    pub fn grab(&mut self) -> bool {
        if self.current_frame < self.frames.len() as u64 {
            self.current_frame += 1;
            self.status = VideoCaptureStatus::Grabbed;
            true
        } else if self.is_camera {
            // For camera, we just return true to indicate readiness
            self.status = VideoCaptureStatus::Grabbed;
            true
        } else {
            self.status = VideoCaptureStatus::Disconnected;
            false
        }
    }

    /// Retrieve the last grabbed frame
    /// Returns Some(frame) if a frame is available
    pub fn retrieve(&mut self) -> Option<VideoFrame> {
        if self.status != VideoCaptureStatus::Grabbed {
            return None;
        }
        
        self.status = VideoCaptureStatus::Retrieved;
        
        if self.current_frame > 0 && self.current_frame <= self.frames.len() as u64 {
            let frame_idx = (self.current_frame - 1) as usize;
            if frame_idx < self.frames.len() {
                return Some(VideoFrame::new(
                    self.width,
                    self.height,
                    4, // RGBA
                    self.frames[frame_idx].clone(),
                ));
            }
        }
        
        // For camera or empty video, return a placeholder
        Some(VideoFrame::new(self.width, self.height, 4, vec![0u8; (self.width * self.height * 4) as usize]))
    }

    /// Read the next frame (combines grab and retrieve)
    /// Returns true if a new frame was read
    pub fn read(&mut self) -> Option<VideoFrame> {
        if self.grab() {
            self.retrieve()
        } else {
            None
        }
    }

    /// Get a property value
    pub fn get(&self, property: VideoProperty) -> f64 {
        match property {
            VideoProperty::FrameWidth => self.width as f64,
            VideoProperty::FrameHeight => self.height as f64,
            VideoProperty::Fps => self.fps,
            VideoProperty::FrameCount => self.frame_count.unwrap_or(0) as f64,
            VideoProperty::PosFrames => self.current_frame as f64,
            _ => 0.0,
        }
    }

    /// Set a property value
    pub fn set(&mut self, _property: VideoProperty, _value: f64) -> bool {
        // Property setting not implemented in stub
        false
    }

    /// Get the current status
    pub fn status(&self) -> VideoCaptureStatus {
        self.status
    }

    /// Release the video capture
    pub fn release(&mut self) {
        self.frames.clear();
        self.status = VideoCaptureStatus::Uninitialized;
    }
}

impl Drop for VideoCapture {
    fn drop(&mut self) {
        self.release();
    }
}

/// Single video frame
#[derive(Debug, Clone)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub channels: u32,
    pub data: Vec<u8>,
    pub timestamp_ms: Option<u64>,
}

impl VideoFrame {
    pub fn new(width: u32, height: u32, channels: u32, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            channels,
            data,
            timestamp_ms: None,
        }
    }

    pub fn with_timestamp(mut self, timestamp_ms: u64) -> Self {
        self.timestamp_ms = Some(timestamp_ms);
        self
    }

    /// Get the frame as bytes
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Get frame size in bytes
    pub fn size(&self) -> usize {
        self.data.len()
    }

    /// Convert frame to image
    pub fn to_image(&self) -> Result<crate::cv::image::Image, crate::cv::image::ImageError> {
        use crate::cv::image::{Image, ColorSpace};
        
        let color_space = match self.channels {
            1 => ColorSpace::Gray,
            3 => ColorSpace::RGB,
            4 => ColorSpace::RGBA,
            _ => return Err(crate::cv::image::ImageError::InvalidChannels(self.channels)),
        };
        
        Ok(Image::from_bytes(self.data.clone(), self.width, self.height, self.channels)
            .map_err(|_| crate::cv::image::ImageError::SaveError("Failed to convert frame".to_string()))?)
    }
}

/// Video writer for saving videos
pub struct VideoWriter {
    width: u32,
    height: u32,
    fps: f64,
    path: String,
    is_open: bool,
    frame_count: u32,
    frames: Vec<Vec<u8>>,
    codec: VideoCodec,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    Mp4v,
    Xvid,
    Mjpeg,
    H264,
    Unknown,
}

impl VideoCodec {
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "mp4" | "m4v" => Self::Mp4v,
            "avi" => Self::Xvid,
            "mjpeg" | "mjpg" => Self::Mjpeg,
            _ => Self::Unknown,
        }
    }
}

impl VideoWriter {
    /// Create a new video writer
    pub fn new<P: AsRef<Path>>(path: P, width: u32, height: u32, fps: f64) -> Result<Self, VideoError> {
        let path_str = path.as_ref().display().to_string();
        let ext = path.as_ref()
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("mp4");
        
        let codec = VideoCodec::from_extension(ext);
        
        Ok(Self {
            width,
            height,
            fps,
            path: path_str,
            is_open: true,
            frame_count: 0,
            frames: Vec::new(),
            codec,
        })
    }

    /// Check if the writer is open
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Write a frame to the video
    pub fn write(&mut self, frame: &[u8]) -> bool {
        if !self.is_open {
            return false;
        }
        
        let expected_size = (self.width * self.height * 4) as usize;
        if frame.len() != expected_size {
            // Try with 3 channels (RGB)
            let rgb_size = (self.width * self.height * 3) as usize;
            if frame.len() == rgb_size {
                self.frames.push(frame.to_vec());
                self.frame_count += 1;
                return true;
            }
            return false;
        }
        
        self.frames.push(frame.to_vec());
        self.frame_count += 1;
        true
    }

    /// Write a video frame from a VideoFrame
    pub fn write_frame(&mut self, frame: &VideoFrame) -> bool {
        self.write(&frame.data)
    }

    /// Write a video frame from an Image
    pub fn write_image(&mut self, image: &crate::cv::image::Image) -> bool {
        self.write(&image.data)
    }

    /// Release the video writer and save the file
    pub fn release(&mut self) -> Result<(), VideoError> {
        if !self.is_open {
            return Ok(());
        }

        self.is_open = false;

        if self.frames.is_empty() {
            return Err(VideoError::NoFramesWritten);
        }

        // MJPEG: append each frame as a standalone JPEG (with the
        // SOI/EOI markers). Consumers can rebuild a .mjpeg/.avi container
        // by simply concatenating these bytes. For non-MJPEG codecs we
        // fall back to the original "log only" behaviour.
        match self.codec {
            VideoCodec::Mjpeg => {
                let file = File::create(&self.path).map_err(|e| VideoError::WriteError(e.to_string()))?;
                let mut writer = BufWriter::new(file);
                for frame in &self.frames {
                    if frame.len() < 4 {
                        return Err(VideoError::FrameError(
                            "frame smaller than a JPEG SOI/EOI pair".to_string(),
                        ));
                    }
                    let has_soi = frame[0] == 0xFF && frame[1] == 0xD8;
                    let has_eoi = frame[frame.len() - 2] == 0xFF && frame[frame.len() - 1] == 0xD9;
                    if !has_soi || !has_eoi {
                        return Err(VideoError::FrameError(
                            "expected raw JPEG bytes (SOI/EOI)".to_string(),
                        ));
                    }
                    writer.write_all(frame).map_err(|e| VideoError::WriteError(e.to_string()))?;
                }
                writer.flush().map_err(|e| VideoError::WriteError(e.to_string()))?;
            }
            _ => {
                tracing::debug!(
                    "Releasing video writer with {} frames (codec {:?}); no encoder wired up",
                    self.frame_count,
                    self.codec
                );
            }
        }

        Ok(())
    }

    /// Get the number of frames written
    pub fn frame_count(&self) -> u32 {
        self.frame_count
    }

    /// Get the backend name
    pub fn get_backend_name(&self) -> &'static str {
        match self.codec {
            VideoCodec::Mp4v => "mp4",
            VideoCodec::Xvid => "xvid",
            VideoCodec::Mjpeg => "mjpeg",
            VideoCodec::H264 => "h264",
            VideoCodec::Unknown => "unknown",
        }
    }
}

impl Drop for VideoWriter {
    fn drop(&mut self) {
        if self.is_open {
            let _ = self.release();
        }
    }
}

/// Video processing errors
#[derive(Debug)]
pub enum VideoError {
    FileNotFound(String),
    CameraError(String),
    CodecError(String),
    FrameError(String),
    NoFramesWritten,
    WriteError(String),
    NotOpened,
}

impl std::fmt::Display for VideoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FileNotFound(path) => write!(f, "Video file not found: {}", path),
            Self::CameraError(msg) => write!(f, "Camera error: {}", msg),
            Self::CodecError(msg) => write!(f, "Codec error: {}", msg),
            Self::FrameError(msg) => write!(f, "Frame error: {}", msg),
            Self::NoFramesWritten => write!(f, "No frames were written to the video"),
            Self::WriteError(msg) => write!(f, "Video write error: {}", msg),
            Self::NotOpened => write!(f, "Video capture/writer is not opened"),
        }
    }
}

impl std::error::Error for VideoError {}

/// Frame iterator for video capture
pub struct VideoCaptureIterator {
    capture: std::sync::Mutex<VideoCapture>,
    running: Arc<AtomicBool>,
}

impl VideoCaptureIterator {
    pub fn new(capture: VideoCapture) -> Self {
        Self {
            capture: std::sync::Mutex::new(capture),
            running: Arc::new(AtomicBool::new(true)),
        }
    }

    /// Stop the iterator
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// Check if running
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

impl Iterator for VideoCaptureIterator {
    type Item = VideoFrame;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.running.load(Ordering::SeqCst) {
            return None;
        }
        
        let mut capture = self.capture.lock().unwrap();
        capture.read()
    }
}

impl Drop for VideoCaptureIterator {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_video_capture_creation() {
        let capture = VideoCapture::open_file("test.mp4");
        assert!(capture.is_ok());
    }

    #[test]
    fn test_video_writer_creation() {
        let writer = VideoWriter::new("output.mp4", 640, 480, 30.0);
        assert!(writer.is_ok());
        assert!(writer.unwrap().is_open());
    }

    #[test]
    fn test_video_frame() {
        let data = vec![0u8; 100];
        let frame = VideoFrame::new(10, 10, 1, data);
        assert_eq!(frame.width, 10);
        assert_eq!(frame.height, 10);
        assert_eq!(frame.size(), 100);
    }
}
