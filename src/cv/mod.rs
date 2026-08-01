// Computer Vision module - image processing, video, detection
// Phase 5: Computer Vision

pub mod image;
pub mod feature_detection;

// Re-export commonly used types
pub use image::{
    ImageBuffer, Point, Rect, Size, Scalar, Kernel, Interpolation, BorderType,
    ColorSpace, LineType, Font, ImageInfo, Histogram,
};
pub use feature_detection::{
    KeyPoint, DMatch, Contour, Circle, Line, NormType,
    RetrievalMode, ApproxMethod, MatchMethod,
    HarrisDetector, FastDetector, OrbDescriptor, BriefDescriptor, SiftDescriptor,
    HoughLines, HoughLinesP, HoughCircles,
    DescriptorMatcher, HogDescriptor, LbpExtractor, CensureDetector,
    find_contours, connected_components, match_template,
    draw_keypoints, draw_circle, draw_line, draw_matches,
};
