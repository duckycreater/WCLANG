// src/cv/object_detection.rs
//! Comprehensive object detection module for WClang
//! 
//! Provides DNN-based object detection with support for YOLO, SSD, Faster-RCNN models.
//! Includes face detection, segmentation, OCR, and comprehensive preprocessing/postprocessing.

use std::collections::HashMap;
use std::path::Path;

/// ============================================================================
/// Core Data Structures
/// ============================================================================

/// Bounding box format for coordinates
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BboxFormat {
    /// Format: [x, y, width, height]
    Xywh,
    /// Format: [x1, y1, x2, y2]
    Xyxy,
    /// Format: [cx, cy, width, height] (normalized 0-1)
    CxcywhNorm,
}

/// IoU (Intersection over Union) type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IouType {
    /// Standard IoU
    IoU,
    /// Generalized IoU
    GIoU,
    /// Distance IoU
    DIoU,
    /// Complete IoU
    CIoU,
}

/// Bounding box for detected object
#[derive(Debug, Clone)]
pub struct BoundingBox {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl BoundingBox {
    /// Create a new bounding box
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self { x, y, width, height }
    }

    /// Create from XYXY format
    pub fn from_xyxy(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self {
            x: x1,
            y: y1,
            width: x2 - x1,
            height: y2 - y1,
        }
    }

    /// Create from center format
    pub fn from_cxcywh(cx: f32, cy: f32, width: f32, height: f32) -> Self {
        Self {
            x: cx - width / 2.0,
            y: cy - height / 2.0,
            width,
            height,
        }
    }

    /// Get the area of the bounding box
    pub fn area(&self) -> f32 {
        self.width * self.height
    }

    /// Get the x2 (right) coordinate
    pub fn x2(&self) -> f32 {
        self.x + self.width
    }

    /// Get the y2 (bottom) coordinate
    pub fn y2(&self) -> f32 {
        self.y + self.height
    }

    /// Get center point
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Convert to XYXY format
    pub fn to_xyxy(&self) -> (f32, f32, f32, f32) {
        (self.x, self.y, self.x + self.width, self.y + self.height)
    }

    /// Calculate intersection over union with another box
    pub fn iou(&self, other: &BoundingBox) -> f32 {
        bbox_iou(self, other, IouType::IoU)
    }

    /// Clip box coordinates to image boundaries
    pub fn clip(&self, img_width: f32, img_height: f32) -> Self {
        bbox_clip(self, img_width, img_height)
    }

    /// Scale box coordinates
    pub fn scale(&self, scale_x: f32, scale_y: f32) -> Self {
        bbox_scale(self, scale_x, scale_y)
    }

    /// Scale box from letterbox padding
    pub fn scale_from_letterbox(&self, pad_x: f32, pad_y: f32, scale: f32) -> Self {
        Self {
            x: (self.x - pad_x) / scale,
            y: (self.y - pad_y) / scale,
            width: self.width / scale,
            height: self.height / scale,
        }
    }

    /// Get intersection with another box
    pub fn intersection(&self, other: &BoundingBox) -> Option<BoundingBox> {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = self.x2().min(other.x2());
        let y2 = self.y2().min(other.y2());

        if x2 > x1 && y2 > y1 {
            Some(BoundingBox::from_xyxy(x1, y1, x2, y2))
        } else {
            None
        }
    }

    /// Get union with another box
    pub fn union(&self, other: &BoundingBox) -> f32 {
        bbox_union(self, other)
    }

    /// Check if point is inside box
    pub fn contains_point(&self, px: f32, py: f32) -> bool {
        px >= self.x && px <= self.x2() && py >= self.y && py <= self.y2()
    }

    /// Convert from XYXY to XYWH
    pub fn xyxy_to_xywh(x1: f32, y1: f32, x2: f32, y2: f32) -> (f32, f32, f32, f32) {
        (x1, y1, x2 - x1, y2 - y1)
    }

    /// Convert from XYWH to XYXY
    pub fn xywh_to_xyxy(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
        (x, y, x + w, y + h)
    }
}

/// Detection class label
#[derive(Debug, Clone)]
pub struct ClassLabel {
    pub id: i32,
    pub name: String,
    pub color: (u8, u8, u8),
}

impl ClassLabel {
    pub fn new(id: i32, name: &str) -> Self {
        Self {
            id,
            name: name.to_string(),
            color: Self::generate_color(id),
        }
    }

    fn generate_color(id: i32) -> (u8, u8, u8) {
        // Generate consistent colors based on class ID using golden ratio
        let hue = (id as f32 * 137.508) % 360.0;
        Self::hsv_to_rgb(hue, 0.7, 0.9)
    }

    fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
        let c = v * s;
        let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
        let m = v - c;
        
        let (r, g, b) = if h < 60.0 {
            (c, x, 0.0)
        } else if h < 120.0 {
            (x, c, 0.0)
        } else if h < 180.0 {
            (0.0, c, x)
        } else if h < 240.0 {
            (0.0, x, c)
        } else if h < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };

        (
            ((r + m) * 255.0) as u8,
            ((g + m) * 255.0) as u8,
            ((b + m) * 255.0) as u8,
        )
    }

    /// Get default colors for common classes
    pub fn get_color_for_class(class_id: i32) -> (u8, u8, u8) {
        let colors: &[(i32, u8, u8, u8)] = &[
            (0, 220, 20, 60),     // person - red
            (1, 119, 220, 119),   // bicycle - green
            (2, 0, 119, 221),     // car - blue
            (3, 255, 0, 0),       // motorcycle - bright red
            (15, 255, 127, 0),    // cat - orange
            (16, 255, 0, 255),    // dog - magenta
            (17, 127, 0, 255),    // horse - purple
        ];

        colors.iter()
            .find(|(id, _, _, _)| *id == class_id)
            .map(|(_, r, g, b)| (*r, *g, *b))
            .unwrap_or_else(|| Self::generate_color(class_id))
    }
}

/// Single detection result
#[derive(Debug, Clone)]
pub struct Detection {
    pub class_id: i32,
    pub class_name: String,
    pub confidence: f32,
    pub bbox: BoundingBox,
    pub class_probs: Option<Vec<f32>>,
    pub landmarks: Option<Vec<(f32, f32)>>,
    pub mask: Option<Vec<u8>>,
    pub track_id: Option<i32>,
}

impl Detection {
    pub fn new(class_id: i32, class_name: &str, confidence: f32, bbox: BoundingBox) -> Self {
        Self {
            class_id,
            class_name: class_name.to_string(),
            confidence,
            bbox,
            class_probs: None,
            landmarks: None,
            mask: None,
            track_id: None,
        }
    }

    pub fn with_probs(mut self, probs: Vec<f32>) -> Self {
        self.class_probs = Some(probs);
        self
    }

    pub fn with_landmarks(mut self, landmarks: Vec<(f32, f32)>) -> Self {
        self.landmarks = Some(landmarks);
        self
    }

    pub fn with_mask(mut self, mask: Vec<u8>) -> Self {
        self.mask = Some(mask);
        self
    }

    pub fn with_track_id(mut self, track_id: i32) -> Self {
        self.track_id = Some(track_id);
        self
    }

    /// Get the color for this detection's class
    pub fn color(&self) -> (u8, u8, u8) {
        ClassLabel::get_color_for_class(self.class_id)
    }

    /// Get formatted label with confidence
    pub fn label(&self) -> String {
        format!("{} {:.1}%", self.class_name, self.confidence * 100.0)
    }
}

/// Detection result containing all detections from a frame
#[derive(Debug, Clone)]
pub struct DetectionResult {
    pub detections: Vec<Detection>,
    pub image_id: usize,
    pub image_width: u32,
    pub image_height: u32,
    pub timestamp_ms: Option<u64>,
}

impl DetectionResult {
    pub fn new(image_width: u32, image_height: u32) -> Self {
        Self {
            detections: Vec::new(),
            image_id: 0,
            image_width,
            image_height,
            timestamp_ms: None,
        }
    }

    pub fn with_id(mut self, id: usize) -> Self {
        self.image_id = id;
        self
    }

    pub fn with_detections(mut self, detections: Vec<Detection>) -> Self {
        self.detections = detections;
        self
    }

    pub fn with_timestamp(mut self, timestamp_ms: u64) -> Self {
        self.timestamp_ms = Some(timestamp_ms);
        self
    }

    pub fn len(&self) -> usize {
        self.detections.len()
    }

    pub fn is_empty(&self) -> bool {
        self.detections.is_empty()
    }

    pub fn filter_by_confidence(&self, threshold: f32) -> Vec<&Detection> {
        self.detections
            .iter()
            .filter(|d| d.confidence >= threshold)
            .collect()
    }

    pub fn filter_by_class(&self, class_id: i32) -> Vec<&Detection> {
        self.detections
            .iter()
            .filter(|d| d.class_id == class_id)
            .collect()
    }

    /// Apply non-maximum suppression
    pub fn nms(&self, iou_threshold: f32) -> Self {
        nms_detections(&self.detections, iou_threshold)
    }

    /// Sort detections by confidence
    pub fn sort_by_confidence(&mut self) {
        self.detections.sort_by(|a, b| {
            b.confidence.partial_cmp(&a.confidence).unwrap_or(std::cmp::Ordering::Equal)
        });
    }

    /// Get class counts
    pub fn class_counts(&self) -> HashMap<i32, usize> {
        let mut counts = HashMap::new();
        for det in &self.detections {
            *counts.entry(det.class_id).or_insert(0) += 1;
        }
        counts
    }

    /// Get detections sorted by area (largest first)
    pub fn sorted_by_area(&self) -> Vec<&Detection> {
        let mut detections: Vec<_> = self.detections.iter().collect();
        detections.sort_by(|a, b| {
            let area_a = a.bbox.area();
            let area_b = b.bbox.area();
            area_b.partial_cmp(&area_a).unwrap_or(std::cmp::Ordering::Equal)
        });
        detections
    }
}

/// ============================================================================
/// DNN Model Infrastructure
/// ============================================================================

/// DNN model wrapper for ONNX/inference
pub struct DnnModel {
    model_path: Option<String>,
    input_names: Vec<String>,
    output_names: Vec<String>,
    input_shape: Vec<i64>,
    output_shape: Vec<i64>,
    is_loaded: bool,
    backend: DnnBackend,
}

/// DNN backend options
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DnnBackend {
    /// OpenCV DNN module
    OpenCV,
    /// ONNX Runtime
    OnnxRuntime,
    /// OpenVINO
    OpenVino,
    /// CoreML
    CoreML,
    /// TensorRT
    TensorRT,
    /// Fallback CPU
    Cpu,
}

impl DnnModel {
    pub fn new() -> Self {
        Self {
            model_path: None,
            input_names: vec!["images".to_string()],
            output_names: vec!["output".to_string()],
            input_shape: vec![1, 3, 640, 640],
            output_shape: vec![1, 84, 8400],
            is_loaded: false,
            backend: DnnBackend::Cpu,
        }
    }

    pub fn with_path(mut self, path: &str) -> Self {
        self.model_path = Some(path.to_string());
        self
    }

    pub fn with_input_name(mut self, name: &str) -> Self {
        self.input_names = vec![name.to_string()];
        self
    }

    pub fn with_output_names(mut self, names: Vec<&str>) -> Self {
        self.output_names = names.iter().map(|s| s.to_string()).collect();
        self
    }

    pub fn with_input_shape(mut self, shape: Vec<i64>) -> Self {
        self.input_shape = shape;
        self
    }

    pub fn with_backend(mut self, backend: DnnBackend) -> Self {
        self.backend = backend;
        self
    }

    /// Load model from file
    pub fn load(&mut self) -> Result<(), DetectionError> {
        let path = self.model_path.as_ref()
            .ok_or(DetectionError::ModelNotFound)?;

        if !Path::new(path).exists() {
            return Err(DetectionError::ModelNotFound);
        }

        // In full implementation, this would:
        // - Load ONNX model using ONNX Runtime, or
        // - Load OpenCV DNN model, or
        // - Load TensorRT engine, etc.
        
        self.is_loaded = true;
        Ok(())
    }

    pub fn is_loaded(&self) -> bool {
        self.is_loaded
    }

    /// Run inference on preprocessed input
    pub fn infer(&self, input: &[f32]) -> Result<Vec<f32>, DetectionError> {
        if !self.is_loaded {
            return Err(DetectionError::ModelNotLoaded);
        }
        
        // Placeholder for actual inference
        // In full implementation, this would call the appropriate runtime
        Ok(vec![])
    }

    /// Get input dimensions
    pub fn input_size(&self) -> (i64, i64) {
        (self.input_shape.get(2).copied().unwrap_or(640),
         self.input_shape.get(3).copied().unwrap_or(640))
    }

    /// Get number of classes from output shape (for YOLO)
    pub fn num_classes(&self) -> i64 {
        // YOLO format: [batch, (4+1+num_classes)*num_anchors, num_predictions]
        // For 80 classes: 85 values per anchor
        if self.output_shape.len() >= 2 {
            let output_dim = self.output_shape[1];
            if output_dim > 85 {
                output_dim - 85 // Assume 4 bbox + 1 objectness = 85 base
            } else {
                80 // Default COCO classes
            }
        } else {
            80
        }
    }
}

impl Default for DnnModel {
    fn default() -> Self {
        Self::new()
    }
}

/// ============================================================================
/// YOLO Model Support
/// ============================================================================

/// YOLO model version
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum YoloVersion {
    YoloV5,
    YoloV8,
    YoloV11,
    YoloV12,
}

/// YOLO detection model
pub struct YoloModel {
    model: DnnModel,
    version: YoloVersion,
    conf_threshold: f32,
    iou_threshold: f32,
    max_detections: usize,
    class_names: Vec<String>,
   agnostic_nms: bool,
    input_size: (u32, u32),
}

impl YoloModel {
    pub fn new() -> Self {
        Self {
            model: DnnModel::new()
                .with_input_name("images")
                .with_output_names(vec!["output0"]),
            version: YoloVersion::YoloV8,
            conf_threshold: 0.25,
            iou_threshold: 0.45,
            max_detections: 300,
            class_names: Self::coco_class_names(),
            agnostic_nms: false,
            input_size: (640, 640),
        }
    }

    pub fn with_version(mut self, version: YoloVersion) -> Self {
        self.version = version;
        self
    }

    pub fn with_confidence_threshold(mut self, threshold: f32) -> Self {
        self.conf_threshold = threshold;
        self
    }

    pub fn with_iou_threshold(mut self, threshold: f32) -> Self {
        self.iou_threshold = threshold;
        self
    }

    pub fn with_max_detections(mut self, max: usize) -> Self {
        self.max_detections = max;
        self
    }

    pub fn with_input_size(mut self, width: u32, height: u32) -> Self {
        self.input_size = (width, height);
        self.model = self.model.with_input_shape(vec![1, 3, height as i64, width as i64]);
        self
    }

    pub fn with_class_names(mut self, names: Vec<&str>) -> Self {
        self.class_names = names.iter().map(|s| s.to_string()).collect();
        self
    }

    /// Load model from ONNX file
    pub fn load_from_onnx(&mut self, path: &str) -> Result<(), DetectionError> {
        self.model = DnnModel::new()
            .with_path(path)
            .with_input_name("images")
            .with_output_names(vec!["output0"]);
        self.model.load()
    }

    /// Preprocess image for YOLO input
    pub fn preprocess(&self, image: &crate::cv::image::Image) -> (Vec<f32>, LetterboxInfo) {
        preprocess_yolo(image, self.input_size.0, self.input_size.1)
    }

    /// Postprocess YOLO outputs to detections
    pub fn postprocess(&self, outputs: &[f32], orig_width: u32, orig_height: u32) -> DetectionResult {
        postprocess_yolo(
            outputs,
            &self.class_names,
            orig_width,
            orig_height,
            self.conf_threshold,
            self.iou_threshold,
            self.max_detections,
            self.agnostic_nms,
        )
    }

    /// Detect objects in image
    pub fn detect(&self, image: &crate::cv::image::Image) -> Result<DetectionResult, DetectionError> {
        let (input_data, letterbox) = self.preprocess(image);
        let outputs = self.model.infer(&input_data)?;
        let mut result = self.postprocess(&outputs, image.width, image.height);
        result = result.nms(self.iou_threshold);
        Ok(result)
    }

    /// COCO class names
    pub fn coco_class_names() -> Vec<String> {
        vec![
            "person", "bicycle", "car", "motorcycle", "airplane", "bus", "train", "truck", "boat",
            "traffic light", "fire hydrant", "stop sign", "parking meter", "bench", "bird", "cat",
            "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra", "giraffe", "backpack",
            "umbrella", "handbag", "tie", "suitcase", "frisbee", "skis", "snowboard", "sports ball",
            "kite", "baseball bat", "baseball glove", "skateboard", "surfboard", "tennis racket",
            "bottle", "wine glass", "cup", "fork", "knife", "spoon", "bowl", "banana", "apple",
            "sandwich", "orange", "broccoli", "carrot", "hot dog", "pizza", "donut", "cake", "chair",
            "couch", "potted plant", "bed", "dining table", "toilet", "tv", "laptop", "mouse",
            "remote", "keyboard", "cell phone", "microwave", "oven", "toaster", "sink", "refrigerator",
            "book", "clock", "vase", "scissors", "teddy bear", "hair drier", "toothbrush",
        ]
    }
}

impl Default for YoloModel {
    fn default() -> Self {
        Self::new()
    }
}

/// Letterbox padding info
#[derive(Debug, Clone)]
pub struct LetterboxInfo {
    pub new_width: u32,
    pub new_height: u32,
    pub pad_x: f32,
    pub pad_y: f32,
    pub scale: f32,
    pub dw: f32,
    pub dh: f32,
}

impl LetterboxInfo {
    pub fn new() -> Self {
        Self {
            new_width: 0,
            new_height: 0,
            pad_x: 0.0,
            pad_y: 0.0,
            scale: 1.0,
            dw: 0.0,
            dh: 0.0,
        }
    }

    /// Scale bounding box back to original image coordinates
    pub fn scale_bbox(&self, bbox: &BoundingBox) -> BoundingBox {
        bbox.scale_from_letterbox(self.pad_x, self.pad_y, self.scale)
    }
}

impl Default for LetterboxInfo {
    fn default() -> Self {
        Self::new()
    }
}

/// ============================================================================
/// SSD/Faster-RCNN Support
/// ============================================================================

/// SSD model configuration
pub struct SsdConfig {
    pub num_classes: usize,
    pub keep_top_k: usize,
    pub nms_threshold: f32,
    pub conf_threshold: f32,
    pub code_type: SsdCodeType,
}

#[derive(Debug, Clone, Copy)]
pub enum SsdCodeType {
    Corner,
    CenterSize,
    MinMax,
}

impl Default for SsdConfig {
    fn default() -> Self {
        Self {
            num_classes: 91,
            keep_top_k: 100,
            nms_threshold: 0.45,
            conf_threshold: 0.5,
            code_type: SsdCodeType::CenterSize,
        }
    }
}

/// SSD/Faster-RCNN detector
pub struct SsdDetector {
    model: DnnModel,
    config: SsdConfig,
    class_names: Vec<String>,
    variances: [f32; 2],
}

impl SsdDetector {
    pub fn new() -> Self {
        Self {
            model: DnnModel::new(),
            config: SsdConfig::default(),
            class_names: Self::coco_class_names(),
            variances: [0.1, 0.2],
        }
    }

    pub fn with_config(mut self, config: SsdConfig) -> Self {
        self.config = config;
        self
    }

    pub fn with_class_names(mut self, names: Vec<&str>) -> Self {
        self.class_names = names.iter().map(|s| s.to_string()).collect();
        self
    }

    /// Load SSD model from file
    pub fn load(&mut self, path: &str) -> Result<(), DetectionError> {
        self.model = DnnModel::new().with_path(path);
        self.model.load()
    }

    /// Preprocess for SSD
    pub fn preprocess(&self, image: &crate::cv::image::Image) -> Vec<f32> {
        preprocess_ssd(image)
    }

    /// Decode detection outputs from feature maps
    pub fn decode_outputs(&self, outputs: &[f32], orig_width: u32, orig_height: u32) -> Vec<Detection> {
        let mut detections = Vec::new();
        
        // Simplified decode - in real implementation, this parses
        // the feature maps from the SSD network output
        let num_classes = self.config.num_classes;
        let background_id = 0;

        // Placeholder: In real implementation, parse per-feature-map
        // Decode bounding boxes and class scores from outputs
        
        detections
    }

    /// Detect with full pipeline
    pub fn detect(&self, image: &crate::cv::image::Image) -> Result<DetectionResult, DetectionError> {
        if !self.model.is_loaded() {
            return Err(DetectionError::ModelNotLoaded);
        }

        let input_data = self.preprocess(image);
        let _outputs = self.model.infer(&input_data)?;
        
        let mut result = DetectionResult::new(image.width, image.height);
        // Decode and process outputs
        Ok(result)
    }

    pub fn coco_class_names() -> Vec<String> {
        vec![
            "__background__", "person", "bicycle", "car", "motorcycle", "airplane", "bus", "train",
            "truck", "boat", "traffic light", "fire hydrant", "stop sign", "parking meter", "bench",
            "bird", "cat", "dog", "horse", "sheep", "cow", "elephant", "bear", "zebra", "giraffe",
            "backpack", "umbrella", "handbag", "tie", "suitcase", "frisbee", "skis", "snowboard",
            "sports ball", "kite", "baseball bat", "baseball glove", "skateboard", "surfboard",
            "tennis racket", "bottle", "wine glass", "cup", "fork", "knife", "spoon", "bowl",
            "banana", "apple", "sandwich", "orange", "broccoli", "carrot", "hot dog", "pizza",
            "donut", "cake", "chair", "couch", "potted plant", "bed", "dining table", "toilet",
            "tv", "laptop", "mouse", "remote", "keyboard", "cell phone", "microwave", "oven",
            "toaster", "sink", "refrigerator", "book", "clock", "vase", "scissors", "teddy bear",
            "hair drier", "toothbrush",
        ]
    }
}

impl Default for SsdDetector {
    fn default() -> Self {
        Self::new()
    }
}

/// ============================================================================
/// Non-Maximum Suppression (NMS)
/// ============================================================================

/// NMS configuration
#[derive(Debug, Clone)]
pub struct NmsConfig {
    pub iou_threshold: f32,
    pub score_threshold: f32,
    pub max_output: usize,
    pub soft_nms_sigma: Option<f32>,
    pub per_class: bool,
}

impl Default for NmsConfig {
    fn default() -> Self {
        Self {
            iou_threshold: 0.45,
            score_threshold: 0.25,
            max_output: 300,
            soft_nms_sigma: None,
            per_class: true,
        }
    }
}

/// Apply standard Non-Maximum Suppression
/// Returns indices of boxes to keep
pub fn nms(boxes: &[BoundingBox], scores: &[f32], iou_threshold: f32) -> Vec<usize> {
    if boxes.len() != scores.len() {
        return vec![];
    }

    let mut indices: Vec<usize> = (0..boxes.len()).collect();
    
    // Sort by score (descending)
    indices.sort_by(|&a, &b| {
        scores[b].partial_cmp(&scores[a]).unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut keep = Vec::new();
    let mut suppressed = vec![false; boxes.len()];

    while let Some(&idx) = indices.first() {
        if suppressed[idx] {
            indices.remove(0);
            continue;
        }

        keep.push(idx);
        
        for &other_idx in &indices[1..] {
            if suppressed[other_idx] {
                continue;
            }

            let iou = boxes[idx].iou(&boxes[other_idx]);
            if iou > iou_threshold {
                suppressed[other_idx] = true;
            }
        }
        
        indices.remove(0);
    }

    keep
}

/// Apply Soft-NMS (reduces scores of overlapping boxes instead of removing)
pub fn soft_nms(boxes: &[BoundingBox], scores: &mut [f32], iou_threshold: f32, sigma: f32) -> Vec<usize> {
    if boxes.len() != scores.len() {
        return vec![];
    }

    let n = boxes.len();
    let mut indices: Vec<usize> = (0..n).collect();

    // Sort by score
    indices.sort_by(|&a, &b| {
        scores[b].partial_cmp(&scores[a]).unwrap_or(std::cmp::Ordering::Equal)
    });

    for i in 0..n {
        let max_idx = i;
        let mut max_score = scores[indices[i]];

        // Find max in remaining
        for j in (i + 1)..n {
            if scores[indices[j]] > max_score {
                max_score = scores[indices[j]];
                indices.swap(i, j);
            }
        }

        // Suppress overlapping boxes using Gaussian weighting
        for j in (i + 1)..n {
            let iou = boxes[indices[i]].iou(&boxes[indices[j]]);
            if iou > 0.0 {
                let weight = (-iou * iou / sigma).exp();
                scores[indices[j]] *= weight;
                
                if scores[indices[j]] < 0.01 {
                    scores[indices[j]] = 0.0;
                }
            }
        }
    }

    // Return indices with score > threshold
    indices.into_iter()
        .filter(|&idx| scores[idx] > 0.01)
        .collect()
}

/// Apply NMS per class
pub fn nms_per_class(
    boxes: &[BoundingBox],
    scores: &[f32],
    class_ids: &[i32],
    iou_threshold: f32,
) -> Vec<usize> {
    let mut keep = Vec::new();
    
    // Group by class
    let mut class_groups: HashMap<i32, Vec<usize>> = HashMap::new();
    for (i, &class_id) in class_ids.iter().enumerate() {
        class_groups.entry(class_id).or_default().push(i);
    }

    // Apply NMS within each class
    for (_, &idx) in class_groups.iter().enumerate() {
        let class_boxes: Vec<_> = idx.iter().map(|&i| boxes[i].clone()).collect();
        let class_scores: Vec<_> = idx.iter().map(|&i| scores[i]).collect();
        
        let class_keep = nms(&class_boxes, &class_scores, iou_threshold);
        keep.extend(class_keep.iter().map(|&ci| idx[ci]));
    }

    keep
}

/// Apply NMS to detections
pub fn nms_detections(detections: &[Detection], iou_threshold: f32) -> DetectionResult {
    if detections.is_empty() {
        return DetectionResult::new(0, 0).with_detections(vec![]);
    }

    let boxes: Vec<_> = detections.iter().map(|d| d.bbox.clone()).collect();
    let scores: Vec<_> = detections.iter().map(|d| d.confidence).collect();
    let class_ids: Vec<_> = detections.iter().map(|d| d.class_id).collect();

    let keep_indices = nms_per_class(&boxes, &scores, &class_ids, iou_threshold);

    let filtered: Vec<_> = keep_indices.iter()
        .map(|&i| detections[i].clone())
        .collect();

    let mut result = DetectionResult::new(0, 0);
    result.detections = filtered;
    result
}

/// ============================================================================
/// Bounding Box Utilities
/// ============================================================================

/// Calculate IoU between two boxes
pub fn bbox_iou(box1: &BoundingBox, box2: &BoundingBox, iou_type: IouType) -> f32 {
    match iou_type {
        IouType::IoU => calculate_iou(box1, box2),
        IouType::GIoU => calculate_giou(box1, box2),
        IouType::DIoU => calculate_diou(box1, box2),
        IouType::CIoU => calculate_ciou(box1, box2),
    }
}

fn calculate_iou(box1: &BoundingBox, box2: &BoundingBox) -> f32 {
    let x1 = box1.x.max(box2.x);
    let y1 = box1.y.max(box2.y);
    let x2 = box1.x2().min(box2.x2());
    let y2 = box1.y2().min(box2.y2());

    let intersection = (x2 - x1).max(0.0) * (y2 - y1).max(0.0);
    let union = box1.area() + box2.area() - intersection;

    if union > 0.0 {
        intersection / union
    } else {
        0.0
    }
}

fn calculate_giou(box1: &BoundingBox, box2: &BoundingBox) -> f32 {
    let iou = calculate_iou(box1, box2);
    
    // Find enclosing box
    let min_x = box1.x.min(box2.x);
    let min_y = box1.y.min(box2.y);
    let max_x = box1.x2().max(box2.x2());
    let max_y = box1.y2().max(box2.y2());
    
    let enclose_area = (max_x - min_x) * (max_y - min_y);
    let giou = iou - (enclose_area - box1.area() - box2.area() + calculate_iou(box1, box2)) / enclose_area;
    
    giou
}

fn calculate_diou(box1: &BoundingBox, box2: &BoundingBox) -> f32 {
    let iou = calculate_iou(box1, box2);
    
    let (cx1, cy1) = box1.center();
    let (cx2, cy2) = box2.center();
    let dist = ((cx1 - cx2).powi(2) + (cy1 - cy2).powi(2)).sqrt();
    
    // Diagonal of enclosing box
    let min_x = box1.x.min(box2.x);
    let min_y = box1.y.min(box2.y);
    let max_x = box1.x2().max(box2.x2());
    let max_y = box1.y2().max(box2.y2());
    let diag = ((max_x - min_x).powi(2) + (max_y - min_y).powi(2)).sqrt();
    
    let diou = iou - (dist.powi(2) / diag.powi(2));
    
    diou
}

fn calculate_ciou(box1: &BoundingBox, box2: &BoundingBox) -> f32 {
    let iou = calculate_iou(box1, box2);
    
    let (cx1, cy1) = box1.center();
    let (cx2, cy2) = box2.center();
    let w1 = box1.width;
    let h1 = box1.height;
    let w2 = box2.width;
    let h2 = box2.height;
    
    // Aspect ratio term
    let ar_term = (4.0 / std::f32::consts::PI.powi(2)) * 
        ((w1 / h1).atan() - (w2 / h2).atan()).powi(2);
    
    // Distance term (simplified)
    let dist_term = 0.0; // Simplified
    
    let ciou = iou - ar_term - dist_term;
    
    ciou.clamp(-1.0, 1.0)
}

/// Clip box to image boundaries
pub fn bbox_clip(box: &BoundingBox, width: f32, height: f32) -> BoundingBox {
    BoundingBox::new(
        box.x.clamp(0.0, width - box.width),
        box.y.clamp(0.0, height - box.height),
        box.width.min(width - box.x.max(0.0)),
        box.height.min(height - box.y.max(0.0)),
    )
}

/// Scale box coordinates
pub fn bbox_scale(box: &BoundingBox, scale_x: f32, scale_y: f32) -> BoundingBox {
    BoundingBox::new(
        box.x * scale_x,
        box.y * scale_y,
        box.width * scale_x,
        box.height * scale_y,
    )
}

/// Convert XYXY to XYWH
pub fn bbox_xyxy_to_xywh(x1: f32, y1: f32, x2: f32, y2: f32) -> (f32, f32, f32, f32) {
    (x1, y1, x2 - x1, y2 - y1)
}

/// Convert XYWH to XYXY
pub fn bbox_xywh_to_xyxy(x: f32, y: f32, w: f32, h: f32) -> (f32, f32, f32, f32) {
    (x, y, x + w, y + h)
}

/// Calculate bounding box area
pub fn bbox_area(box: &BoundingBox) -> f32 {
    box.width * box.height
}

/// Calculate intersection of two boxes
pub fn bbox_intersection(box1: &BoundingBox, box2: &BoundingBox) -> Option<BoundingBox> {
    box1.intersection(box2)
}

/// Calculate union of two boxes
pub fn bbox_union(box1: &BoundingBox, box2: &BoundingBox) -> f32 {
    box1.area() + box2.area() - match box1.intersection(box2) {
        Some(inter) => inter.area(),
        None => 0.0,
    }
}

/// ============================================================================
/// Preprocessing Pipeline
/// ============================================================================

/// Normalization stats for different datasets
#[derive(Debug, Clone, Copy)]
pub enum NormStats {
    ImageNet,
    Coco,
    Yolo,
    None,
}

impl NormStats {
    pub fn mean(&self) -> (f32, f32, f32) {
        match self {
            Self::ImageNet => (0.485, 0.456, 0.406),
            Self::Coco => (0.471, 0.480, 0.450),
            Self::Yolo => (0.0, 0.0, 0.0),
            Self::None => (0.0, 0.0, 0.0),
        }
    }

    pub fn std(&self) -> (f32, f32, f32) {
        match self {
            Self::ImageNet => (0.229, 0.224, 0.225),
            Self::Coco => (0.289, 0.287, 0.287),
            Self::Yolo => (1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0),
            Self::None => (1.0, 1.0, 1.0),
        }
    }
}

/// Letterbox resize (maintain aspect ratio with padding)
pub fn letterbox_resize(
    image: &crate::cv::image::Image,
    target_width: u32,
    target_height: u32,
) -> (Vec<u8>, LetterboxInfo) {
    let (orig_w, orig_h) = (image.width as f32, image.height as f32);
    let (target_w, target_h) = (target_width as f32, target_height as f32);

    // Calculate scale to fit within target while maintaining aspect ratio
    let scale = (target_w / orig_w).min(target_h / orig_h);
    let new_w = (orig_w * scale) as u32;
    let new_h = (orig_h * scale) as u32;

    // Calculate padding
    let pad_w = (target_width - new_w) as f32 / 2.0;
    let pad_h = (target_height - new_h) as f32 / 2.0;

    // Resize image
    let resized = image.resize(new_w, new_h);
    let mut output = vec![128u8; (target_width * target_height * 4) as usize];

    // Copy resized image with padding
    for y in 0..new_h {
        for x in 0..new_w {
            let src_idx = ((y * new_w + x) * 4) as usize;
            let dst_idx = (((y + pad_h as u32) * target_width + (x + pad_w as u32)) * 4) as usize;
            
            if dst_idx + 3 < output.len() {
                output[dst_idx] = resized.data[src_idx];
                output[dst_idx + 1] = resized.data[src_idx + 1];
                output[dst_idx + 2] = resized.data[src_idx + 2];
                output[dst_idx + 3] = 255;
            }
        }
    }

    let letterbox_info = LetterboxInfo {
        new_width: new_w,
        new_height: new_h,
        pad_x: pad_w,
        pad_y: pad_h,
        scale,
        dw: pad_w,
        dh: pad_h,
    };

    (output, letterbox_info)
}

/// Preprocess for YOLO model
pub fn preprocess_yolo(
    image: &crate::cv::image::Image,
    target_width: u32,
    target_height: u32,
) -> (Vec<f32>, LetterboxInfo) {
    let (_, letterbox) = letterbox_resize(image, target_width, target_height);
    
    // Convert to CHW format with normalization
    let mut input = vec![0.0f32; (3 * target_width as usize * target_height as usize)];
    
    let (mean_r, mean_g, mean_b) = NormStats::Yolo.mean();
    let (std_r, std_g, std_b) = NormStats::Yolo.std();

    for y in 0..target_height {
        for x in 0..target_width {
            let idx = ((y * target_width + x) * 4) as usize;
            if idx + 2 < image.data.len() {
                let r = image.data[idx] as f32;
                let g = image.data[idx + 1] as f32;
                let b = image.data[idx + 2] as f32;

                // HWC -> CHW and normalize
                let ch_idx = y as usize * target_width as usize + x as usize;
                input[ch_idx] = (b - mean_b) / std_b;
                input[target_width as usize * target_height as usize + ch_idx] = (g - mean_g) / std_g;
                input[2 * target_width as usize * target_height as usize + ch_idx] = (r - mean_r) / std_r;
            }
        }
    }

    (input, letterbox)
}

/// Preprocess for SSD model
pub fn preprocess_ssd(image: &crate::cv::image::Image) -> Vec<f32> {
    let (width, height) = (image.width as usize, image.height as usize);
    let mut input = vec![0.0f32; 3 * height * width];

    let (mean_r, mean_g, mean_b) = NormStats::Coco.mean();
    let (std_r, std_g, std_b) = NormStats::Coco.std();

    for y in 0..height {
        for x in 0..width {
            let idx = (y * width + x) * 4;
            if idx + 2 < image.data.len() {
                let r = image.data[idx] as f32;
                let g = image.data[idx + 1] as f32;
                let b = image.data[idx + 2] as f32;

                // RGB -> BGR (common for SSD models)
                let ch_idx = y * width + x;
                input[ch_idx] = (b - mean_b) / std_b;
                input[height * width + ch_idx] = (g - mean_g) / std_g;
                input[2 * height * width + ch_idx] = (r - mean_r) / std_r;
            }
        }
    }

    input
}

/// ============================================================================
/// Postprocessing Pipeline
/// ============================================================================

/// Postprocess YOLO outputs to detections
pub fn postprocess_yolo(
    outputs: &[f32],
    class_names: &[String],
    orig_width: u32,
    orig_height: u32,
    conf_threshold: f32,
    iou_threshold: f32,
    max_detections: usize,
    agnostic_nms: bool,
) -> DetectionResult {
    let mut detections = Vec::new();

    // Parse YOLO output format
    // Format varies by model, but typically: [batch, (4+1+num_classes)*num_anchors, num_predictions]
    // For YOLOv8: [1, 84, 8400] where 84 = 4 (bbox) + 80 (classes)

    let num_classes = class_names.len();
    let num_anchors = outputs.len() / (4 + num_classes);

    for anchor_idx in 0..num_anchors.min(8400) {
        // Extract bbox coordinates
        let bx_idx = anchor_idx * (4 + num_classes);
        let by_idx = bx_idx + 1;
        let bw_idx = bx_idx + 2;
        let bh_idx = bx_idx + 3;

        if bx_idx >= outputs.len() || by_idx >= outputs.len() || 
           bw_idx >= outputs.len() || bh_idx >= outputs.len() {
            continue;
        }

        let bx = outputs[bx_idx];
        let by = outputs[by_idx];
        let bw = outputs[bw_idx];
        let bh = outputs[bh_idx];

        // Find class with highest probability
        let mut max_conf = conf_threshold;
        let mut class_id = -1;

        for c in 0..num_classes {
            let score_idx = anchor_idx * (4 + num_classes) + 4 + c;
            if score_idx < outputs.len() {
                let conf = outputs[score_idx];
                if conf > max_conf {
                    max_conf = conf;
                    class_id = c as i32;
                }
            }
        }

        if class_id >= 0 && max_conf >= conf_threshold {
            let class_name = class_names.get(class_id as usize)
                .cloned()
                .unwrap_or_else(|| format!("class_{}", class_id));

            let bbox = BoundingBox::from_cxcywh(bx, by, bw, bh);

            detections.push(Detection::new(
                class_id,
                &class_name,
                max_conf,
                bbox,
            ));
        }
    }

    // Apply NMS
    let mut result = DetectionResult::new(orig_width, orig_height);
    result.detections = detections;

    if agnostic_nms {
        let boxes: Vec<_> = result.detections.iter().map(|d| d.bbox.clone()).collect();
        let scores: Vec<_> = result.detections.iter().map(|d| d.confidence).collect();
        let keep = nms(&boxes, &scores, iou_threshold);
        result.detections = keep.iter().map(|&i| result.detections[i].clone()).collect();
    } else {
        result = result.nms(iou_threshold);
    }

    // Limit number of detections
    if result.detections.len() > max_detections {
        result.sort_by_confidence();
        result.detections.truncate(max_detections);
    }

    result
}

/// Scale detections back to original image size
pub fn scale_detections(detections: &mut [Detection], letterbox: &LetterboxInfo) {
    for det in detections.iter_mut() {
        det.bbox = letterbox.scale_bbox(&det.bbox);
        
        // Also scale landmarks if present
        if let Some(ref mut landmarks) = det.landmarks {
            for (x, y) in landmarks.iter_mut() {
                *x = (*x - letterbox.pad_x) / letterbox.scale;
                *y = (*y - letterbox.pad_y) / letterbox.scale;
            }
        }
    }
}

/// ============================================================================
/// Object Detector Trait and Implementation
/// ============================================================================

/// Detection model type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionModel {
    YoloV8,
    YoloV5,
    Ssd,
    FasterRcnn,
    Custom,
}

/// Detection network configuration
#[derive(Debug, Clone)]
pub struct DetectionConfig {
    pub model_type: DetectionModel,
    pub model_path: String,
    pub config_path: Option<String>,
    pub input_width: u32,
    pub input_height: u32,
    pub confidence_threshold: f32,
    pub nms_threshold: f32,
    pub class_labels: HashMap<i32, String>,
    pub mean: Option<(f32, f32, f32)>,
    pub std: Option<(f32, f32, f32)>,
}

impl Default for DetectionConfig {
    fn default() -> Self {
        Self {
            model_type: DetectionModel::YoloV8,
            model_path: String::new(),
            config_path: None,
            input_width: 640,
            input_height: 640,
            confidence_threshold: 0.5,
            nms_threshold: 0.45,
            class_labels: Self::coco_labels(),
            mean: Some((0.0, 0.0, 0.0)),
            std: Some((255.0, 255.0, 255.0)),
        }
    }
}

impl DetectionConfig {
    pub fn coco_labels() -> HashMap<i32, String> {
        let names = YoloModel::coco_class_names();
        names.into_iter().enumerate()
            .map(|(i, s)| (i as i32, s))
            .collect()
    }
}

/// Object detector using DNN
pub struct ObjectDetector {
    config: DetectionConfig,
    yolo_model: Option<YoloModel>,
    ssd_detector: Option<SsdDetector>,
    is_loaded: bool,
}

impl ObjectDetector {
    pub fn new(config: DetectionConfig) -> Self {
        Self {
            config,
            yolo_model: None,
            ssd_detector: None,
            is_loaded: false,
        }
    }

    pub fn from_model(model_type: DetectionModel, model_path: &str) -> Result<Self, DetectionError> {
        let mut config = DetectionConfig::default();
        config.model_type = model_type;
        config.model_path = model_path.to_string();

        let mut detector = Self {
            config,
            yolo_model: None,
            ssd_detector: None,
            is_loaded: true,
        };
        
        detector.load()?;
        Ok(detector)
    }

    pub fn load(&mut self) -> Result<(), DetectionError> {
        match self.config.model_type {
            DetectionModel::YoloV8 | DetectionModel::YoloV5 => {
                let mut yolo = YoloModel::new()
                    .with_confidence_threshold(self.config.confidence_threshold)
                    .with_iou_threshold(self.config.nms_threshold)
                    .with_input_size(self.config.input_width, self.config.input_height);
                yolo.load_from_onnx(&self.config.model_path)?;
                self.yolo_model = Some(yolo);
            }
            DetectionModel::Ssd => {
                let mut ssd = SsdDetector::new();
                ssd.load(&self.config.model_path)?;
                self.ssd_detector = Some(ssd);
            }
            _ => {
                return Err(DetectionError::UnsupportedModel(
                    format!("Model type {:?}", self.config.model_type)
                ));
            }
        }

        self.is_loaded = true;
        Ok(())
    }

    pub fn is_loaded(&self) -> bool {
        self.is_loaded
    }

    pub fn detect(&self, image: &crate::cv::image::Image) -> Result<DetectionResult, DetectionError> {
        if !self.is_loaded {
            return Err(DetectionError::ModelNotLoaded);
        }

        if let Some(ref yolo) = self.yolo_model {
            yolo.detect(image)
        } else if let Some(ref ssd) = self.ssd_detector {
            ssd.detect(image)
        } else {
            Err(DetectionError::ModelNotLoaded)
        }
    }

    pub fn detect_batch(&self, images: &[crate::cv::image::Image]) -> Vec<Result<DetectionResult, DetectionError>> {
        images.iter().map(|img| self.detect(img)).collect()
    }

    pub fn get_class_name(&self, class_id: i32) -> String {
        self.config.class_labels
            .get(&class_id)
            .cloned()
            .unwrap_or_else(|| format!("class_{}", class_id))
    }

    pub fn set_confidence_threshold(&mut self, threshold: f32) {
        self.config.confidence_threshold = threshold;
        if let Some(ref mut yolo) = self.yolo_model {
            *yolo = YoloModel::new()
                .with_confidence_threshold(threshold)
                .with_iou_threshold(self.config.nms_threshold);
        }
    }

    pub fn set_nms_threshold(&mut self, threshold: f32) {
        self.config.nms_threshold = threshold;
    }
}

impl Default for ObjectDetector {
    fn default() -> Self {
        Self {
            config: DetectionConfig::default(),
            yolo_model: None,
            ssd_detector: None,
            is_loaded: false,
        }
    }
}

/// Detection errors
#[derive(Debug)]
pub enum DetectionError {
    ModelNotFound,
    ModelNotLoaded,
    InferenceError(String),
    InvalidInput(String),
    UnsupportedModel(String),
    IoError(String),
}

impl std::fmt::Display for DetectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ModelNotFound => write!(f, "Model file not found"),
            Self::ModelNotLoaded => write!(f, "Model not loaded"),
            Self::InferenceError(msg) => write!(f, "Inference error: {}", msg),
            Self::InvalidInput(msg) => write!(f, "Invalid input: {}", msg),
            Self::UnsupportedModel(msg) => write!(f, "Unsupported model: {}", msg),
            Self::IoError(msg) => write!(f, "IO error: {}", msg),
        }
    }
}

impl std::error::Error for DetectionError {}

/// ============================================================================
/// Visualization
/// ============================================================================

/// Draw detection results on an image
pub fn draw_detections(
    image: &mut crate::cv::image::Image,
    result: &DetectionResult,
    draw_labels: bool,
    draw_confidence: bool,
    draw_masks: bool,
    thickness: u32,
) {
    use crate::cv::image::{Point, Scalar};

    for detection in &result.detections {
        if detection.confidence < 0.1 {
            continue;
        }

        let color = ClassLabel::get_color_for_class(detection.class_id);
        let scalar = Scalar::from_rgb(color.0, color.1, color.2);

        // Draw bounding box
        let p1 = Point::new(detection.bbox.x as f64, detection.bbox.y as f64);
        let p2 = Point::new(detection.bbox.x2() as f64, detection.bbox.y2() as f64);
        image.draw_rect(p1, p2, scalar, thickness as i32);

        // Draw mask if available and requested
        if draw_masks {
            if let Some(ref mask) = detection.mask {
                draw_mask(image, &detection.bbox, mask, color);
            }
        }

        // Draw landmarks if available (for face detection)
        if let Some(ref landmarks) = detection.landmarks {
            for &(x, y) in landmarks {
                let pt = Point::new(x as f64, y as f64);
                image.draw_circle(pt, 2, scalar, -1);
            }
        }

        // Draw label
        let label = if draw_confidence {
            format!("{} {:.1}%", detection.class_name, detection.confidence * 100.0)
        } else {
            detection.class_name.clone()
        };

        if draw_labels && !label.is_empty() {
            // Draw label background
            let text_size = estimate_text_size(&label);
            let bg_p1 = Point::new(detection.bbox.x as f64, (detection.bbox.y as f64 - text_size.1 - 4.0).max(0.0));
            let bg_p2 = Point::new(
                (detection.bbox.x + text_size.0 + 4.0) as f64,
                detection.bbox.y as f64,
            );
            let bg_color = Scalar::from_rgb(color.0 / 2, color.1 / 2, color.2 / 2);
            image.draw_rect(bg_p1, bg_p2, bg_color, -1);
            
            // Draw label text
            let text_pt = Point::new(detection.bbox.x as f64 + 2.0, (detection.bbox.y as f64 - 2.0).max(text_size.1));
            image.draw_text(&label, text_pt, crate::cv::image::Font::HersheySimplex, 0.5, scalar);
        }
    }
}

/// Draw segmentation mask on image
fn draw_mask(image: &mut crate::cv::image::Image, bbox: &BoundingBox, mask: &[u8], color: (u8, u8, u8)) {
    let (bw, bh) = (bbox.width as u32, bbox.height as u32);
    if mask.len() != (bw * bh) as usize {
        return;
    }

    for y in 0..bh.min(image.height - bbox.y as u32) {
        for x in 0..bw.min(image.width - bbox.x as u32) {
            let mask_idx = (y * bw + x) as usize;
            if mask_idx < mask.len() && mask[mask_idx] > 128 {
                let px = (bbox.x as u32 + x) as usize;
                let py = (bbox.y as u32 + y) as usize;
                
                if px < image.width as usize && py < image.height as usize {
                    let idx = (py * image.width as usize + px) * 4;
                    // Blend mask color
                    let alpha = 0.4f32;
                    if idx + 2 < image.data.len() {
                        image.data[idx] = ((1.0 - alpha) * image.data[idx] as f32 + alpha * color.0 as f32) as u8;
                        image.data[idx + 1] = ((1.0 - alpha) * image.data[idx + 1] as f32 + alpha * color.1 as f32) as u8;
                        image.data[idx + 2] = ((1.0 - alpha) * image.data[idx + 2] as f32 + alpha * color.2 as f32) as u8;
                    }
                }
            }
        }
    }
}

/// Estimate text bounding box size
fn estimate_text_size(text: &str) -> (f32, f32) {
    let char_width = 8.0;
    let char_height = 16.0;
    let width = text.len() as f32 * char_width;
    (width, char_height)
}

/// ============================================================================
/// Face Detection
/// ============================================================================

/// Face detection model configuration
#[derive(Debug, Clone)]
pub struct FaceDetectionConfig {
    pub min_face_size: u32,
    pub max_face_size: u32,
    pub scale_factor: f32,
    pub min_neighbors: i32,
    pub confidence_threshold: f32,
}

impl Default for FaceDetectionConfig {
    fn default() -> Self {
        Self {
            min_face_size: 30,
            max_face_size: 300,
            scale_factor: 1.1,
            min_neighbors: 3,
            confidence_threshold: 0.5,
        }
    }
}

/// Face detection result
#[derive(Debug, Clone)]
pub struct FaceDetection {
    pub bbox: BoundingBox,
    pub confidence: f32,
    pub landmarks: Vec<(f32, f32)>,
    pub landmarks_confidence: Vec<f32>,
}

impl FaceDetection {
    pub fn new(bbox: BoundingBox, confidence: f32) -> Self {
        Self {
            bbox,
            confidence,
            landmarks: Vec::new(),
            landmarks_confidence: Vec::new(),
        }
    }

    pub fn with_landmarks(mut self, landmarks: Vec<(f32, f32)>, scores: Vec<f32>) -> Self {
        self.landmarks = landmarks;
        self.landmarks_confidence = scores;
        self
    }
}

/// Simple face detector using sliding window approach
pub struct FaceDetector {
    config: FaceDetectionConfig,
}

impl FaceDetector {
    pub fn new() -> Self {
        Self {
            config: FaceDetectionConfig::default(),
        }
    }

    pub fn with_config(mut self, config: FaceDetectionConfig) -> Self {
        self.config = config;
        self
    }

    /// Simple face detection (placeholder for cascade/MTCNN/RetinaFace)
    pub fn detect(&self, image: &crate::cv::image::Image) -> Vec<FaceDetection> {
        let mut faces = Vec::new();
        
        // This is a simplified implementation
        // Real implementations would use:
        // - Haar cascades
        // - MTCNN (Multi-task Cascaded CNN)
        // - RetinaFace
        // - YOLO-face
        
        // Convert to grayscale for detection
        let gray = image.grayscale();
        
        // Multi-scale detection
        let mut scale = 1.0f32;
        let min_size = self.config.min_face_size as f32;
        let max_size = (self.config.max_face_size as f32).min(image.width as f32).min(image.height as f32);

        while min_size * scale <= max_size {
            let window_size = (min_size * scale) as u32;
            
            // Slide window across image
            let step_x = (window_size as f32 * 0.8) as u32;
            let step_y = (window_size as f32 * 0.8) as u32;

            for y in (0..(image.height - window_size)).step_by(step_y as usize) {
                for x in (0..(image.width - window_size)).step_by(step_x as usize) {
                    // Extract and classify window
                    let score = self.classify_face_window(&gray, x, y, window_size);
                    
                    if score > self.config.confidence_threshold {
                        faces.push(FaceDetection::new(
                            BoundingBox::new(x as f32, y as f32, window_size as f32, window_size as f32),
                            score,
                        ));
                    }
                }
            }
            
            scale *= self.config.scale_factor;
        }

        // Apply NMS to remove overlapping detections
        let boxes: Vec<_> = faces.iter().map(|f| f.bbox.clone()).collect();
        let scores: Vec<_> = faces.iter().map(|f| f.confidence).collect();
        let keep = nms(&boxes, &scores, 0.5);
        
        keep.iter().map(|&i| faces[i].clone()).collect()
    }

    /// Classify if a window contains a face
    fn classify_face_window(&self, _gray: &crate::cv::image::Image, _x: u32, _y: u32, _size: u32) -> f32 {
        // Simplified face-like feature detection
        // Real implementation would use proper classifiers
        0.0
    }
}

impl Default for FaceDetector {
    fn default() -> Self {
        Self::new()
    }
}

/// ============================================================================
/// Video Detection
/// ============================================================================

/// Video detection configuration
#[derive(Debug, Clone)]
pub struct VideoDetectionConfig {
    pub batch_size: usize,
    pub skip_frames: usize,
    pub conf_threshold: f32,
    pub iou_threshold: f32,
    pub save_video: bool,
    pub output_path: Option<String>,
}

impl Default for VideoDetectionConfig {
    fn default() -> Self {
        Self {
            batch_size: 1,
            skip_frames: 0,
            conf_threshold: 0.25,
            iou_threshold: 0.45,
            save_video: false,
            output_path: None,
        }
    }
}

/// Video detection result
#[derive(Debug, Clone)]
pub struct VideoDetectionResult {
    pub frame_results: Vec<FrameDetection>,
    pub total_frames: usize,
    pub fps: f32,
}

#[derive(Debug, Clone)]
pub struct FrameDetection {
    pub frame_id: usize,
    pub timestamp_ms: u64,
    pub detections: Vec<Detection>,
}

/// Process video with object detection
pub fn detect_video<F>(
    video_path: &str,
    model: &dyn Fn(&crate::cv::image::Image) -> Result<DetectionResult, DetectionError>,
    config: VideoDetectionConfig,
    progress_callback: F,
) -> Result<VideoDetectionResult, DetectionError>
where
    F: Fn(usize, usize) + Clone,
{
    // In full implementation, this would:
    // - Open video file or stream
    // - Read frames
    // - Process with model
    // - Optionally save output video
    // - Return aggregated results
    
    let frame_results = Vec::new();
    
    Ok(VideoDetectionResult {
        frame_results,
        total_frames: 0,
        fps: 0.0,
    })
}

/// Batch detection for efficiency
pub fn batch_detect(
    images: &[crate::cv::image::Image],
    detector: &ObjectDetector,
) -> Vec<DetectionResult> {
    let mut results = Vec::with_capacity(images.len());
    
    for image in images {
        match detector.detect(image) {
            Ok(result) => results.push(result),
            Err(_) => results.push(DetectionResult::new(image.width, image.height)),
        }
    }
    
    results
}

/// ============================================================================
/// Segmentation Support
/// ============================================================================

/// Segmentation mask result
#[derive(Debug, Clone)]
pub struct SegmentationResult {
    pub detections: Vec<SegmentedObject>,
    pub proto_mask: Option<Vec<f32>>,
}

#[derive(Debug, Clone)]
pub struct SegmentedObject {
    pub detection: Detection,
    pub mask: Vec<u8>,
    pub mask_size: (u32, u32),
}

/// Decode YOLACT-style masks
pub fn decode_yolact_mask(
    proto_mask: &[f32],
    mask_coeff: &[f32],
    bbox: &BoundingBox,
) -> Vec<u8> {
    let width = bbox.width as usize;
    let height = bbox.height as usize;
    let mut mask = vec![0u8; width * height];

    // Simplified mask decoding
    // Real implementation: mask = sigmoid(sum(mask_coeff[i] * proto_mask[i]))
    for i in 0..mask.len().min(proto_mask.len() / width) {
        let proto_idx = i * width;
        for j in 0..width.min(proto_mask.len().saturating_sub(proto_idx)) {
            let idx = proto_idx + j;
            if idx < proto_mask.len() {
                let val = proto_mask[idx] * mask_coeff.get(i).copied().unwrap_or(0.0);
                if val > 0.0 {
                    mask[j] = 255;
                }
            }
        }
    }

    mask
}

/// Load segmentation model
pub fn load_segmentation_model(path: &str) -> Result<(), DetectionError> {
    if !Path::new(path).exists() {
        return Err(DetectionError::ModelNotFound);
    }
    Ok(())
}

/// ============================================================================
/// OCR Support (Text Detection & Recognition)
/// ============================================================================

/// Text detection result
#[derive(Debug, Clone)]
pub struct TextDetection {
    pub bbox: BoundingBox,
    pub confidence: f32,
    pub text: Option<String>,
    pub text_confidence: Option<f32>,
}

impl TextDetection {
    pub fn with_text(mut self, text: String, confidence: f32) -> Self {
        self.text = Some(text);
        self.text_confidence = Some(confidence);
        self
    }
}

/// CRAFT-style text detection model
pub struct TextDetector {
    link_threshold: f32,
    text_threshold: f32,
}

impl TextDetector {
    pub fn new() -> Self {
        Self {
            link_threshold: 0.5,
            text_threshold: 0.7,
        }
    }

    /// Detect text regions using simplified approach
    pub fn detect(&self, image: &crate::cv::image::Image) -> Vec<TextDetection> {
        let mut detections = Vec::new();
        
        // Simplified text detection
        // Real implementation would use CRAFT, DB, or similar models
        
        detections
    }

    /// Load CRAFT model
    pub fn load_model(&mut self, path: &str) -> Result<(), DetectionError> {
        if !Path::new(path).exists() {
            return Err(DetectionError::ModelNotFound);
        }
        Ok(())
    }
}

impl Default for TextDetector {
    fn default() -> Self {
        Self::new()
    }
}

/// CRNN-based text recognition
pub struct TextRecognizer {
    vocab: Vec<char>,
    beam_width: usize,
}

impl TextRecognizer {
    pub fn new() -> Self {
        // Standard alphanumeric vocabulary
        let vocab: Vec<char> = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ".chars().collect();
        Self {
            vocab,
            beam_width: 5,
        }
    }

    /// Recognize text from cropped image
    pub fn recognize(&self, image: &crate::cv::image::Image) -> Result<String, DetectionError> {
        // Placeholder for CRNN inference
        // Real implementation would:
        // - Preprocess image (resize to fixed height, maintain aspect ratio)
        // - Run CNN feature extraction
        // - Run bidirectional LSTM sequence modeling
        // - Run CTC decoder for character sequence
        
        Ok(String::new())
    }
}

impl Default for TextRecognizer {
    fn default() -> Self {
        Self::new()
    }
}

/// EasyOCR-style combined detection and recognition
pub struct EasyOcrReader {
    languages: Vec<String>,
    gpu: bool,
}

impl EasyOcrReader {
    pub fn new(languages: Vec<&str>) -> Self {
        Self {
            languages: languages.iter().map(|s| s.to_string()).collect(),
            gpu: true,
        }
    }

    pub fn with_gpu(mut self, enabled: bool) -> Self {
        self.gpu = enabled;
        self
    }

    /// Read text from image
    pub fn readtext(&self, image: &crate::cv::image::Image) -> Vec<TextDetection> {
        let mut results = Vec::new();
        
        // Simplified: just detect text regions
        // Real implementation would use EasyOCR C++ bindings or ONNX runtime
        
        results
    }
}

/// ============================================================================
/// Annotation Utilities
/// ============================================================================

/// Parse YOLO format annotations
pub fn parse_yolo_annotation(line: &str, image_width: u32, image_height: u32) -> Option<BoundingBox> {
    let parts: Vec<&str> = line.trim().split_whitespace().collect();
    if parts.len() < 5 {
        return None;
    }

    let _class_id: i32 = parts[0].parse().ok()?;
    let cx: f32 = parts[1].parse().ok()?;
    let cy: f32 = parts[2].parse().ok()?;
    let w: f32 = parts[3].parse().ok()?;
    let h: f32 = parts[4].parse().ok()?;

    let x = (cx - w / 2.0) * image_width as f32;
    let y = (cy - h / 2.0) * image_height as f32;
    let width = w * image_width as f32;
    let height = h * image_height as f32;

    Some(BoundingBox::new(x, y, width, height))
}

/// Format bounding box as YOLO string
pub fn format_yolo_annotation(bbox: &BoundingBox, class_id: i32, image_width: u32, image_height: u32) -> String {
    let cx = (bbox.x + bbox.width / 2.0) / image_width as f32;
    let cy = (bbox.y + bbox.height / 2.0) / image_height as f32;
    let w = bbox.width / image_width as f32;
    let h = bbox.height / image_height as f32;
    
    format!("{} {:.6} {:.6} {:.6} {:.6}", class_id, cx, cy, w, h)
}

/// Parse COCO format annotations (from JSON)
pub fn parse_coco_bbox(bbox: &[f32]) -> Option<BoundingBox> {
    if bbox.len() < 4 {
        return None;
    }
    Some(BoundingBox::new(bbox[0], bbox[1], bbox[2], bbox[3]))
}

/// Format bounding box as COCO JSON
pub fn format_coco_annotation(bbox: &BoundingBox, category_id: i32, score: f32, image_id: usize, ann_id: usize) -> String {
    format!(
        r#"{{"id":{},"image_id":{},"category_id":{},"bbox":[{},{},{},{}],"score":{}}}"#,
        ann_id, image_id, category_id,
        bbox.x, bbox.y, bbox.width, bbox.height,
        score
    )
}

/// Calculate mean Average Precision (mAP)
pub fn calculate_map(
    predictions: &[DetectionResult],
    ground_truths: &[DetectionResult],
    iou_thresholds: &[f32],
) -> HashMap<String, f32> {
    let mut results = HashMap::new();
    
    for &iou_thresh in iou_thresholds {
        let ap = calculate_ap_at_iou(predictions, ground_truths, iou_thresh);
        results.insert(format!("AP@IoU{:.2}", iou_thresh), ap);
    }
    
    // Calculate mAP (mean of all APs)
    if !results.is_empty() {
        let mAP: f32 = results.values().sum::<f32>() / results.len() as f32;
        results.insert("mAP".to_string(), mAP);
    }
    
    results
}

fn calculate_ap_at_iou(
    _predictions: &[DetectionResult],
    _ground_truths: &[DetectionResult],
    _iou_threshold: f32,
) -> f32 {
    // Simplified AP calculation
    // Real implementation would compute precision-recall curves
    0.0
}

/// ============================================================================
/// Model Zoo / Pretrained Model Downloads
/// ============================================================================

/// Available pretrained models
#[derive(Debug, Clone)]
pub enum PretrainedModel {
    YoloV8N,
    YoloV8S,
    YoloV8M,
    YoloV8L,
    YoloV8X,
    YoloV11N,
    YoloV11S,
    YoloV11M,
    RetinaFace,
    Mtcnn,
}

impl PretrainedModel {
    /// Get model URL (placeholder - real URLs would be from Ultralytics, etc.)
    pub fn url(&self) -> Option<&'static str> {
        match self {
            Self::YoloV8N => Some("https://github.com/ultralytics/assets/releases/download/v8.2.0/yolov8n.onnx"),
            Self::YoloV8S => Some("https://github.com/ultralytics/assets/releases/releases/download/v8.2.0/yolov8s.onnx"),
            Self::YoloV8M => Some("https://github.com/ultralytics/assets/releases/releases/download/v8.2.0/yolov8m.onnx"),
            Self::YoloV8L => Some("https://github.com/ultralytics/assets/releases/releases/download/v8.2.0/yolov8l.onnx"),
            Self::YoloV8X => Some("https://github.com/ultralytics/assets/releases/releases/download/v8.2.0/yolov8x.onnx"),
            Self::YoloV11N => Some("https://github.com/ultralytics/assets/releases/download/v11.0.0/yolo11n.onnx"),
            Self::YoloV11S => Some("https://github.com/ultralytics/assets/releases/releases/download/v11.0.0/yolo11s.onnx"),
            Self::YoloV11M => Some("https://github.com/ultralytics/assets/releases/download/v11.0.0/yolo11m.onnx"),
            Self::RetinaFace => None, // Would need actual URL
            Self::Mtcnn => None,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::YoloV8N => "YOLOv8 Nano",
            Self::YoloV8S => "YOLOv8 Small",
            Self::YoloV8M => "YOLOv8 Medium",
            Self::YoloV8L => "YOLOv8 Large",
            Self::YoloV8X => "YOLOv8 Extra-Large",
            Self::YoloV11N => "YOLOv11 Nano",
            Self::YoloV11S => "YOLOv11 Small",
            Self::YoloV11M => "YOLOv11 Medium",
            Self::RetinaFace => "RetinaFace",
            Self::Mtcnn => "MTCNN",
        }
    }
}

/// Download pretrained model
pub fn download_pretrained_model(model: PretrainedModel, save_path: &str) -> Result<String, DetectionError> {
    let url = model.url()
        .ok_or_else(|| DetectionError::UnsupportedModel("No URL available".to_string()))?;

    // In full implementation, download from URL to save_path
    // For now, return the URL
    println!("Would download {} from: {}", model.name(), url);
    
    Ok(url.to_string())
}

/// ============================================================================
/// Tests
/// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_bounding_box_iou() {
        let box1 = BoundingBox::new(0.0, 0.0, 10.0, 10.0);
        let box2 = BoundingBox::new(5.0, 5.0, 10.0, 10.0);
        let iou = box1.iou(&box2);
        assert!(iou > 0.0 && iou <= 1.0);
    }

    #[test]
    fn test_bbox_conversions() {
        let (x, y, w, h) = (10.0, 20.0, 50.0, 60.0);
        let box = BoundingBox::new(x, y, w, h);
        
        let (x1, y1, x2, y2) = box.to_xyxy();
        assert_eq!((x, y, x + w, y + h), (x1, y1, x2, y2));
    }

    #[test]
    fn test_nms_basic() {
        let boxes = vec![
            BoundingBox::new(0.0, 0.0, 10.0, 10.0),
            BoundingBox::new(1.0, 1.0, 10.0, 10.0),
            BoundingBox::new(100.0, 100.0, 10.0, 10.0),
        ];
        let scores = vec![0.9, 0.8, 0.7];
        
        let keep = nms(&boxes, &scores, 0.5);
        assert!(keep.len() <= 3);
        assert!(keep.len() >= 1); // Should keep at least one
    }

    #[test]
    fn test_nms_per_class() {
        let boxes = vec![
            BoundingBox::new(0.0, 0.0, 10.0, 10.0),
            BoundingBox::new(1.0, 1.0, 10.0, 10.0),
            BoundingBox::new(100.0, 100.0, 10.0, 10.0),
        ];
        let scores = vec![0.9, 0.8, 0.7];
        let class_ids = vec![0, 0, 1]; // Two different classes
        
        let keep = nms_per_class(&boxes, &scores, &class_ids, 0.5);
        assert_eq!(keep.len(), 3); // Should keep all since different classes
    }

    #[test]
    fn test_detection_result_nms() {
        let mut result = DetectionResult::new(640, 480);
        result.detections.push(Detection::new(
            0, "person", 0.9,
            BoundingBox::new(10.0, 10.0, 50.0, 100.0),
        ));
        result.detections.push(Detection::new(
            0, "person", 0.8,
            BoundingBox::new(15.0, 15.0, 50.0, 100.0),
        ));
        
        let filtered = result.nms(0.5);
        assert!(filtered.len() <= result.len());
    }

    #[test]
    fn test_yolo_annotation_parsing() {
        let line = "0 0.5 0.5 0.2 0.3";
        let bbox = parse_yolo_annotation(line, 100, 100).unwrap();
        assert!((bbox.x - 40.0).abs() < 0.01);
        assert!((bbox.y - 35.0).abs() < 0.01);
    }

    #[test]
    fn test_class_label_colors() {
        let label1 = ClassLabel::new(0, "person");
        let label2 = ClassLabel::new(0, "person");
        assert_eq!(label1.color, label2.color); // Same class should have same color
        
        let label3 = ClassLabel::new(1, "bicycle");
        assert_ne!(label1.color, label3.color); // Different classes should have different colors
    }

    #[test]
    fn test_bbox_clip() {
        let box = BoundingBox::new(900.0, 900.0, 100.0, 100.0);
        let clipped = box.clip(1000.0, 1000.0);
        assert!(clipped.x <= 1000.0);
        assert!(clipped.y <= 1000.0);
    }

    #[test]
    fn test_bbox_scale() {
        let box = BoundingBox::new(10.0, 20.0, 30.0, 40.0);
        let scaled = box.scale(2.0, 0.5);
        assert_eq!(scaled.x, 20.0);
        assert_eq!(scaled.y, 10.0);
        assert_eq!(scaled.width, 60.0);
        assert_eq!(scaled.height, 20.0);
    }
}
