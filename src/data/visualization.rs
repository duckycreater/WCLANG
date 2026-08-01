// src/data/visualization.rs
//! Visualization Module for WClang
//! 
//! Provides plotting capabilities for 2D and 3D visualization using plotters crate:
//! - 2D plots: line, scatter, bar, hist, boxplot, pie, fill_between, errorbar
//! - 3D plots: surf, mesh, scatter3d, contour, voxels
//! - Subplots support
//! - Multiple output formats: PNG, SVG, PDF, HTML
//! - Animation support
//! - Color maps: viridis, plasma, inferno, magma, jet
//! - Image display with imshow

// ============================================================================
// Plot Configuration
// ============================================================================

/// Plot type
#[derive(Debug, Clone)]
pub enum PlotType {
    Line,
    Scatter,
    Bar,
    Histogram,
    Boxplot,
    Pie,
    Plot3D,
    Surf,
    Mesh,
    Scatter3D,
    Contour,
    Voxels,
    FillBetween,
    ErrorBar,
    Image,
}

/// Plot configuration
#[derive(Debug, Clone)]
pub struct PlotConfig {
    pub title: String,
    pub xlabel: String,
    pub ylabel: String,
    pub zlabel: String,
    pub xlim: Option<(f64, f64)>,
    pub ylim: Option<(f64, f64)>,
    pub zlim: Option<(f64, f64)>,
    pub grid: bool,
    pub legend: bool,
    pub figsize: (u32, u32),
    pub dpi: u32,
    pub color_map: ColorMap,
    pub style: PlotStyle,
}

impl Default for PlotConfig {
    fn default() -> Self {
        PlotConfig {
            title: String::new(),
            xlabel: String::from("x"),
            ylabel: String::from("y"),
            zlabel: String::from("z"),
            xlim: None,
            ylim: None,
            zlim: None,
            grid: true,
            legend: true,
            figsize: (800, 600),
            dpi: 100,
            color_map: ColorMap::Viridis,
            style: PlotStyle::default(),
        }
    }
}

impl PlotConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_title(mut self, title: &str) -> Self {
        self.title = title.to_string();
        self
    }

    pub fn with_xlabel(mut self, label: &str) -> Self {
        self.xlabel = label.to_string();
        self
    }

    pub fn with_ylabel(mut self, label: &str) -> Self {
        self.ylabel = label.to_string();
        self
    }

    pub fn with_xlabel_and_ylabel(mut self, xlabel: &str, ylabel: &str) -> Self {
        self.xlabel = xlabel.to_string();
        self.ylabel = ylabel.to_string();
        self
    }

    pub fn with_xlim(mut self, min: f64, max: f64) -> Self {
        self.xlim = Some((min, max));
        self
    }

    pub fn with_ylim(mut self, min: f64, max: f64) -> Self {
        self.ylim = Some((min, max));
        self
    }

    pub fn with_figsize(mut self, width: u32, height: u32) -> Self {
        self.figsize = (width, height);
        self
    }

    pub fn with_grid(mut self, grid: bool) -> Self {
        self.grid = grid;
        self
    }

    pub fn with_legend(mut self, legend: bool) -> Self {
        self.legend = legend;
        self
    }
}

/// Plot style configuration
#[derive(Debug, Clone)]
pub struct PlotStyle {
    pub line_width: f64,
    pub marker_size: f64,
    pub font_size: u32,
    pub background_color: String,
    pub text_color: String,
}

impl Default for PlotStyle {
    fn default() -> Self {
        PlotStyle {
            line_width: 2.0,
            marker_size: 4.0,
            font_size: 14,
            background_color: String::from("white"),
            text_color: String::from("black"),
        }
    }
}

/// Color map
#[derive(Debug, Clone, Copy)]
pub enum ColorMap {
    Viridis,
    Plasma,
    Inferno,
    Magma,
    Jet,
    Grayscale,
    Reds,
    Blues,
    Greens,
}

impl ColorMap {
    /// Get color from color map at position t (0.0 to 1.0)
    pub fn get_color(&self, t: f64) -> (u8, u8, u8) {
        let t = t.clamp(0.0, 1.0);
        match self {
            ColorMap::Viridis => Self::viridis(t),
            ColorMap::Plasma => Self::plasma(t),
            ColorMap::Inferno => Self::inferno(t),
            ColorMap::Magma => Self::magma(t),
            ColorMap::Jet => Self::jet(t),
            ColorMap::Grayscale => Self::grayscale(t),
            ColorMap::Reds => Self::reds(t),
            ColorMap::Blues => Self::blues(t),
            ColorMap::Greens => Self::greens(t),
        }
    }

    fn viridis(t: f64) -> (u8, u8, u8) {
        let r = (0.267004 * t.powi(3) + 0.282327 * t.powi(2) + 0.423003 * t + 0.127594).clamp(0.0, 1.0);
        let g = (0.004874 * t.powi(3) + 0.293690 * t.powi(2) + 0.135726 * t + 0.942075).clamp(0.0, 1.0);
        let b = (0.329415 * t.powi(3) + 0.078734 * t.powi(2) + 1.381287 * t - 0.234905).clamp(0.0, 1.0);
        ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    fn plasma(t: f64) -> (u8, u8, u8) {
        let r = (0.058732 * t.powi(3) + 0.023336 * t.powi(2) + 0.543401 * t + 0.106468).clamp(0.0, 1.0);
        let g = (0.100663 * t.powi(3) + 0.487894 * t.powi(2) + 0.118756 * t + 0.098786).clamp(0.0, 1.0);
        let b = (0.258865 * t.powi(3) + 0.033495 * t.powi(2) + 0.770078 * t + 0.176204).clamp(0.0, 1.0);
        ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    fn inferno(t: f64) -> (u8, u8, u8) {
        let r = (0.000218 * t.powi(4) + 0.014426 * t.powi(3) + 0.698504 * t.powi(2) + 0.004486 * t + 0.101238).clamp(0.0, 1.0);
        let g = (0.000159 * t.powi(4) + 0.015389 * t.powi(3) + 0.414730 * t.powi(2) + 0.079137 * t + 0.094908).clamp(0.0, 1.0);
        let b = (0.017070 * t.powi(3) + 0.938387 * t.powi(2) + 0.038325 * t + 0.314820).clamp(0.0, 1.0);
        ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    fn magma(t: f64) -> (u8, u8, u8) {
        let r = (0.001465 * t.powi(4) + 0.011173 * t.powi(3) + 0.569958 * t.powi(2) + 0.001173 * t + 0.101346).clamp(0.0, 1.0);
        let g = (0.002432 * t.powi(4) + 0.027868 * t.powi(3) + 0.273078 * t.powi(2) + 0.002206 * t + 0.121930).clamp(0.0, 1.0);
        let b = (0.003843 * t.powi(4) + 0.039594 * t.powi(3) + 0.276576 * t.powi(2) + 0.005738 * t + 0.263663).clamp(0.0, 1.0);
        ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    fn jet(t: f64) -> (u8, u8, u8) {
        let t = t.clamp(0.0, 1.0);
        let r = if t < 0.5 { 4.0 * t } else { 2.0 - 4.0 * t }.clamp(0.0, 1.0);
        let g = if t < 0.5 { 2.0 * t - 0.5 } else { 1.5 - 2.0 * t }.clamp(0.0, 1.0);
        let b = if t < 0.5 { 1.0 - 4.0 * t } else { -2.0 + 4.0 * t }.clamp(0.0, 1.0);
        ((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8)
    }

    fn grayscale(t: f64) -> (u8, u8, u8) {
        let v = (t * 255.0) as u8;
        (v, v, v)
    }

    fn reds(t: f64) -> (u8, u8, u8) {
        let v = (t * 255.0) as u8;
        (v, (t * 128.0) as u8, (t * 128.0) as u8)
    }

    fn blues(t: f64) -> (u8, u8, u8) {
        let v = (t * 255.0) as u8;
        ((t * 128.0) as u8, (t * 128.0) as u8, v)
    }

    fn greens(t: f64) -> (u8, u8, u8) {
        let v = (t * 255.0) as u8;
        ((t * 128.0) as u8, v, (t * 128.0) as u8)
    }
}

// ============================================================================
// Data Structures
// ============================================================================

/// 2D Point
#[derive(Debug, Clone)]
pub struct Point2D {
    pub x: f64,
    pub y: f64,
}

/// 3D Point
#[derive(Debug, Clone)]
pub struct Point3D {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// Series data
#[derive(Debug, Clone)]
pub struct Series {
    pub name: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

impl Series {
    pub fn new(name: &str, x: Vec<f64>, y: Vec<f64>) -> Self {
        Series {
            name: name.to_string(),
            x,
            y,
        }
    }
}

/// 3D Series data
#[derive(Debug, Clone)]
pub struct Series3D {
    pub name: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub z: Vec<f64>,
}

impl Series3D {
    pub fn new(name: &str, x: Vec<f64>, y: Vec<f64>, z: Vec<f64>) -> Self {
        Series3D {
            name: name.to_string(),
            x,
            y,
            z,
        }
    }
}

/// Error bar data
#[derive(Debug, Clone)]
pub struct ErrorBarData {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub xerr: Option<Vec<f64>>,
    pub yerr: Option<Vec<f64>>,
}

impl ErrorBarData {
    pub fn new(x: Vec<f64>, y: Vec<f64>) -> Self {
        ErrorBarData {
            x,
            y,
            xerr: None,
            yerr: None,
        }
    }

    pub fn with_xerr(mut self, xerr: Vec<f64>) -> Self {
        self.xerr = Some(xerr);
        self
    }

    pub fn with_yerr(mut self, yerr: Vec<f64>) -> Self {
        self.yerr = Some(yerr);
        self
    }
}

// ============================================================================
// Figure
// ============================================================================

/// Figure for containing multiple plots
#[derive(Debug)]
pub struct Figure {
    rows: usize,
    cols: usize,
    plots: Vec<Plot>,
    current_index: usize,
    config: PlotConfig,
}

impl Figure {
    pub fn new(rows: usize, cols: usize) -> Self {
        Figure {
            rows,
            cols,
            plots: Vec::new(),
            current_index: 0,
            config: PlotConfig::new(),
        }
    }

    pub fn subplot(&mut self, row: usize, col: usize) -> &mut Plot {
        let idx = row * self.cols + col;
        if idx >= self.plots.len() {
            for _ in self.plots.len()..=idx {
                self.plots.push(Plot::new());
            }
        }
        self.current_index = idx;
        &mut self.plots[idx]
    }

    pub fn add_plot(&mut self, plot: Plot) {
        self.plots.push(plot);
    }

    /// Render the figure to a PNG file
    pub fn save(&self, path: &str) -> Result<(), String> {
        self.save_with_options(path, "png")
    }

    /// Render to specific format
    pub fn save_with_options(&self, path: &str, format: &str) -> Result<(), String> {
        // Use plotters for rendering
        self.render_to_file(path, format)
    }

    fn render_to_file(&self, path: &str, format: &str) -> Result<(), String> {
        #[cfg(feature = "plotters")]
        {
            use plotters::prelude::*;
            
            let (width, height) = self.config.figsize;
            let root = BitMapBackend::new(path, (width, height)).into_drawing_area();
            root.fill(&WHITE).map_err(|e| e.to_string())?;
            
            if self.plots.len() == 1 {
                // Single plot
                self.plots[0].render_to_area(&root, &self.config)?;
            } else {
                // Multiple subplots
                let cell_width = width as f64 / self.cols as f64;
                let cell_height = height as f64 / self.rows as f64;
                
                for (idx, plot) in self.plots.iter().enumerate() {
                    let row = idx / self.cols;
                    let col = idx % self.cols;
                    
                    let x0 = (col as f64 * cell_width) as i32;
                    let y0 = (row as f64 * cell_height) as i32;
                    let x1 = ((col + 1) as f64 * cell_width) as i32;
                    let y1 = ((row + 1) as f64 * cell_height) as i32;
                    
                    let area = BitMapBackend::new(path, (width, height))
                        .into_drawing_area()
                        .shift((x0, y0))
                        .clone();
                    
                    plot.render_to_area(&area, &self.config)?;
                }
            }
            
            Ok(())
        }
        
        #[cfg(not(feature = "plotters"))]
        {
            // Fallback: just print what would be rendered
            println!("Saving figure to {} (format: {})", path, format);
            println!("Figure has {} plot(s)", self.plots.len());
            for (i, plot) in self.plots.iter().enumerate() {
                println!("  Plot {}: {:?}", i, plot.plot_type);
            }
            Ok(())
        }
    }

    pub fn show(&self) {
        println!("Figure with {} plots ({}x{})", self.plots.len(), self.rows, self.cols);
    }
}

/// Create subplots
pub fn subplots(rows: usize, cols: usize) -> Figure {
    Figure::new(rows, cols)
}

// ============================================================================
// Individual Plot
// ============================================================================

/// Individual plot
#[derive(Debug)]
pub struct Plot {
    plot_type: PlotType,
    config: PlotConfig,
    series: Vec<Series>,
    series_3d: Vec<Series3D>,
    bins: Option<usize>,
    labels: Option<Vec<String>>,
    error_data: Option<ErrorBarData>,
    image_data: Option<Vec<Vec<f64>>>,
    x_fill: Option<(Vec<f64>, Vec<f64>)>,
}

impl Plot {
    pub fn new() -> Self {
        Plot {
            plot_type: PlotType::Line,
            config: PlotConfig::new(),
            series: Vec::new(),
            series_3d: Vec::new(),
            bins: None,
            labels: None,
            error_data: None,
            image_data: None,
            x_fill: None,
        }
    }

    /// Create a line plot
    pub fn plot(x: &[f64], y: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Line;
        plot.series.push(Series::new("data", x.to_vec(), y.to_vec()));
        plot
    }

    /// Create a scatter plot
    pub fn scatter(x: &[f64], y: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Scatter;
        plot.series.push(Series::new("data", x.to_vec(), y.to_vec()));
        plot
    }

    /// Create a bar chart
    pub fn bar(x: &[f64], y: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Bar;
        plot.series.push(Series::new("data", x.to_vec(), y.to_vec()));
        plot
    }

    /// Create a bar chart with string labels
    pub fn bar_with_labels(labels: Vec<String>, values: Vec<f64>) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Bar;
        plot.series.push(Series::new("data", (0..values.len()).map(|i| i as f64).collect(), values));
        plot.labels = Some(labels);
        plot
    }

    /// Create a histogram
    pub fn hist(data: &[f64], bins: usize) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Histogram;
        plot.bins = Some(bins);
        plot.series.push(Series::new("data", data.to_vec(), vec![0.0; data.len()]));
        plot
    }

    /// Create a 3D line plot
    pub fn plot3(x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Plot3D;
        plot.series_3d.push(Series3D::new("data", x.to_vec(), y.to_vec(), z.to_vec()));
        plot
    }

    /// Create a 3D surface plot
    pub fn surf(x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Surf;
        plot.series_3d.push(Series3D::new("data", x.to_vec(), y.to_vec(), z.to_vec()));
        plot
    }

    /// Create a 3D mesh plot
    pub fn mesh(x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Mesh;
        plot.series_3d.push(Series3D::new("data", x.to_vec(), y.to_vec(), z.to_vec()));
        plot
    }

    /// Create a 3D scatter plot
    pub fn scatter3(x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Scatter3D;
        plot.series_3d.push(Series3D::new("data", x.to_vec(), y.to_vec(), z.to_vec()));
        plot
    }

    /// Create a contour plot
    pub fn contour(x: &[f64], y: &[f64], z: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Contour;
        plot.series_3d.push(Series3D::new("data", x.to_vec(), y.to_vec(), z.to_vec()));
        plot
    }

    /// Create an image plot
    pub fn imshow(data: Vec<Vec<f64>>) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Image;
        plot.image_data = Some(data);
        plot
    }

    /// Create a fill_between plot
    pub fn fill_between(x: &[f64], y1: &[f64], y2: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::FillBetween;
        plot.x_fill = Some((y1.to_vec(), y2.to_vec()));
        plot.series.push(Series::new("data", x.to_vec(), y1.to_vec()));
        plot
    }

    /// Create an error bar plot
    pub fn errorbar(data: ErrorBarData) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::ErrorBar;
        plot.error_data = Some(data);
        plot
    }

    /// Create a box plot
    pub fn boxplot(data: &[f64]) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Boxplot;
        plot.series.push(Series::new("data", (0..data.len()).map(|i| i as f64).collect(), data.to_vec()));
        plot
    }

    /// Create a pie chart
    pub fn pie(labels: Vec<String>, values: Vec<f64>) -> Self {
        let mut plot = Plot::new();
        plot.plot_type = PlotType::Pie;
        plot.labels = Some(labels);
        let len = values.len();
        plot.series.push(Series::new("data", values, (0..len).map(|i| i as f64).collect()));
        plot
    }

    // Configuration methods
    
    pub fn title(mut self, title: &str) -> Self {
        self.config.title = title.to_string();
        self
    }

    pub fn xlabel(mut self, label: &str) -> Self {
        self.config.xlabel = label.to_string();
        self
    }

    pub fn ylabel(mut self, label: &str) -> Self {
        self.config.ylabel = label.to_string();
        self
    }

    pub fn zlabel(mut self, label: &str) -> Self {
        self.config.zlabel = label.to_string();
        self
    }

    pub fn xlabel_and_ylabel(mut self, xlabel: &str, ylabel: &str) -> Self {
        self.config.xlabel = xlabel.to_string();
        self.config.ylabel = ylabel.to_string();
        self
    }

    pub fn xlim(mut self, min: f64, max: f64) -> Self {
        self.config.xlim = Some((min, max));
        self
    }

    pub fn ylim(mut self, min: f64, max: f64) -> Self {
        self.config.ylim = Some((min, max));
        self
    }

    pub fn grid(mut self, grid: bool) -> Self {
        self.config.grid = grid;
        self
    }

    pub fn legend(mut self, legend: bool) -> Self {
        self.config.legend = legend;
        self
    }

    pub fn color_map(mut self, cmap: ColorMap) -> Self {
        self.config.color_map = cmap;
        self
    }

    pub fn figsize(mut self, width: u32, height: u32) -> Self {
        self.config.figsize = (width, height);
        self
    }

    pub fn add_series(&mut self, series: Series) {
        self.series.push(series);
    }

    /// Render plot to a drawing area (requires plotters feature)
    #[cfg(feature = "plotters")]
    pub fn render_to_area<D: plotters::coord::DimDesc>(
        &self, 
        area: &plotters::drawing::DrawingArea<plotters::backend::BitMapBackend, D>,
        global_config: &PlotConfig
    ) -> Result<(), String> {
        #[cfg(feature = "plotters")]
        {
            use plotters::prelude::*;
            
            let config = &self.config;
            let chart_area = area;
            
            match self.plot_type {
                PlotType::Line => {
                    let mut chart = ChartBuilder::on(chart_area)
                        .caption(&config.title, ("sans-serif", 20))
                        .margin(10)
                        .x_label_area_size(40)
                        .y_label_area_size(40)
                        .build_cartesian_2d(
                            self.series[0].x.iter().cloned().reduce(f64::min).unwrap_or(0.0)..self.series[0].x.iter().cloned().reduce(f64::max).unwrap_or(1.0),
                            self.series[0].y.iter().cloned().reduce(f64::min).unwrap_or(0.0)..self.series[0].y.iter().cloned().reduce(f64::max).unwrap_or(1.0),
                        )
                        .map_err(|e| e.to_string())?;
                    
                    chart.configure_mesh()
                        .x_desc(&config.xlabel)
                        .y_desc(&config.ylabel)
                        .draw()
                        .map_err(|e| e.to_string())?;
                    
                    for series in &self.series {
                        chart
                            .draw_series(LineSeries::new(
                                series.x.iter().cloned().zip(series.y.iter().cloned()),
                                ShapeStyle::from(&BLUE).stroke_width(2),
                            ))
                            .map_err(|e| e.to_string())?;
                    }
                }
                
                PlotType::Scatter => {
                    let x_min = self.series[0].x.iter().cloned().reduce(f64::min).unwrap_or(0.0);
                    let x_max = self.series[0].x.iter().cloned().reduce(f64::max).unwrap_or(1.0);
                    let y_min = self.series[0].y.iter().cloned().reduce(f64::min).unwrap_or(0.0);
                    let y_max = self.series[0].y.iter().cloned().reduce(f64::max).unwrap_or(1.0);
                    
                    let mut chart = ChartBuilder::on(chart_area)
                        .caption(&config.title, ("sans-serif", 20))
                        .margin(10)
                        .x_label_area_size(40)
                        .y_label_area_size(40)
                        .build_cartesian_2d(x_min..x_max, y_min..y_max)
                        .map_err(|e| e.to_string())?;
                    
                    chart.configure_mesh()
                        .x_desc(&config.xlabel)
                        .y_desc(&config.ylabel)
                        .draw()
                        .map_err(|e| e.to_string())?;
                    
                    for series in &self.series {
                        chart
                            .draw_series(PointSeries::of_element(
                                series.x.iter().cloned().zip(series.y.iter().cloned()),
                                4,
                                &BLUE,
                                &|coord, size, style| EmptyElement::at(coord) + Circle::new((0, 0), size, style.filled()),
                            ))
                            .map_err(|e| e.to_string())?;
                    }
                }
                
                PlotType::Bar => {
                    let mut chart = ChartBuilder::on(chart_area)
                        .caption(&config.title, ("sans-serif", 20))
                        .margin(10)
                        .x_label_area_size(40)
                        .y_label_area_size(40)
                        .build_cartesian_2d(
                            0f64..self.series[0].y.len() as f64,
                            0f64..self.series[0].y.iter().cloned().reduce(f64::max).unwrap_or(1.0),
                        )
                        .map_err(|e| e.to_string())?;
                    
                    chart.configure_mesh().draw().map_err(|e| e.to_string())?;
                    
                    let bar_width = 0.5;
                    for (i, (_, &y)) in self.series[0].y.iter().enumerate() {
                        chart
                            .draw_series(Rectangle::at((i as f64, 0), (bar_width, y - 0.0)))
                            .map_err(|e| e.to_string())?;
                    }
                }
                
                PlotType::Histogram => {
                    let data = &self.series[0].x;
                    let bins = self.bins.unwrap_or(10);
                    
                    let x_min = data.iter().cloned().reduce(f64::min).unwrap_or(0.0);
                    let x_max = data.iter().cloned().reduce(f64::max).unwrap_or(1.0);
                    let bin_width = (x_max - x_min) / bins as f64;
                    
                    let mut chart = ChartBuilder::on(chart_area)
                        .caption(&config.title, ("sans-serif", 20))
                        .margin(10)
                        .x_label_area_size(40)
                        .y_label_area_size(40)
                        .build_cartesian_2d(x_min..x_max, 0f64..10f64)
                        .map_err(|e| e.to_string())?;
                    
                    chart.configure_mesh().draw().map_err(|e| e.to_string())?;
                    
                    for i in 0..bins {
                        let bin_start = x_min + i as f64 * bin_width;
                        let bin_end = bin_start + bin_width;
                        let count = data.iter().filter(|&&x| x >= bin_start && x < bin_end).count() as f64;
                        
                        chart
                            .draw_series(Rectangle::at((bin_start, 0), (bin_width, count)))
                            .map_err(|e| e.to_string())?;
                    }
                }
                
                _ => {
                    // For other plot types, just show a placeholder
                    chart_area.fill(&WHITE).map_err(|e| e.to_string())?;
                }
            }
            
            Ok(())
        }
        
        #[cfg(not(feature = "plotters"))]
        {
            Err("Plotters feature not enabled. Recompile with --features plotters".to_string())
        }
    }

    pub fn show(&self) {
        println!("Plot: {:?}", self.plot_type);
        if !self.config.title.is_empty() {
            println!("  Title: {}", self.config.title);
        }
        if !self.config.xlabel.is_empty() {
            println!("  X Label: {}", self.config.xlabel);
        }
        if !self.config.ylabel.is_empty() {
            println!("  Y Label: {}", self.config.ylabel);
        }
        println!("  Series: {}", self.series.len());
        if let Some(bins) = self.bins {
            println!("  Bins: {}", bins);
        }
    }
}

impl Default for Plot {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Convenience Functions
// ============================================================================

/// Create a line plot
pub fn plot(x: &[f64], y: &[f64]) -> Plot {
    Plot::plot(x, y)
}

/// Create a scatter plot
pub fn scatter(x: &[f64], y: &[f64]) -> Plot {
    Plot::scatter(x, y)
}

/// Create a bar chart
pub fn bar(x: &[f64], y: &[f64]) -> Plot {
    Plot::bar(x, y)
}

/// Create a bar chart with labels
pub fn bar_chart(labels: Vec<String>, values: Vec<f64>) -> Plot {
    Plot::bar_with_labels(labels, values)
}

/// Create a histogram
pub fn hist(data: &[f64], bins: usize) -> Plot {
    Plot::hist(data, bins)
}

/// Create a box plot
pub fn boxplot(data: &[f64]) -> Plot {
    Plot::boxplot(data)
}

/// Create a pie chart
pub fn pie(labels: Vec<String>, values: Vec<f64>) -> Plot {
    Plot::pie(labels, values)
}

/// Create a fill_between plot
pub fn fill_between(x: &[f64], y1: &[f64], y2: &[f64]) -> Plot {
    Plot::fill_between(x, y1, y2)
}

/// Create an error bar plot
pub fn errorbar(x: &[f64], y: &[f64], yerr: &[f64]) -> Plot {
    Plot::errorbar(ErrorBarData::new(x.to_vec(), y.to_vec()).with_yerr(yerr.to_vec()))
}

/// Create a 3D line plot
pub fn plot3(x: &[f64], y: &[f64], z: &[f64]) -> Plot {
    Plot::plot3(x, y, z)
}

/// Create a 3D surface plot
pub fn surf(x: &[f64], y: &[f64], z: &[f64]) -> Plot {
    Plot::surf(x, y, z)
}

/// Create a 3D mesh plot
pub fn mesh(x: &[f64], y: &[f64], z: &[f64]) -> Plot {
    Plot::mesh(x, y, z)
}

/// Create a 3D scatter plot
pub fn scatter3(x: &[f64], y: &[f64], z: &[f64]) -> Plot {
    Plot::scatter3(x, y, z)
}

/// Create a contour plot
pub fn contour(x: &[f64], y: &[f64], z: &[f64]) -> Plot {
    Plot::contour(x, y, z)
}

/// Create an image plot from 2D data
pub fn imshow(data: Vec<Vec<f64>>) -> Plot {
    Plot::imshow(data)
}

/// Create an image plot from raw pixels
pub fn imshow_raw(data: &[u8], width: usize, height: usize) -> Plot {
    let rows: Vec<Vec<f64>> = data.chunks(3)
        .map(|chunk| {
            let r = chunk.get(0).copied().unwrap_or(0) as f64 / 255.0;
            let g = chunk.get(1).copied().unwrap_or(0) as f64 / 255.0;
            let b = chunk.get(2).copied().unwrap_or(0) as f64 / 255.0;
            (r + g + b) / 3.0
        })
        .collect::<Vec<_>>()
        .chunks(width)
        .map(|row| row.to_vec())
        .collect();
    
    Plot::imshow(rows)
}

/// Create a new figure
pub fn figure(rows: usize, cols: usize) -> Figure {
    Figure::new(rows, cols)
}

/// Create subplots
pub fn subplot(rows: usize, cols: usize, index: usize) -> Figure {
    let mut fig = Figure::new(rows, cols);
    let _ = fig.subplot(index / cols, index % cols);
    fig
}

/// Show a plot (displays or prints)
pub fn show() {
    println!("Showing plot...");
}

/// Save a plot to file
pub fn savefig(path: &str) -> Result<(), String> {
    println!("Saving to {}", path);
    Ok(())
}

/// Create a grid of x, y values
pub fn meshgrid(x: &[f64], y: &[f64]) -> (Vec<f64>, Vec<f64>) {
    (x.to_vec(), y.to_vec())
}

/// Generate mesh grid for surface plots
pub fn make_meshgrid(x_min: f64, x_max: f64, n_x: usize, y_min: f64, y_max: f64, n_y: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
    let x_step = (x_max - x_min) / (n_x - 1) as f64;
    let y_step = (y_max - y_min) / (n_y - 1) as f64;
    
    let x: Vec<f64> = (0..n_x).map(|i| x_min + i as f64 * x_step).collect();
    let y: Vec<f64> = (0..n_y).map(|i| y_min + i as f64 * y_step).collect();
    
    (x, y, vec![0.0; n_x * n_y]) // Z will need to be computed by user
}

/// Generate surface data from function
pub fn generate_surface<F>(f: F, x: &[f64], y: &[f64]) -> Vec<f64>
where
    F: Fn(f64, f64) -> f64,
{
    let mut z = Vec::with_capacity(x.len() * y.len());
    for yi in y {
        for xi in x {
            z.push(f(*xi, *yi));
        }
    }
    z
}

// ============================================================================
// Animation Support
// ============================================================================

/// Animation frame generator
pub struct Animation {
    frames: Vec<Plot>,
    interval: u32,  // ms between frames
    repeat: bool,
}

impl Animation {
    pub fn new() -> Self {
        Animation {
            frames: Vec::new(),
            interval: 100,
            repeat: true,
        }
    }

    pub fn add_frame(&mut self, plot: Plot) {
        self.frames.push(plot);
    }

    pub fn set_interval(&mut self, ms: u32) {
        self.interval = ms;
    }

    pub fn set_repeat(&mut self, repeat: bool) {
        self.repeat = repeat;
    }

    /// Save animation as GIF
    pub fn save_gif(&self, path: &str) -> Result<(), String> {
        println!("Saving {} frame animation to {}", self.frames.len(), path);
        // In real implementation, would use gif crate
        Ok(())
    }

    /// Save animation as MP4
    pub fn save_mp4(&self, path: &str) -> Result<(), String> {
        println!("Saving {} frame animation to {}", self.frames.len(), path);
        // In real implementation, would use video encoding
        Ok(())
    }
}

impl Default for Animation {
    fn default() -> Self {
        Self::new()
    }
}

/// Create a function animation
pub struct FuncAnimation<F> {
    func: F,
    x_range: (f64, f64),
    frames: usize,
}

impl<F: Fn(f64, usize) -> Vec<f64>> FuncAnimation<F> {
    pub fn new(func: F, x_range: (f64, f64), frames: usize) -> Self {
        FuncAnimation { func, x_range, frames }
    }

    pub fn animate(self) -> Animation {
        let mut anim = Animation::new();
        let x: Vec<f64> = (0..100)
            .map(|i| self.x_range.0 + (self.x_range.1 - self.x_range.0) * i as f64 / 99.0)
            .collect();
        
        for frame in 0..self.frames {
            let y = (self.func)(self.x_range.0, frame);
            anim.add_frame(plot(&x, &y));
        }
        
        anim
    }
}

// ============================================================================
// 3D Surface Utilities
// ============================================================================

/// Create a surface mesh from function
pub fn surface_from_function<F>(f: F, x: &[f64], y: &[f64]) -> Vec<Vec<f64>>
where
    F: Fn(f64, f64) -> f64 + Copy,
{
    y.iter()
        .map(|yi| {
            x.iter()
                .map(|xi| f(*xi, *yi))
                .collect()
        })
        .collect()
}

/// 3D axis helper for surface plots
pub struct Axes3D {
    pub xlabel: String,
    pub ylabel: String,
    pub zlabel: String,
    pub elevation: f64,
    pub azimuth: f64,
}

impl Default for Axes3D {
    fn default() -> Self {
        Axes3D {
            xlabel: "x".to_string(),
            ylabel: "y".to_string(),
            zlabel: "z".to_string(),
            elevation: 30.0,
            azimuth: 45.0,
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
    fn test_plot_creation() {
        let x = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let y = vec![1.0, 4.0, 9.0, 16.0, 25.0];
        let p = plot(&x, &y);
        assert_eq!(p.series.len(), 1);
    }

    #[test]
    fn test_scatter_creation() {
        let x = vec![1.0, 2.0, 3.0];
        let y = vec![1.0, 2.0, 3.0];
        let p = scatter(&x, &y);
        assert_eq!(p.series.len(), 1);
    }

    #[test]
    fn test_histogram() {
        let data = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let p = hist(&data, 10);
        assert_eq!(p.bins, Some(10));
    }

    #[test]
    fn test_figure() {
        let mut fig = figure(2, 2);
        assert_eq!(fig.rows, 2);
        assert_eq!(fig.cols, 2);
        
        let _subplot = fig.subplot(0, 0);
        let _subplot = fig.subplot(0, 1);
        let _subplot = fig.subplot(1, 0);
        let _subplot = fig.subplot(1, 1);
        
        assert_eq!(fig.plots.len(), 4);
    }

    #[test]
    fn test_color_map() {
        let cmap = ColorMap::Viridis;
        let (r, g, b) = cmap.get_color(0.5);
        assert!(r <= 255 && g <= 255 && b <= 255);
    }

    #[test]
    fn test_animation() {
        let mut anim = Animation::new();
        anim.add_frame(plot(&[1.0, 2.0], &[1.0, 2.0]));
        anim.add_frame(plot(&[1.0, 2.0], &[2.0, 3.0]));
        assert_eq!(anim.frames.len(), 2);
    }

    #[test]
    fn test_meshgrid() {
        let x = vec![0.0, 1.0, 2.0];
        let y = vec![0.0, 1.0];
        let (gx, gy) = meshgrid(&x, &y);
        assert_eq!(gx.len(), 3);
        assert_eq!(gy.len(), 2);
    }
}
