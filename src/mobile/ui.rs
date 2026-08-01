// Mobile UI rendering
// Phase 9: Mobile

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ============================================================================
// Core Types
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TouchPhase {
    Began,
    Moved,
    Ended,
    Cancelled,
}

#[derive(Debug, Clone)]
pub struct TouchEvent {
    pub phase: TouchPhase,
    pub x: f32,
    pub y: f32,
    pub timestamp: u64,
    pub touch_id: u64,
}

impl TouchEvent {
    pub fn new(phase: TouchPhase, x: f32, y: f32, touch_id: u64) -> Self {
        Self {
            phase,
            x,
            y,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            touch_id,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WidgetType {
    Container,
    Stack,
    VStack,
    HStack,
    ZStack,
    Text,
    Button,
    TextField,
    Image,
    List,
    NavigationView,
    TabView,
    ScrollView,
    RefreshControl,
    ActivityIndicator,
    ProgressView,
    Slider,
    Switch,
    Checkbox,
    Divider,
    Spacer,
    Icon,
}

#[derive(Debug, Clone)]
pub struct WidgetStyle {
    pub background_color: Option<Color>,
    pub foreground_color: Option<Color>,
    pub border_color: Option<Color>,
    pub border_width: Option<f32>,
    pub corner_radius: Option<f32>,
    pub padding: Option<Spacing>,
    pub margin: Option<Spacing>,
    pub width: Option<Dimension>,
    pub height: Option<Dimension>,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    pub max_height: Option<f32>,
    pub opacity: Option<f32>,
    pub rotation: Option<f32>,
    pub scale: Option<(f32, f32)>,
    pub shadow: Option<Shadow>,
    pub font: Option<Font>,
    pub text_alignment: Option<TextAlignment>,
    pub line_limit: Option<usize>,
}

impl Default for WidgetStyle {
    fn default() -> Self {
        Self {
            background_color: None,
            foreground_color: None,
            border_color: None,
            border_width: None,
            corner_radius: None,
            padding: None,
            margin: None,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            opacity: Some(1.0),
            rotation: None,
            scale: None,
            shadow: None,
            font: None,
            text_alignment: None,
            line_limit: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Color {
    RGB(u8, u8, u8),
    RGBA(u8, u8, u8, u8),
    Hex(String),
    Named(String),
}

impl Color {
    pub fn to_rgba(&self) -> (u8, u8, u8, u8) {
        match self {
            Color::RGB(r, g, b) => (*r, *g, *b, 255),
            Color::RGBA(r, g, b, a) => (*r, *g, *b, *a),
            Color::Hex(hex) => {
                let hex = hex.trim_start_matches('#');
                match hex.len() {
                    6 => (
                        u8::from_str_radix(&hex[0..2], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[2..4], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[4..6], 16).unwrap_or(0),
                        255,
                    ),
                    8 => (
                        u8::from_str_radix(&hex[0..2], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[2..4], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[4..6], 16).unwrap_or(0),
                        u8::from_str_radix(&hex[6..8], 16).unwrap_or(255),
                    ),
                    _ => (0, 0, 0, 255),
                }
            }
            Color::Named(name) => Self::named_color(name),
        }
    }

    fn named_color(name: &str) -> (u8, u8, u8, u8) {
        match name.to_lowercase().as_str() {
            "black" => (0, 0, 0, 255),
            "white" => (255, 255, 255, 255),
            "red" => (255, 0, 0, 255),
            "green" => (0, 255, 0, 255),
            "blue" => (0, 0, 255, 255),
            "yellow" => (255, 255, 0, 255),
            "cyan" => (0, 255, 255, 255),
            "magenta" => (255, 0, 255, 255),
            "gray" | "grey" => (128, 128, 128, 255),
            "lightgray" | "lightgrey" => (211, 211, 211, 255),
            "darkgray" | "darkgrey" => (169, 169, 169, 255),
            "orange" => (255, 165, 0, 255),
            "purple" => (128, 0, 128, 255),
            "pink" => (255, 192, 203, 255),
            "transparent" => (0, 0, 0, 0),
            _ => (0, 0, 0, 255),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spacing {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Spacing {
    pub fn uniform(value: f32) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    pub fn horizontal(value: f32) -> Self {
        Self {
            top: 0.0,
            right,
            bottom: 0.0,
            left,
        }
    }

    pub fn vertical(value: f32) -> Self {
        Self {
            top,
            right: 0.0,
            bottom,
            left: 0.0,
        }
    }

    pub fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        Self {
            top,
            right,
            bottom,
            left,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum Dimension {
    Points(f32),
    Percent(f32),
    Fill,
    FillExcept(f32),
}

#[derive(Debug, Clone)]
pub struct Shadow {
    pub color: Color,
    pub offset: (f32, f32),
    pub radius: f32,
    pub opacity: f32,
}

#[derive(Debug, Clone)]
pub struct Font {
    pub family: String,
    pub size: f32,
    pub weight: FontWeight,
    pub style: FontStyle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FontWeight {
    UltraLight,
    Thin,
    Light,
    Regular,
    Medium,
    Semibold,
    Bold,
    Heavy,
    Black,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FontStyle {
    Normal,
    Italic,
    Oblique,
}

#[derive(Debug, Clone, Copy)]
pub enum TextAlignment {
    Leading,
    Center,
    Trailing,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "System".to_string(),
            size: 17.0,
            weight: FontWeight::Regular,
            style: FontStyle::Normal,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Icon {
    pub name: String,
    pub size: f32,
    pub color: Color,
}

// ============================================================================
// Widget
// ============================================================================

#[derive(Debug, Clone)]
pub struct Widget {
    pub id: String,
    pub widget_type: WidgetType,
    pub style: WidgetStyle,
    pub children: Vec<Widget>,
    pub properties: HashMap<String, PropertyValue>,
}

impl Widget {
    pub fn new(widget_type: WidgetType) -> Self {
        Self {
            id: uuid_v4(),
            widget_type,
            style: WidgetStyle::default(),
            children: Vec::new(),
            properties: HashMap::new(),
        }
    }

    pub fn with_style(mut self, style: WidgetStyle) -> Self {
        self.style = style;
        self
    }

    pub fn with_child(mut self, child: Widget) -> Self {
        self.children.push(child);
        self
    }

    pub fn with_children(mut self, children: Vec<Widget>) -> Self {
        self.children.extend(children);
        self
    }

    pub fn property<V: Into<PropertyValue>>(mut self, key: &str, value: V) -> Self {
        self.properties.insert(key.to_string(), value.into());
        self
    }

    pub fn text(&self) -> String {
        self.properties
            .get("text")
            .and_then(|v| match v {
                PropertyValue::String(s) => Some(s.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    pub fn set_text(&mut self, text: &str) {
        self.properties
            .insert("text".to_string(), PropertyValue::String(text.to_string()));
    }

    pub fn on_tap(&self) -> Option<String> {
        self.properties
            .get("onTap")
            .and_then(|v| match v {
                PropertyValue::String(s) => Some(s.clone()),
                _ => None,
            })
    }
}

#[derive(Debug, Clone)]
pub enum PropertyValue {
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
    Color(Color),
    Vec2(f32, f32),
}

impl From<String> for PropertyValue {
    fn from(s: String) -> Self {
        PropertyValue::String(s)
    }
}

impl From<&str> for PropertyValue {
    fn from(s: &str) -> Self {
        PropertyValue::String(s.to_string())
    }
}

impl From<i64> for PropertyValue {
    fn from(i: i64) -> Self {
        PropertyValue::Int(i)
    }
}

impl From<f64> for PropertyValue {
    fn from(f: f64) -> Self {
        PropertyValue::Float(f)
    }
}

impl From<bool> for PropertyValue {
    fn from(b: bool) -> Self {
        PropertyValue::Bool(b)
    }
}

fn uuid_v4() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:x}-{:x}-4{:x}-{:x}-{:x}",
        (timestamp >> 96) & 0xFFFFFFFF,
        (timestamp >> 80) & 0xFFFF,
        (timestamp >> 64) & 0xFFF,
        0x8000 | ((timestamp >> 48) & 0x3FFF),
        timestamp & 0xFFFFFFFFFFFF
    )
}

// ============================================================================
// Layout
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LayoutAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone)]
pub struct LayoutResult {
    pub frame: Frame,
    pub children: Vec<LayoutResult>,
}

#[derive(Debug, Clone)]
pub struct Frame {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Frame {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.width && y >= self.y && y <= self.y + self.height
    }

    pub fn intersects(&self, other: &Frame) -> bool {
        self.x < other.x + other.width
            && self.x + self.width > other.x
            && self.y < other.y + other.height
            && self.y + self.height > other.y
    }
}

pub struct LayoutContext {
    pub screen_width: f32,
    pub screen_height: f32,
    pub safe_area_top: f32,
    pub safe_area_bottom: f32,
    pub safe_area_left: f32,
    pub safe_area_right: f32,
    pub scale_factor: f32,
}

impl Default for LayoutContext {
    fn default() -> Self {
        Self {
            screen_width: 375.0,
            screen_height: 812.0,
            safe_area_top: 44.0,
            safe_area_bottom: 34.0,
            safe_area_left: 0.0,
            safe_area_right: 0.0,
            scale_factor: 2.0,
        }
    }
}

pub struct LayoutEngine;

impl LayoutEngine {
    pub fn layout(widget: &Widget, context: &LayoutContext) -> LayoutResult {
        Self::layout_with_constraints(widget, context, &Constraints::unconstrained())
    }

    pub fn layout_with_constraints(
        widget: &Widget,
        context: &LayoutContext,
        constraints: &Constraints,
    ) -> LayoutResult {
        let (width, height) = Self::resolve_dimensions(&widget.style, constraints, context);
        let frame = Frame::new(0.0, 0.0, width, height);
        
        let children = match widget.widget_type {
            WidgetType::VStack => Self::layout_vstack(widget, context, frame),
            WidgetType::HStack => Self::layout_hstack(widget, context, frame),
            WidgetType::ZStack => Self::layout_zstack(widget, context, frame),
            WidgetType::Container => Self::layout_children(widget, context, frame),
            _ => Vec::new(),
        };

        LayoutResult { frame, children }
    }

    fn resolve_dimensions(style: &WidgetStyle, constraints: &Constraints, context: &LayoutContext) -> (f32, f32) {
        let width = match style.width {
            Some(Dimension::Points(v)) => v.min(constraints.max_width).max(constraints.min_width),
            Some(Dimension::Percent(p)) => context.screen_width * p / 100.0,
            Some(Dimension::Fill) => constraints.max_width,
            Some(Dimension::FillExcept(v)) => constraints.max_width - v,
            None => constraints.max_width,
        };

        let height = match style.height {
            Some(Dimension::Points(v)) => v.min(constraints.max_height).max(constraints.min_height),
            Some(Dimension::Percent(p)) => context.screen_height * p / 100.0,
            Some(Dimension::Fill) => constraints.max_height,
            Some(Dimension::FillExcept(v)) => constraints.max_height - v,
            None => constraints.max_height,
        };

        (width, height)
    }

    fn layout_vstack(widget: &Widget, context: &LayoutContext, frame: Frame) -> Vec<LayoutResult> {
        let spacing = widget.properties.get("spacing")
            .and_then(|v| match v {
                PropertyValue::Float(f) => Some(*f as f32),
                PropertyValue::Int(i) => Some(*i as f32),
                _ => None,
            })
            .unwrap_or(8.0);

        let alignment = widget.properties.get("alignment")
            .and_then(|v| match v {
                PropertyValue::String(s) => Some(s.clone()),
                _ => None,
            })
            .unwrap_or_else(|| "center".to_string());

        let mut y = frame.y;
        let mut results = Vec::new();
        let mut total_height = 0.0;

        for child in &widget.children {
            let child_constraints = Constraints::new(0.0, frame.width, 0.0, f32::INFINITY);
            let child_result = Self::layout_with_constraints(child, context, &child_constraints);
            total_height += child_result.frame.height;
            if results.len() > 0 {
                total_height += spacing;
            }
            results.push(LayoutResult {
                frame: Frame::new(child_result.frame.x, y, child_result.frame.width, child_result.frame.height),
                children: child_result.children,
            });
            y += child_result.frame.height + spacing;
        }

        results
    }

    fn layout_hstack(widget: &Widget, context: &LayoutContext, frame: Frame) -> Vec<LayoutResult> {
        let spacing = widget.properties.get("spacing")
            .and_then(|v| match v {
                PropertyValue::Float(f) => Some(*f as f32),
                PropertyValue::Int(i) => Some(*i as f32),
                _ => None,
            })
            .unwrap_or(8.0);

        let mut x = frame.x;
        let mut results = Vec::new();

        for child in &widget.children {
            let child_constraints = Constraints::new(0.0, f32::INFINITY, 0.0, frame.height);
            let child_result = Self::layout_with_constraints(child, context, &child_constraints);
            results.push(LayoutResult {
                frame: Frame::new(x, child_result.frame.y, child_result.frame.width, child_result.frame.height),
                children: child_result.children,
            });
            x += child_result.frame.width + spacing;
        }

        results
    }

    fn layout_zstack(widget: &Widget, context: &LayoutContext, frame: Frame) -> Vec<LayoutResult> {
        widget.children.iter().map(|child| {
            let child_constraints = Constraints::new(0.0, frame.width, 0.0, frame.height);
            Self::layout_with_constraints(child, context, &child_constraints)
        }).collect()
    }

    fn layout_children(widget: &Widget, context: &LayoutContext, frame: Frame) -> Vec<LayoutResult> {
        widget.children.iter().map(|child| {
            let child_constraints = Constraints::new(0.0, frame.width, 0.0, frame.height);
            Self::layout_with_constraints(child, context, &child_constraints)
        }).collect()
    }
}

#[derive(Debug, Clone)]
pub struct Constraints {
    pub min_width: f32,
    pub max_width: f32,
    pub min_height: f32,
    pub max_height: f32,
}

impl Constraints {
    pub fn new(min_width: f32, max_width: f32, min_height: f32, max_height: f32) -> Self {
        Self {
            min_width,
            max_width,
            min_height,
            max_height,
        }
    }

    pub fn unconstrained() -> Self {
        Self {
            min_width: 0.0,
            max_width: f32::INFINITY,
            min_height: 0.0,
            max_height: f32::INFINITY,
        }
    }

    pub fn fixed(width: f32, height: f32) -> Self {
        Self {
            min_width: width,
            max_width: width,
            min_height: height,
            max_height: height,
        }
    }
}

// ============================================================================
// Navigation
// ============================================================================

#[derive(Debug, Clone)]
pub enum NavigationDestination {
    Push(Box<NavigationDestination>),
    Pop,
    PopToRoot,
    Present,
    Dismiss,
}

#[derive(Debug, Clone)]
pub struct NavigationPath {
    stack: Vec<NavigationDestination>,
}

impl NavigationPath {
    pub fn new() -> Self {
        Self { stack: Vec::new() }
    }

    pub fn push(&mut self, destination: NavigationDestination) {
        self.stack.push(destination);
    }

    pub fn pop(&mut self) -> Option<NavigationDestination> {
        self.stack.pop()
    }

    pub fn pop_to_root(&mut self) {
        self.stack.clear();
    }

    pub fn current(&self) -> Option<&NavigationDestination> {
        self.stack.last()
    }

    pub fn len(&self) -> usize {
        self.stack.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stack.is_empty()
    }
}

impl Default for NavigationPath {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Tab Bar
// ============================================================================

#[derive(Debug, Clone)]
pub struct TabItem {
    pub title: String,
    pub icon: Icon,
    pub badge: Option<String>,
    pub enabled: bool,
}

impl TabItem {
    pub fn new(title: &str, icon: Icon) -> Self {
        Self {
            title: title.to_string(),
            icon,
            badge: None,
            enabled: true,
        }
    }

    pub fn with_badge(mut self, badge: &str) -> Self {
        self.badge = Some(badge.to_string());
        self
    }
}

#[derive(Debug, Clone)]
pub struct TabBar {
    pub items: Vec<TabItem>,
    pub selected_index: usize,
    pub style: TabBarStyle,
}

#[derive(Debug, Clone)]
pub struct TabBarStyle {
    pub background_color: Color,
    pub selected_color: Color,
    pub unselected_color: Color,
    pub height: f32,
    pub show_icons: bool,
    pub show_titles: bool,
}

impl Default for TabBarStyle {
    fn default() -> Self {
        Self {
            background_color: Color::White,
            selected_color: Color::Named("blue".to_string()),
            unselected_color: Color::Named("gray".to_string()),
            height: 49.0,
            show_icons: true,
            show_titles: true,
        }
    }
}

// ============================================================================
// List View
// ============================================================================

#[derive(Debug, Clone)]
pub enum ListItemContent {
    Text(String),
    Image(String),
    Custom(Widget),
    Composite(Vec<ListItemContent>),
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub id: String,
    pub content: ListItemContent,
    pub on_tap: Option<Box<dyn Fn() + Send + Sync>>,
    pub swipe_actions: Vec<SwipeAction>,
    pub leading_accessory: Option<Widget>,
    pub trailing_accessory: Option<Widget>,
    pub is_separator: bool,
}

impl ListItem {
    pub fn new(id: &str, content: ListItemContent) -> Self {
        Self {
            id: id.to_string(),
            content,
            on_tap: None,
            swipe_actions: Vec::new(),
            leading_accessory: None,
            trailing_accessory: None,
            is_separator: true,
        }
    }

    pub fn with_tap<F>(mut self, f: F) -> Self 
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.on_tap = Some(Box::new(f));
        self
    }
}

#[derive(Debug, Clone)]
pub struct SwipeAction {
    pub title: String,
    pub background_color: Color,
    pub on_tap: Box<dyn Fn() + Send + Sync>,
}

pub struct LazyListView {
    pub items: Arc<Mutex<Vec<ListItem>>>,
    pub visible_range: std::ops::Range<usize>,
    pub item_height: f32,
    pub estimated_count: usize,
    pub on_load_more: Option<Box<dyn Fn() + Send + Sync>>,
    pub on_refresh: Option<Box<dyn Fn() + Send + Sync>>,
}

impl LazyListView {
    pub fn new(items: Vec<ListItem>) -> Self {
        let count = items.len();
        Self {
            items: Arc::new(Mutex::new(items)),
            visible_range: 0..0,
            item_height: 44.0,
            estimated_count: count,
            on_load_more: None,
            on_refresh: None,
        }
    }

    pub fn with_item_height(mut self, height: f32) -> Self {
        self.item_height = height;
        self
    }

    pub fn with_load_more<F>(mut self, f: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.on_load_more = Some(Box::new(f));
        self
    }

    pub fn with_refresh<F>(mut self, f: F) -> Self
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.on_refresh = Some(Box::new(f));
        self
    }

    pub fn update_visible_range(&mut self, start: usize, end: usize) {
        self.visible_range = start..end;
    }

    pub fn get_visible_items(&self) -> Vec<ListItem> {
        let items = self.items.lock().unwrap();
        items[self.visible_range.clone()].to_vec()
    }

    pub fn append_items(&self, new_items: Vec<ListItem>) {
        let mut items = self.items.lock().unwrap();
        items.extend(new_items);
    }

    pub fn insert_item(&self, index: usize, item: ListItem) {
        let mut items = self.items.lock().unwrap();
        if index <= items.len() {
            items.insert(index, item);
        }
    }

    pub fn remove_item(&self, index: usize) {
        let mut items = self.items.lock().unwrap();
        if index < items.len() {
            items.remove(index);
        }
    }
}

// ============================================================================
// Pull to Refresh
// ============================================================================

#[derive(Debug, Clone)]
pub enum RefreshState {
    Idle,
    Pulling(f32),
    Ready,
    Refreshing,
    Completed,
}

#[derive(Debug, Clone)]
pub struct RefreshControl {
    pub state: RefreshState,
    pub threshold: f32,
    pub progress: f32,
}

impl RefreshControl {
    pub fn new(threshold: f32) -> Self {
        Self {
            state: RefreshState::Idle,
            threshold,
            progress: 0.0,
        }
    }

    pub fn update(&mut self, offset: f32) {
        if offset < 0.0 {
            self.progress = (-offset / self.threshold).min(1.0);
            self.state = if self.progress >= 1.0 {
                RefreshState::Ready
            } else {
                RefreshState::Pulling(self.progress)
            };
        } else {
            self.state = RefreshState::Idle;
            self.progress = 0.0;
        }
    }

    pub fn begin_refreshing(&mut self) {
        self.state = RefreshState::Refreshing;
        self.progress = 1.0;
    }

    pub fn end_refreshing(&mut self) {
        self.state = RefreshState::Completed;
    }

    pub fn reset(&mut self) {
        self.state = RefreshState::Idle;
        self.progress = 0.0;
    }
}

// ============================================================================
// Platform Abstraction
// ============================================================================

pub trait MobilePlatform {
    fn render_ui(&mut self, widget: &Widget);
    fn handle_touch(&mut self, touch: TouchEvent);
    fn invalidate(&mut self);
    fn screen_size(&self) -> (f32, f32);
    fn platform_name(&self) -> &str;
    fn supports_safe_area(&self) -> bool;
    fn safe_area_insets(&self) -> (f32, f32, f32, f32);
    fn load_font(&mut self, name: &str, size: f32) -> bool;
    fn load_image(&mut self, name: &str, data: &[u8]) -> bool;
}

pub struct RenderContext {
    pub platform: Box<dyn MobilePlatform>,
    pub layout_engine: LayoutEngine,
    pub layout_context: LayoutContext,
}

impl RenderContext {
    pub fn new(platform: Box<dyn MobilePlatform>) -> Self {
        let (width, height) = platform.screen_size();
        Self {
            platform,
            layout_engine: LayoutEngine,
            layout_context: LayoutContext {
                screen_width: width,
                screen_height: height,
                safe_area_top: if platform.supports_safe_area() {
                    44.0
                } else {
                    0.0
                },
                safe_area_bottom: if platform.supports_safe_area() { 34.0 } else { 0.0 },
                safe_area_left: 0.0,
                safe_area_right: 0.0,
                scale_factor: 2.0,
            },
        }
    }

    pub fn render(&mut self, widget: &Widget) {
        self.platform.render_ui(widget);
    }

    pub fn hit_test(&self, x: f32, y: f32, widget: &Widget) -> Option<String> {
        let layout = self.layout_engine.layout(widget, &self.layout_context);
        self.hit_test_recursive(x, y, &layout, widget)
    }

    fn hit_test_recursive(
        &self,
        x: f32,
        y: f32,
        layout: &LayoutResult,
        widget: &Widget,
    ) -> Option<String> {
        if !layout.frame.contains_point(x, y) {
            return None;
        }

        for (i, child_layout) in layout.children.iter().enumerate() {
            if i < widget.children.len() {
                if let Some(id) = self.hit_test_recursive(x, y, child_layout, &widget.children[i]) {
                    return Some(id);
                }
            }
        }

        Some(widget.id.clone())
    }
}

// ============================================================================
// iOS Platform
// ============================================================================

pub struct IosPlatform {
    screen_width: f32,
    screen_height: f32,
    fonts: HashMap<String, Font>,
    images: HashMap<String, Vec<u8>>,
    navigation_path: NavigationPath,
    tab_bar: Option<TabBar>,
}

impl IosPlatform {
    pub fn new() -> Self {
        Self {
            screen_width: 375.0,
            screen_height: 812.0,
            fonts: HashMap::new(),
            images: HashMap::new(),
            navigation_path: NavigationPath::new(),
            tab_bar: None,
        }
    }

    pub fn with_size(width: f32, height: f32) -> Self {
        Self {
            screen_width: width,
            screen_height: height,
            fonts: HashMap::new(),
            images: HashMap::new(),
            navigation_path: NavigationPath::new(),
            tab_bar: None,
        }
    }

    pub fn push_view(&mut self, destination: NavigationDestination) {
        self.navigation_path.push(destination);
    }

    pub fn pop_view(&mut self) -> Option<NavigationDestination> {
        self.navigation_path.pop()
    }

    pub fn set_tab_bar(&mut self, tab_bar: TabBar) {
        self.tab_bar = Some(tab_bar);
    }

    pub fn selected_tab(&self) -> Option<usize> {
        self.tab_bar.as_ref().map(|t| t.selected_index)
    }

    pub fn select_tab(&mut self, index: usize) {
        if let Some(ref mut tab) = self.tab_bar {
            if index < tab.items.len() && tab.items[index].enabled {
                tab.selected_index = index;
            }
        }
    }

    fn render_text(&self, widget: &Widget) -> String {
        widget.text()
    }

    fn render_button(&self, widget: &Widget) -> String {
        let text = widget.text();
        let action = widget.on_tap().unwrap_or_default();
        format!("[Button: {} action={}]", text, action)
    }
}

impl MobilePlatform for IosPlatform {
    fn render_ui(&mut self, widget: &Widget) {
        match widget.widget_type {
            WidgetType::Text => {
                let text = self.render_text(widget);
                println!("iOS Text: {}", text);
            }
            WidgetType::Button => {
                let rendered = self.render_button(widget);
                println!("iOS {}", rendered);
            }
            WidgetType::VStack | WidgetType::HStack | WidgetType::ZStack => {
                for child in &widget.children {
                    self.render_ui(child);
                }
            }
            WidgetType::NavigationView => {
                println!("iOS NavigationView");
                for child in &widget.children {
                    self.render_ui(child);
                }
            }
            WidgetType::TabView => {
                println!("iOS TabView");
                if let Some(ref tab_bar) = self.tab_bar {
                    for (i, item) in tab_bar.items.iter().enumerate() {
                        let marker = if i == tab_bar.selected_index { "(*)" } else { "   " };
                        println!("  {} Tab {}: {}", marker, i, item.title);
                    }
                }
            }
            _ => {
                if !widget.children.is_empty() {
                    for child in &widget.children {
                        self.render_ui(child);
                    }
                }
            }
        }
    }

    fn handle_touch(&mut self, touch: TouchEvent) {
        println!("iOS Touch: phase={:?} at ({}, {}) id={}", 
            touch.phase, touch.x, touch.y, touch.touch_id);
    }

    fn invalidate(&mut self) {
        println!("iOS invalidate display");
    }

    fn screen_size(&self) -> (f32, f32) {
        (self.screen_width, self.screen_height)
    }

    fn platform_name(&self) -> &str {
        "iOS"
    }

    fn supports_safe_area(&self) -> bool {
        true
    }

    fn safe_area_insets(&self) -> (f32, f32, f32, f32) {
        (44.0, 0.0, 34.0, 0.0)
    }

    fn load_font(&mut self, name: &str, size: f32) -> bool {
        let font = Font::default();
        self.fonts.insert(name.to_string(), Font {
            family: name.to_string(),
            size,
            ..font
        });
        true
    }

    fn load_image(&mut self, name: &str, data: &[u8]) -> bool {
        self.images.insert(name.to_string(), data.to_vec());
        true
    }
}

impl Default for IosPlatform {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Android Platform
// ============================================================================

pub struct AndroidPlatform {
    screen_width: f32,
    screen_height: f32,
    density: f32,
    fonts: HashMap<String, Font>,
    images: HashMap<String, Vec<u8>>,
    navigation_path: NavigationPath,
    bottom_nav: Option<TabBar>,
}

impl AndroidPlatform {
    pub fn new() -> Self {
        Self {
            screen_width: 360.0,
            screen_height: 640.0,
            density: 2.0,
            fonts: HashMap::new(),
            images: HashMap::new(),
            navigation_path: NavigationPath::new(),
            bottom_nav: None,
        }
    }

    pub fn with_size(width: f32, height: f32, density: f32) -> Self {
        Self {
            screen_width: width,
            screen_height: height,
            density,
            fonts: HashMap::new(),
            images: HashMap::new(),
            navigation_path: NavigationPath::new(),
            bottom_nav: None,
        }
    }

    pub fn push_fragment(&mut self, destination: NavigationDestination) {
        self.navigation_path.push(destination);
    }

    pub fn pop_fragment(&mut self) -> Option<NavigationDestination> {
        self.navigation_path.pop()
    }

    pub fn set_bottom_navigation(&mut self, nav: TabBar) {
        self.bottom_nav = Some(nav);
    }

    pub fn selected_nav_item(&self) -> Option<usize> {
        self.bottom_nav.as_ref().map(|n| n.selected_index)
    }

    pub fn select_nav_item(&mut self, index: usize) {
        if let Some(ref mut nav) = self.bottom_nav {
            if index < nav.items.len() && nav.items[index].enabled {
                nav.selected_index = index;
            }
        }
    }

    fn render_text(&self, widget: &Widget) -> String {
        widget.text()
    }

    fn render_button(&self, widget: &Widget) -> String {
        let text = widget.text();
        let action = widget.on_tap().unwrap_or_default();
        format!("[MaterialButton: {} onClick={}]", text, action)
    }
}

impl MobilePlatform for AndroidPlatform {
    fn render_ui(&mut self, widget: &Widget) {
        match widget.widget_type {
            WidgetType::Text => {
                let text = self.render_text(widget);
                println!("Android TextView: {}", text);
            }
            WidgetType::Button => {
                let rendered = self.render_button(widget);
                println!("Android {}", rendered);
            }
            WidgetType::VStack => {
                println!("LinearLayout vertical");
                for child in &widget.children {
                    self.render_ui(child);
                }
            }
            WidgetType::HStack => {
                println!("LinearLayout horizontal");
                for child in &widget.children {
                    self.render_ui(child);
                }
            }
            WidgetType::ZStack => {
                println!("FrameLayout");
                for child in &widget.children {
                    self.render_ui(child);
                }
            }
            WidgetType::NavigationView => {
                println!("NavigationView");
                for child in &widget.children {
                    self.render_ui(child);
                }
            }
            WidgetType::TabView => {
                println!("BottomNavigationView");
                if let Some(ref bottom_nav) = self.bottom_nav {
                    for (i, item) in bottom_nav.items.iter().enumerate() {
                        let marker = if i == bottom_nav.selected_index { "[*]" } else { "   " };
                        println!("  {} Item {}: {}", marker, i, item.title);
                    }
                }
            }
            _ => {
                if !widget.children.is_empty() {
                    for child in &widget.children {
                        self.render_ui(child);
                    }
                }
            }
        }
    }

    fn handle_touch(&mut self, touch: TouchEvent) {
        println!("Android TouchEvent: phase={:?} at ({}, {}) id={}",
            touch.phase, touch.x, touch.y, touch.touch_id);
    }

    fn invalidate(&mut self) {
        println!("Android invalidate");
    }

    fn screen_size(&self) -> (f32, f32) {
        (self.screen_width, self.screen_height)
    }

    fn platform_name(&self) -> &str {
        "Android"
    }

    fn supports_safe_area(&self) -> bool {
        true
    }

    fn safe_area_insets(&self) -> (f32, f32, f32, f32) {
        let status_bar = 24.0 * self.density;
        let nav_bar = 48.0 * self.density;
        (status_bar, 0.0, nav_bar, 0.0)
    }

    fn load_font(&mut self, name: &str, size: f32) -> bool {
        let font = Font::default();
        self.fonts.insert(name.to_string(), Font {
            family: name.to_string(),
            size,
            ..font
        });
        true
    }

    fn load_image(&mut self, name: &str, data: &[u8]) -> bool {
        self.images.insert(name.to_string(), data.to_vec());
        true
    }
}

impl Default for AndroidPlatform {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Widget Builders
// ============================================================================

pub struct WidgetBuilder;

impl WidgetBuilder {
    pub fn container() -> Widget {
        Widget::new(WidgetType::Container)
    }

    pub fn vstack() -> Widget {
        Widget::new(WidgetType::VStack)
    }

    pub fn hstack() -> Widget {
        Widget::new(WidgetType::HStack)
    }

    pub fn zstack() -> Widget {
        Widget::new(WidgetType::ZStack)
    }

    pub fn text(content: &str) -> Widget {
        Widget::new(WidgetType::Text).property("text", content)
    }

    pub fn button(text: &str) -> Widget {
        Widget::new(WidgetType::Button).property("text", text)
    }

    pub fn text_field(placeholder: &str) -> Widget {
        Widget::new(WidgetType::TextField).property("placeholder", placeholder)
    }

    pub fn image(name: &str) -> Widget {
        Widget::new(WidgetType::Image).property("name", name)
    }

    pub fn list(items: Vec<ListItem>) -> Widget {
        Widget::new(WidgetType::List).property("items", PropertyValue::String(
            serde_json::to_string(&items.len()).unwrap_or_default()
        ))
    }

    pub fn navigation_view() -> Widget {
        Widget::new(WidgetType::NavigationView)
    }

    pub fn tab_view() -> Widget {
        Widget::new(WidgetType::TabView)
    }

    pub fn scroll_view() -> Widget {
        Widget::new(WidgetType::ScrollView)
    }

    pub fn icon(name: &str, size: f32) -> Widget {
        Widget::new(WidgetType::Icon)
            .property("name", name)
            .property("size", size)
    }

    pub fn spacer() -> Widget {
        Widget::new(WidgetType::Spacer)
    }

    pub fn divider() -> Widget {
        Widget::new(WidgetType::Divider)
    }
}

mod serde_json {
    pub fn to_string<T: std::fmt::Display>(value: &T) -> Option<String> {
        Some(value.to_string())
    }
}

// ============================================================================
// Platform Integration
// ============================================================================

pub trait AndroidActivity {
    fn on_create(&mut self);
    fn on_start(&mut self);
    fn on_resume(&mut self);
    fn on_pause(&mut self);
    fn on_stop(&mut self);
    fn on_destroy(&mut self);
    fn on_touch_event(&mut self, event: TouchEvent);
    fn on_back_pressed(&mut self) -> bool;
}

pub trait IosViewController {
    fn view_did_load(&mut self);
    fn view_will_appear(&mut self);
    fn view_did_appear(&mut self);
    fn view_will_disappear(&mut self);
    fn view_did_disappear(&mut self);
    fn touches_began(&mut self, touches: Vec<TouchEvent>);
    fn touches_moved(&mut self, touches: Vec<TouchEvent>);
    fn touches_ended(&mut self, touches: Vec<TouchEvent>);
    fn touches_cancelled(&mut self, touches: Vec<TouchEvent>);
}

pub struct AndroidActivityImpl {
    pub platform: AndroidPlatform,
    pub root_widget: Option<Widget>,
}

impl AndroidActivityImpl {
    pub fn new() -> Self {
        Self {
            platform: AndroidPlatform::new(),
            root_widget: None,
        }
    }

    pub fn set_content_view(&mut self, widget: Widget) {
        self.root_widget = Some(widget);
    }
}

impl AndroidActivity for AndroidActivityImpl {
    fn on_create(&mut self) {
        println!("Android: Activity onCreate");
    }

    fn on_start(&mut self) {
        println!("Android: Activity onStart");
    }

    fn on_resume(&mut self) {
        println!("Android: Activity onResume");
    }

    fn on_pause(&mut self) {
        println!("Android: Activity onPause");
    }

    fn on_stop(&mut self) {
        println!("Android: Activity onStop");
    }

    fn on_destroy(&mut self) {
        println!("Android: Activity onDestroy");
    }

    fn on_touch_event(&mut self, event: TouchEvent) {
        self.platform.handle_touch(event);
    }

    fn on_back_pressed(&mut self) -> bool {
        if self.platform.navigation_path.len() > 1 {
            self.platform.pop_fragment();
            true
        } else {
            false
        }
    }
}

impl Default for AndroidActivityImpl {
    fn default() -> Self {
        Self::new()
    }
}

pub struct IosViewControllerImpl {
    pub platform: IosPlatform,
    pub root_widget: Option<Widget>,
}

impl IosViewControllerImpl {
    pub fn new() -> Self {
        Self {
            platform: IosPlatform::new(),
            root_widget: None,
        }
    }

    pub fn set_root_view(&mut self, widget: Widget) {
        self.root_widget = Some(widget);
    }

    pub fn get_root_view(&self) -> Option<&Widget> {
        self.root_widget.as_ref()
    }
}

impl IosViewController for IosViewControllerImpl {
    fn view_did_load(&mut self) {
        println!("iOS: viewDidLoad");
    }

    fn view_will_appear(&mut self) {
        println!("iOS: viewWillAppear");
    }

    fn view_did_appear(&mut self) {
        println!("iOS: viewDidAppear");
    }

    fn view_will_disappear(&mut self) {
        println!("iOS: viewWillDisappear");
    }

    fn view_did_disappear(&mut self) {
        println!("iOS: viewDidDisappear");
    }

    fn touches_began(&mut self, touches: Vec<TouchEvent>) {
        for touch in touches {
            let mut evt = touch;
            evt.phase = TouchPhase::Began;
            self.platform.handle_touch(evt);
        }
    }

    fn touches_moved(&mut self, touches: Vec<TouchEvent>) {
        for touch in touches {
            let mut evt = touch;
            evt.phase = TouchPhase::Moved;
            self.platform.handle_touch(evt);
        }
    }

    fn touches_ended(&mut self, touches: Vec<TouchEvent>) {
        for touch in touches {
            let mut evt = touch;
            evt.phase = TouchPhase::Ended;
            self.platform.handle_touch(evt);
        }
    }

    fn touches_cancelled(&mut self, touches: Vec<TouchEvent>) {
        for touch in touches {
            let mut evt = touch;
            evt.phase = TouchPhase::Cancelled;
            self.platform.handle_touch(evt);
        }
    }
}

impl Default for IosViewControllerImpl {
    fn default() -> Self {
        Self::new()
    }
}
