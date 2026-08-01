// src/data/mod.rs
//! Data Science Module for WClang
//! 
//! Provides comprehensive data science functionality:
//! - DataFrame for tabular data manipulation
//! - Statistics and probability distributions
//! - Visualization (2D/3D plots)
//! - Signal processing (FFT, filters)

pub mod dataframe;
pub mod statistics;
pub mod visualization;
pub mod signal;

pub use dataframe::*;
pub use statistics::*;
pub use visualization::*;
pub use signal::*;
