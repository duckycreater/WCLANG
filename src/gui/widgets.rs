//! UI widgets - buttons, sliders, text inputs
//! Phase 8: GUI Framework

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;

use crate::gui::rendering::{Color, Rect, Vec2};

/// Widget identifier
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetId(pub u64);

impl WidgetId {
    pub fn new() -> Self {
        WidgetId(generate_id())
    }
}

static WIDGET_ID_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn generate_id() -> u64 {
    WIDGET_ID_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Default for WidgetId {
    fn default() -> Self {
        Self::new()
    }
}

/// Widget state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetState {
    Normal,
    Hovered,
    Pressed,
    Focused,
    Disabled,
}

impl Default for WidgetState {
    fn default() -> Self {
        WidgetState::Normal
    }
}

/// Alignment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Start,
    Center,
    End,
}

impl Default for Alignment {
    fn default() -> Self {
        Alignment::Center
    }
}

/// Base widget trait
pub trait Widget {
    /// Get widget id
    fn id(&self) -> WidgetId;
    
    /// Get widget bounds
    fn bounds(&self) -> Rect;
    
    /// Set widget position
    fn set_position(&mut self, x: f32, y: f32);
    
    /// Set widget size
    fn set_size(&mut self, width: f32, height: f32);
    
    /// Get current state
    fn state(&self) -> WidgetState;
    
    /// Set current state
    fn set_state(&mut self, state: WidgetState);
    
    /// Check if enabled
    fn is_enabled(&self) -> bool;
    
    /// Set enabled state
    fn set_enabled(&mut self, enabled: bool);
    
    /// Check if visible
    fn is_visible(&self) -> bool;
    
    /// Set visible state
    fn set_visible(&mut self, visible: bool);
    
    /// Update widget (called each frame)
    fn update(&mut self, dt: f32);
    
    /// Draw widget
    fn draw(&self, ctx: &mut WidgetRenderContext);
    
    /// Handle mouse event, returns true if event was handled
    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool;
    
    /// Handle keyboard event, returns true if event was handled
    fn handle_keyboard_event(&mut self, event: &KeyboardEvent) -> bool;
}

/// Mouse event for widgets
#[derive(Debug, Clone)]
pub enum MouseEvent {
    Moved { x: f32, y: f32 },
    Pressed { x: f32, y: f32, button: MouseButton },
    Released { x: f32, y: f32, button: MouseButton },
    Wheel { delta: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
}

/// Keyboard event for widgets
#[derive(Debug, Clone)]
pub enum KeyboardEvent {
    Pressed { key: KeyCode, modifiers: Modifiers },
    Released { key: KeyCode, modifiers: Modifiers },
    Character(char),
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Tab, Enter, Escape, Space, Backspace, Delete,
    ArrowLeft, ArrowRight, ArrowUp, ArrowDown,
    Home, End, PageUp, PageDown,
    A, B, C, D, E, F, G, H, I, J, K, L, M,
    N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    N0, N1, N2, N3, N4, N5, N6, N7, N8, N9,
}

/// Render context for widgets
pub struct WidgetRenderContext<'a> {
    pub renderer: &'a mut crate::gui::rendering::Renderer,
    pub camera: &'a mut crate::gui::rendering::Camera2D,
}

impl<'a> WidgetRenderContext<'a> {
    pub fn draw_rect(&mut self, rect: Rect, color: Color) {
        self.renderer.draw_rect(rect, color);
    }

    pub fn draw_text(&mut self, text: &str, pos: Vec2, color: Color) {
        self.renderer.draw_text(text, pos, color);
    }

    pub fn screen_to_world(&self, x: f32, y: f32) -> Vec2 {
        self.camera.screen_to_world(Vec2::new(x, y))
    }
}

/// Widget style/theme
#[derive(Debug, Clone)]
pub struct WidgetStyle {
    pub background_color: Color,
    pub foreground_color: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub corner_radius: f32,
    pub padding: f32,
    pub margin: f32,
    pub font_size: f32,
    pub text_color: Color,
    pub hover_background: Color,
    pub pressed_background: Color,
    pub disabled_opacity: f32,
}

impl Default for WidgetStyle {
    fn default() -> Self {
        WidgetStyle {
            background_color: Color::rgb(0.2, 0.2, 0.25),
            foreground_color: Color::rgb(0.9, 0.9, 0.95),
            border_color: Color::rgb(0.4, 0.4, 0.45),
            border_width: 1.0,
            corner_radius: 4.0,
            padding: 8.0,
            margin: 4.0,
            font_size: 14.0,
            text_color: Color::rgb(0.9, 0.9, 0.95),
            hover_background: Color::rgb(0.25, 0.25, 0.3),
            pressed_background: Color::rgb(0.15, 0.15, 0.2),
            disabled_opacity: 0.5,
        }
    }
}

/// Base widget implementation
pub struct BaseWidget {
    id: WidgetId,
    bounds: Rect,
    state: WidgetState,
    enabled: bool,
    visible: bool,
    style: WidgetStyle,
}

impl BaseWidget {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        BaseWidget {
            id: WidgetId::new(),
            bounds: Rect::new(x, y, width, height),
            state: WidgetState::Normal,
            enabled: true,
            visible: true,
            style: WidgetStyle::default(),
        }
    }
}

impl Widget for BaseWidget {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn set_position(&mut self, x: f32, y: f32) {
        self.bounds.x = x;
        self.bounds.y = y;
    }

    fn set_size(&mut self, width: f32, height: f32) {
        self.bounds.width = width;
        self.bounds.height = height;
    }

    fn state(&self) -> WidgetState {
        self.state
    }

    fn set_state(&mut self, state: WidgetState) {
        self.state = state;
    }

    fn is_enabled(&self) -> bool {
        self.enabled
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.state = WidgetState::Disabled;
        }
    }

    fn is_visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn update(&mut self, _dt: f32) {}

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }
        let bg = self.style.background_color;
        ctx.draw_rect(self.bounds, bg);
    }

    fn handle_mouse_event(&mut self, _event: &MouseEvent) -> bool {
        false
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool {
        false
    }
}

/// Button widget
pub struct Button {
    base: BaseWidget,
    text: String,
    on_click: Option<Arc<dyn Fn(&mut Button) + Send + Sync>>,
    toggle_mode: bool,
    is_toggled: bool,
}

impl Button {
    pub fn new(x: f32, y: f32, width: f32, height: f32, text: &str) -> Self {
        Button {
            base: BaseWidget::new(x, y, width, height),
            text: text.to_string(),
            on_click: None,
            toggle_mode: false,
            is_toggled: false,
        }
    }

    pub fn with_on_click(mut self, callback: Arc<dyn Fn(&mut Button) + Send + Sync>) -> Self {
        self.on_click = Some(callback);
        self
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_toggled(&self) -> bool {
        self.is_toggled
    }

    pub fn set_toggled(&mut self, toggled: bool) {
        self.is_toggled = toggled;
    }

    pub fn click(&mut self) {
        if self.on_click.is_some() {
            (self.on_click.as_ref().unwrap())(self);
        }
    }
}

impl Widget for Button {
    fn id(&self) -> WidgetId {
        self.base.id()
    }

    fn bounds(&self) -> Rect {
        self.base.bounds()
    }

    fn set_position(&mut self, x: f32, y: f32) {
        self.base.set_position(x, y);
    }

    fn set_size(&mut self, width: f32, height: f32) {
        self.base.set_size(width, height);
    }

    fn state(&self) -> WidgetState {
        self.base.state()
    }

    fn set_state(&mut self, state: WidgetState) {
        self.base.set_state(state);
    }

    fn is_enabled(&self) -> bool {
        self.base.is_enabled()
    }

    fn set_enabled(&mut self, enabled: bool) {
        self.base.set_enabled(enabled);
    }

    fn is_visible(&self) -> bool {
        self.base.is_visible()
    }

    fn set_visible(&mut self, visible: bool) {
        self.base.set_visible(visible);
    }

    fn update(&mut self, dt: f32) {
        self.base.update(dt);
    }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw background based on state
        let bg_color = match (self.state(), self.is_toggled) {
            (WidgetState::Pressed, _) => style.pressed_background,
            (WidgetState::Hovered, _) => style.hover_background,
            (_, true) => Color::rgb(0.3, 0.5, 0.8),
            _ => style.background_color,
        };

        ctx.draw_rect(rect, bg_color);

        // Draw text centered
        let text_width = self.text.len() as f32 * style.font_size * 0.6;
        let text_x = rect.x + (rect.width - text_width) / 2.0;
        let text_y = rect.y + (rect.height - style.font_size) / 2.0;
        
        ctx.draw_text(&self.text, Vec2::new(text_x, text_y), style.text_color);
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let pos = match event {
            MouseEvent::Moved { x, y } => Vec2::new(*x, *y),
            MouseEvent::Pressed { x, y, .. } => Vec2::new(*x, *y),
            MouseEvent::Released { x, y, .. } => Vec2::new(*x, *y),
            MouseEvent::Wheel { .. } => return false,
        };

        let hovered = self.bounds().contains_point(pos.x, pos.y);

        match event {
            MouseEvent::Moved { .. } => {
                if hovered && self.state() != WidgetState::Pressed {
                    self.set_state(WidgetState::Hovered);
                } else if !hovered && self.state() != WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                }
                hovered
            }
            MouseEvent::Pressed { button: MouseButton::Left, .. } => {
                if hovered {
                    self.set_state(WidgetState::Pressed);
                }
                hovered
            }
            MouseEvent::Released { button: MouseButton::Left, .. } => {
                if hovered && self.state() == WidgetState::Pressed {
                    self.set_state(WidgetState::Hovered);
                    self.click();
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool {
        false
    }
}

/// Label widget (static text)
pub struct Label {
    base: BaseWidget,
    text: String,
    horizontal_align: Alignment,
    vertical_align: Alignment,
}

impl Label {
    pub fn new(x: f32, y: f32, text: &str) -> Self {
        let width = text.len() as f32 * 8.0 + 16.0;
        Label {
            base: BaseWidget::new(x, y, width, 24.0),
            text: text.to_string(),
            horizontal_align: Alignment::Start,
            vertical_align: Alignment::Center,
        }
    }

    pub fn set_text(&mut self, text: &str) {
        self.text = text.to_string();
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_alignment(&mut self, horizontal: Alignment, vertical: Alignment) {
        self.horizontal_align = horizontal;
        self.vertical_align = vertical;
    }
}

impl Widget for Label {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn update(&mut self, dt: f32) {
        self.base.update(dt);
    }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;
        let font_size = style.font_size;

        let text_width = self.text.len() as f32 * font_size * 0.6;
        let text_height = font_size;

        let x = match self.horizontal_align {
            Alignment::Start => rect.x + style.padding,
            Alignment::Center => rect.x + (rect.width - text_width) / 2.0,
            Alignment::End => rect.right() - style.padding - text_width,
        };

        let y = match self.vertical_align {
            Alignment::Start => rect.y + style.padding,
            Alignment::Center => rect.y + (rect.height - text_height) / 2.0,
            Alignment::End => rect.bottom() - style.padding - text_height,
        };

        ctx.draw_text(&self.text, Vec2::new(x, y), style.text_color);
    }

    fn handle_mouse_event(&mut self, _event: &MouseEvent) -> bool { false }
    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Checkbox widget
pub struct Checkbox {
    base: BaseWidget,
    checked: bool,
    on_change: Option<Arc<dyn Fn(&mut Checkbox, bool) + Send + Sync>>,
}

impl Checkbox {
    pub fn new(x: f32, y: f32, text: &str) -> Self {
        Checkbox {
            base: BaseWidget::new(x, y, 24.0, 24.0),
            checked: false,
            on_change: None,
        }
    }

    pub fn is_checked(&self) -> bool {
        self.checked
    }

    pub fn set_checked(&mut self, checked: bool) {
        self.checked = checked;
    }

    pub fn toggle(&mut self) {
        self.checked = !self.checked;
        if let Some(ref cb) = self.on_change {
            cb(self, self.checked);
        }
    }
}

impl Widget for Checkbox {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw checkbox background
        let bg = if self.checked {
            Color::rgb(0.3, 0.5, 0.8)
        } else {
            style.background_color
        };
        ctx.draw_rect(rect, bg);

        // Draw check mark if checked
        if self.checked {
            let check_rect = Rect::new(
                rect.x + rect.width * 0.25,
                rect.y + rect.height * 0.25,
                rect.width * 0.5,
                rect.height * 0.5,
            );
            ctx.draw_rect(check_rect, Color::WHITE);
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let pos = match event {
            MouseEvent::Moved { x, y } => Vec2::new(*x, *y),
            MouseEvent::Pressed { x, y, .. } => Vec2::new(*x, *y),
            MouseEvent::Released { x, y, .. } => Vec2::new(*x, *y),
            _ => return false,
        };

        let hovered = self.bounds().contains_point(pos.x, pos.y);

        match event {
            MouseEvent::Pressed { button: MouseButton::Left, .. } => {
                if hovered {
                    self.set_state(WidgetState::Pressed);
                }
                hovered
            }
            MouseEvent::Released { button: MouseButton::Left, .. } => {
                if hovered && self.state() == WidgetState::Pressed {
                    self.set_state(WidgetState::Hovered);
                    self.toggle();
                    return true;
                }
                false
            }
            _ => hovered,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Slider widget (horizontal)
pub struct Slider {
    base: BaseWidget,
    min_value: f32,
    max_value: f32,
    step: f32,
    value: f32,
    on_change: Option<Arc<dyn Fn(&mut Slider, f32) + Send + Sync>>,
    track_height: f32,
    thumb_width: f32,
}

impl Slider {
    pub fn new(x: f32, y: f32, width: f32, min: f32, max: f32, value: f32) -> Self {
        Slider {
            base: BaseWidget::new(x, y, width, 24.0),
            min_value: min,
            max_value: max,
            step: (max - min) / 100.0,
            value: value.clamp(min, max),
            on_change: None,
            track_height: 6.0,
            thumb_width: 12.0,
        }
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn set_value(&mut self, value: f32) {
        self.value = value.clamp(self.min_value, self.max_value);
    }

    pub fn range(&self) -> (f32, f32) {
        (self.min_value, self.max_value)
    }
}

impl Widget for Slider {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;
        let track_height = self.track_height;
        let thumb_width = self.thumb_width;

        // Draw track background
        let track_rect = Rect::new(
            rect.x,
            rect.y + (rect.height - track_height) / 2.0,
            rect.width,
            track_height,
        );
        ctx.draw_rect(track_rect, style.border_color);

        // Draw filled portion
        let fill_ratio = (self.value - self.min_value) / (self.max_value - self.min_value);
        let fill_width = rect.width * fill_ratio;
        let fill_rect = Rect::new(rect.x, track_rect.y, fill_width, track_height);
        ctx.draw_rect(fill_rect, Color::rgb(0.3, 0.5, 0.8));

        // Draw thumb
        let thumb_x = rect.x + fill_width - thumb_width / 2.0;
        let thumb_rect = Rect::new(thumb_x, rect.y, thumb_width, rect.height);
        ctx.draw_rect(thumb_rect, style.foreground_color);
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let rect = self.bounds();
        let track_height = self.track_height;
        let thumb_width = self.thumb_width;

        match event {
            MouseEvent::Pressed { x, y, button: MouseButton::Left, .. } => {
                if rect.contains_point(*x, *y) {
                    self.set_state(WidgetState::Pressed);
                    let fill_ratio = ((*x - rect.x) / rect.width).clamp(0.0, 1.0);
                    let new_value = self.min_value + (self.max_value - self.min_value) * fill_ratio;
                    let stepped = (new_value / self.step).round() * self.step;
                    self.value = stepped.clamp(self.min_value, self.max_value);
                    if let Some(ref cb) = self.on_change {
                        cb(self, self.value);
                    }
                    return true;
                }
                false
            }
            MouseEvent::Moved { x, y, .. } => {
                let hovered = rect.contains_point(*x, *y);
                if hovered && self.state() != WidgetState::Pressed {
                    self.set_state(WidgetState::Hovered);
                } else if !hovered && self.state() != WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                }
                hovered
            }
            MouseEvent::Released { .. } => {
                if self.state() == WidgetState::Pressed {
                    self.set_state(WidgetState::Normal);
                }
                false
            }
            MouseEvent::Wheel { delta } => {
                let wheel_delta = -delta * (self.max_value - self.min_value) / 100.0;
                let stepped = ((self.value + wheel_delta) / self.step).round() * self.step;
                self.value = stepped.clamp(self.min_value, self.max_value);
                if let Some(ref cb) = self.on_change {
                    cb(self, self.value);
                }
                true
            }
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Text input widget
pub struct TextInput {
    base: BaseWidget,
    text: String,
    placeholder: String,
    cursor_pos: usize,
    selection_start: Option<usize>,
    selection_end: Option<usize>,
    multiline: bool,
    max_length: Option<usize>,
    on_change: Option<Arc<dyn Fn(&mut TextInput, &str) + Send + Sync>>,
}

impl TextInput {
    pub fn new(x: f32, y: f32, width: f32) -> Self {
        TextInput {
            base: BaseWidget::new(x, y, width, 32.0),
            text: String::new(),
            placeholder: String::new(),
            cursor_pos: 0,
            selection_start: None,
            selection_end: None,
            multiline: false,
            max_length: None,
            on_change: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: &str) {
        if let Some(max) = self.max_length {
            self.text = text.chars().take(max).collect();
        } else {
            self.text = text.to_string();
        }
        self.cursor_pos = self.text.len().min(self.cursor_pos);
    }

    pub fn set_placeholder(&mut self, placeholder: &str) {
        self.placeholder = placeholder.to_string();
    }

    pub fn set_multiline(&mut self, multiline: bool) {
        self.multiline = multiline;
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor_pos = 0;
        self.selection_start = None;
        self.selection_end = None;
    }

    pub fn insert_text(&mut self, text: &str) {
        if let Some(max) = self.max_length {
            let remaining = max.saturating_sub(self.text.len());
            let to_insert: String = text.chars().take(remaining).collect();
            self.text.insert_str(self.cursor_pos, &to_insert);
            self.cursor_pos += to_insert.len();
        } else {
            self.text.insert_str(self.cursor_pos, text);
            self.cursor_pos += text.len();
        }
    }

    pub fn delete_selection(&mut self) {
        if let (Some(start), Some(end)) = (self.selection_start, self.selection_end) {
            let start = start.min(end);
            let end = start.max(end);
            self.text.drain(start..end);
            self.cursor_pos = start;
            self.selection_start = None;
            self.selection_end = None;
        }
    }
}

impl Widget for TextInput {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn update(&mut self, dt: f32) {
        self.base.update(dt);
    }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw background
        let bg_color = match self.state() {
            WidgetState::Focused => style.hover_background,
            _ => style.background_color,
        };
        ctx.draw_rect(rect, bg_color);

        // Draw text or placeholder
        let display_text = if self.text.is_empty() {
            &self.placeholder
        } else {
            &self.text
        };

        let text_color = if self.text.is_empty() {
            Color::GRAY
        } else {
            style.text_color
        };

        ctx.draw_text(
            display_text,
            Vec2::new(rect.x + style.padding, rect.y + style.padding),
            text_color,
        );

        // Draw cursor
        if self.state() == WidgetState::Focused {
            let cursor_x = rect.x + style.padding + self.cursor_pos as f32 * style.font_size * 0.6;
            let cursor_rect = Rect::new(cursor_x, rect.y + style.padding, 2.0, style.font_size);
            ctx.draw_rect(cursor_rect, Color::WHITE);
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let rect = self.bounds();
        let pos = match event {
            MouseEvent::Moved { x, y } => Vec2::new(*x, *y),
            MouseEvent::Pressed { x, y, .. } => Vec2::new(*x, *y),
            MouseEvent::Released { x, y, .. } => Vec2::new(*x, *y),
            _ => return false,
        };

        match event {
            MouseEvent::Pressed { button: MouseButton::Left, .. } => {
                if rect.contains_point(pos.x, pos.y) {
                    self.set_state(WidgetState::Focused);
                    let rel_x = pos.x - rect.x - self.base.style.padding;
                    self.cursor_pos = ((rel_x / (self.base.style.font_size * 0.6)) as usize)
                        .min(self.text.len());
                    return true;
                }
                false
            }
            MouseEvent::Moved { .. } => {
                rect.contains_point(pos.x, pos.y)
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, event: &KeyboardEvent) -> bool {
        if self.state() != WidgetState::Focused {
            return false;
        }

        match event {
            KeyboardEvent::Character(c) => {
                if !c.is_control() {
                    self.insert_text(&c.to_string());
                    if let Some(ref cb) = self.on_change {
                        cb(self, &self.text);
                    }
                }
                true
            }
            KeyboardEvent::Pressed { key, .. } => {
                match key {
                    KeyCode::Backspace => {
                        if self.selection_start.is_some() {
                            self.delete_selection();
                        } else if self.cursor_pos > 0 {
                            self.cursor_pos -= 1;
                            self.text.remove(self.cursor_pos);
                        }
                        true
                    }
                    KeyCode::Delete => {
                        if self.cursor_pos < self.text.len() {
                            self.text.remove(self.cursor_pos);
                        }
                        true
                    }
                    KeyCode::ArrowLeft => {
                        if self.cursor_pos > 0 {
                            self.cursor_pos -= 1;
                        }
                        true
                    }
                    KeyCode::ArrowRight => {
                        if self.cursor_pos < self.text.len() {
                            self.cursor_pos += 1;
                        }
                        true
                    }
                    KeyCode::Home => {
                        self.cursor_pos = 0;
                        true
                    }
                    KeyCode::End => {
                        self.cursor_pos = self.text.len();
                        true
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

/// Progress bar widget
pub struct ProgressBar {
    base: BaseWidget,
    value: f32,
    min_value: f32,
    max_value: f32,
    vertical: bool,
}

impl ProgressBar {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        ProgressBar {
            base: BaseWidget::new(x, y, width, height),
            value: 0.0,
            min_value: 0.0,
            max_value: 100.0,
            vertical: false,
        }
    }

    pub fn set_value(&mut self, value: f32) {
        self.value = value.clamp(self.min_value, self.max_value);
    }

    pub fn value(&self) -> f32 {
        self.value
    }

    pub fn set_range(&mut self, min: f32, max: f32) {
        self.min_value = min;
        self.max_value = max;
    }
}

impl Widget for ProgressBar {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw background
        ctx.draw_rect(rect, style.border_color);

        // Draw fill
        let fill_ratio = (self.value - self.min_value) / (self.max_value - self.min_value);
        let fill = if self.vertical {
            let height = rect.height * fill_ratio;
            Rect::new(rect.x, rect.bottom() - height, rect.width, height)
        } else {
            let width = rect.width * fill_ratio;
            Rect::new(rect.x, rect.y, width, rect.height)
        };

        let fill_color = if fill_ratio > 0.8 {
            Color::GREEN
        } else if fill_ratio > 0.5 {
            Color::YELLOW
        } else {
            Color::rgb(0.3, 0.5, 0.8)
        };

        ctx.draw_rect(fill, fill_color);
    }

    fn handle_mouse_event(&mut self, _event: &MouseEvent) -> bool { false }
    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Scroll view widget
pub struct ScrollView {
    base: BaseWidget,
    content_width: f32,
    content_height: f32,
    scroll_x: f32,
    scroll_y: f32,
    show_horizontal: bool,
    show_vertical: bool,
}

impl ScrollView {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        ScrollView {
            base: BaseWidget::new(x, y, width, height),
            content_width: width,
            content_height: height,
            scroll_x: 0.0,
            scroll_y: 0.0,
            show_horizontal: true,
            show_vertical: true,
        }
    }

    pub fn set_content_size(&mut self, width: f32, height: f32) {
        self.content_width = width;
        self.content_height = height;
    }

    pub fn scroll_to(&mut self, x: f32, y: f32) {
        let rect = self.bounds();
        self.scroll_x = x.clamp(0.0, (self.content_width - rect.width).max(0.0));
        self.scroll_y = y.clamp(0.0, (self.content_height - rect.height).max(0.0));
    }
}

impl Widget for ScrollView {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw background
        ctx.draw_rect(rect, style.background_color);

        // Draw scrollbars if needed
        if self.show_vertical && self.content_height > rect.height {
            let bar_height = rect.height * rect.height / self.content_height;
            let bar_y = rect.y + (self.scroll_y / self.content_height) * rect.height;
            let scrollbar = Rect::new(rect.right() - 8.0, bar_y, 8.0, bar_height);
            ctx.draw_rect(scrollbar, style.border_color);
        }

        if self.show_horizontal && self.content_width > rect.width {
            let bar_width = rect.width * rect.width / self.content_width;
            let bar_x = rect.x + (self.scroll_x / self.content_width) * rect.width;
            let scrollbar = Rect::new(bar_x, rect.bottom() - 8.0, bar_width, 8.0);
            ctx.draw_rect(scrollbar, style.border_color);
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        let rect = self.bounds();

        match event {
            MouseEvent::Wheel { delta } => {
                if rect.contains_point(0.0, 0.0) {
                    self.scroll_y = (self.scroll_y + delta * 20.0)
                        .clamp(0.0, (self.content_height - rect.height).max(0.0));
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Dropdown/Select widget
pub struct Dropdown {
    base: BaseWidget,
    options: Vec<String>,
    selected_index: Option<usize>,
    is_open: bool,
    on_change: Option<Arc<dyn Fn(&mut Dropdown, usize) + Send + Sync>>,
}

impl Dropdown {
    pub fn new(x: f32, y: f32, width: f32) -> Self {
        Dropdown {
            base: BaseWidget::new(x, y, width, 32.0),
            options: Vec::new(),
            selected_index: None,
            is_open: false,
            on_change: None,
        }
    }

    pub fn add_option(&mut self, option: &str) {
        self.options.push(option.to_string());
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    pub fn selected_text(&self) -> Option<&str> {
        self.selected_index.map(|i| self.options[i].as_str())
    }

    pub fn set_selected(&mut self, index: usize) {
        if index < self.options.len() {
            self.selected_index = Some(index);
            if let Some(ref cb) = self.on_change {
                cb(self, index);
            }
        }
    }

    pub fn clear(&mut self) {
        self.options.clear();
        self.selected_index = None;
    }
}

impl Widget for Dropdown {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw background
        ctx.draw_rect(rect, style.background_color);

        // Draw selected text
        if let Some(idx) = self.selected_index {
            ctx.draw_text(
                &self.options[idx],
                Vec2::new(rect.x + style.padding, rect.y + style.padding),
                style.text_color,
            );
        }

        // Draw dropdown arrow
        let arrow_rect = Rect::new(rect.right() - 20.0, rect.y + 8.0, 12.0, 16.0);
        ctx.draw_rect(arrow_rect, style.foreground_color);

        // Draw options if open
        if self.is_open {
            let option_height = 28.0;
            for (i, option) in self.options.iter().enumerate() {
                let opt_rect = Rect::new(
                    rect.x,
                    rect.bottom() + i as f32 * option_height,
                    rect.width,
                    option_height,
                );
                let bg = if Some(i) == self.selected_index {
                    Color::rgb(0.3, 0.5, 0.8)
                } else {
                    style.background_color
                };
                ctx.draw_rect(opt_rect, bg);
                ctx.draw_text(
                    option,
                    Vec2::new(opt_rect.x + style.padding, opt_rect.y + 4.0),
                    style.text_color,
                );
            }
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let rect = self.bounds();

        match event {
            MouseEvent::Pressed { x, y, button: MouseButton::Left, .. } => {
                if rect.contains_point(*x, *y) {
                    self.is_open = !self.is_open;
                    return true;
                }
                
                if self.is_open {
                    let option_height = 28.0;
                    for (i, _) in self.options.iter().enumerate() {
                        let opt_rect = Rect::new(
                            rect.x,
                            rect.bottom() + i as f32 * option_height,
                            rect.width,
                            option_height,
                        );
                        if opt_rect.contains_point(*x, *y) {
                            self.set_selected(i);
                            self.is_open = false;
                            return true;
                        }
                    }
                    self.is_open = false;
                }
                false
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Tab view widget
pub struct TabView {
    base: BaseWidget,
    tabs: Vec<String>,
    selected_index: usize,
    tab_height: f32,
    panels: Vec<Box<dyn Widget>>,
}

impl TabView {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        TabView {
            base: BaseWidget::new(x, y, width, height),
            tabs: Vec::new(),
            selected_index: 0,
            tab_height: 32.0,
            panels: Vec::new(),
        }
    }

    pub fn add_tab(&mut self, name: &str, panel: Box<dyn Widget>) {
        self.tabs.push(name.to_string());
        self.panels.push(panel);
    }

    pub fn select_tab(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.selected_index = index;
        }
    }
}

impl Widget for TabView {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;
        let tab_width = rect.width / self.tabs.len() as f32;

        // Draw tab bar background
        ctx.draw_rect(
            Rect::new(rect.x, rect.y, rect.width, self.tab_height),
            style.border_color,
        );

        // Draw tabs
        for (i, tab) in self.tabs.iter().enumerate() {
            let tab_rect = Rect::new(
                rect.x + i as f32 * tab_width,
                rect.y,
                tab_width,
                self.tab_height,
            );

            let bg = if i == self.selected_index {
                style.background_color
            } else {
                Color::rgb(0.15, 0.15, 0.2)
            };
            ctx.draw_rect(tab_rect, bg);
            ctx.draw_text(
                tab,
                Vec2::new(tab_rect.x + 8.0, tab_rect.y + 6.0),
                style.text_color,
            );
        }

        // Draw selected panel
        if let Some(ref panel) = self.panels.get(self.selected_index) {
            let panel_rect = Rect::new(
                rect.x,
                rect.y + self.tab_height,
                rect.width,
                rect.height - self.tab_height,
            );
            // Draw panel would call panel.draw() with adjusted context
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let rect = self.bounds();
        let tab_width = rect.width / self.tabs.len() as f32;

        match event {
            MouseEvent::Pressed { x, y, button: MouseButton::Left, .. } => {
                let tab_bar = Rect::new(rect.x, rect.y, rect.width, self.tab_height);
                if tab_bar.contains_point(*x, *y) {
                    let index = ((*x - rect.x) / tab_width) as usize;
                    if index < self.tabs.len() {
                        self.select_tab(index);
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Layout trait for container widgets
pub trait Layout {
    fn layout(&mut self, bounds: Rect);
    fn measure(&self, constraints: Constraints) -> Vec2;
}

/// Layout constraints
#[derive(Debug, Clone, Copy)]
pub struct Constraints {
    pub min_width: f32,
    pub min_height: f32,
    pub max_width: f32,
    pub max_height: f32,
}

impl Default for Constraints {
    fn default() -> Self {
        Constraints {
            min_width: 0.0,
            min_height: 0.0,
            max_width: f32::INFINITY,
            max_height: f32::INFINITY,
        }
    }
}

/// Flexbox layout direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDirection {
    Row,
    Column,
}

impl Default for FlexDirection {
    fn default() -> Self {
        FlexDirection::Row
    }
}

/// Justify content alignment
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JustifyContent {
    FlexStart,
    Center,
    FlexEnd,
    SpaceBetween,
    SpaceAround,
}

impl Default for JustifyContent {
    fn default() -> Self {
        JustifyContent::FlexStart
    }
}

/// Align items
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignItems {
    FlexStart,
    Center,
    FlexEnd,
    Stretch,
}

impl Default for AlignItems {
    fn default() -> Self {
        AlignItems::Stretch
    }
}

/// Flexbox layout container
pub struct FlexboxLayout {
    pub direction: FlexDirection,
    pub justify: JustifyContent,
    pub align: AlignItems,
    pub gap: f32,
    pub wrap: bool,
    pub padding: f32,
}

impl FlexboxLayout {
    pub fn new() -> Self {
        FlexboxLayout {
            direction: FlexDirection::Row,
            justify: JustifyContent::FlexStart,
            align: AlignItems::Stretch,
            gap: 0.0,
            wrap: false,
            padding: 0.0,
        }
    }

    pub fn with_direction(mut self, direction: FlexDirection) -> Self {
        self.direction = direction;
        self
    }

    pub fn with_gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }
}

impl Default for FlexboxLayout {
    fn default() -> Self {
        Self::new()
    }
}

impl Layout for FlexboxLayout {
    fn layout(&mut self, bounds: Rect) {
        // Layout children based on flexbox rules
    }

    fn measure(&self, constraints: Constraints) -> Vec2 {
        Vec2::new(constraints.min_width, constraints.min_height)
    }
}

/// Grid layout container
pub struct GridLayout {
    pub rows: usize,
    pub cols: usize,
    pub row_heights: Vec<f32>,
    pub col_widths: Vec<f32>,
    pub gap: f32,
}

impl GridLayout {
    pub fn new(rows: usize, cols: usize) -> Self {
        GridLayout {
            rows,
            cols,
            row_heights: vec![32.0; rows],
            col_widths: vec![100.0; cols],
            gap: 4.0,
        }
    }

    pub fn set_row_height(&mut self, row: usize, height: f32) {
        if row < self.rows {
            self.row_heights[row] = height;
        }
    }

    pub fn set_col_width(&mut self, col: usize, width: f32) {
        if col < self.cols {
            self.col_widths[col] = width;
        }
    }
}

impl Layout for GridLayout {
    fn layout(&mut self, bounds: Rect) {
        // Layout children in grid
    }

    fn measure(&self, constraints: Constraints) -> Vec2 {
        let total_gap_x = (self.cols.saturating_sub(1)) as f32 * self.gap;
        let total_gap_y = (self.rows.saturating_sub(1)) as f32 * self.gap;
        let width: f32 = self.col_widths.iter().sum();
        let height: f32 = self.row_heights.iter().sum();
        Vec2::new(width + total_gap_x, height + total_gap_y)
    }
}

/// Context menu widget
pub struct ContextMenu {
    base: BaseWidget,
    items: Vec<MenuItem>,
    is_open: bool,
}

#[derive(Debug, Clone)]
pub struct MenuItem {
    pub label: String,
    pub shortcut: Option<String>,
    pub enabled: bool,
    pub on_click: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl ContextMenu {
    pub fn new() -> Self {
        ContextMenu {
            base: BaseWidget::new(0.0, 0.0, 150.0, 32.0),
            items: Vec::new(),
            is_open: false,
        }
    }

    pub fn add_item(&mut self, item: MenuItem) {
        self.items.push(item);
    }
}

impl Widget for ContextMenu {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible || !self.is_open {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;
        let item_height = 28.0;

        // Draw background
        ctx.draw_rect(rect, style.background_color);

        // Draw items
        for (i, item) in self.items.iter().enumerate() {
            let item_rect = Rect::new(
                rect.x,
                rect.y + i as f32 * item_height,
                rect.width,
                item_height,
            );
            
            let bg = if item.enabled {
                style.background_color
            } else {
                Color::GRAY
            };
            ctx.draw_rect(item_rect, bg);
            ctx.draw_text(&item.label, Vec2::new(item_rect.x + 8.0, item_rect.y + 4.0), style.text_color);
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        match event {
            MouseEvent::Pressed { x, y, button: MouseButton::Right, .. } => {
                self.base.set_position(*x, *y);
                self.is_open = true;
                true
            }
            MouseEvent::Pressed { button: MouseButton::Left, .. } => {
                self.is_open = false;
                false
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

impl Default for ContextMenu {
    fn default() -> Self {
        Self::new()
    }
}

/// Modal/Dialog widget
pub struct Modal {
    base: BaseWidget,
    title: String,
    content: Option<Box<dyn Widget>>,
    close_button: Option<Box<dyn Widget>>,
    backdrop_color: Color,
}

impl Modal {
    pub fn new(title: &str) -> Self {
        Modal {
            base: BaseWidget::new(0.0, 0.0, 400.0, 300.0),
            title: title.to_string(),
            content: None,
            close_button: None,
            backdrop_color: Color::rgba(0.0, 0.0, 0.0, 0.5),
        }
    }

    pub fn set_content(&mut self, content: Box<dyn Widget>) {
        self.content = Some(content);
    }
}

impl Widget for Modal {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let style = &self.base.style;
        
        // Draw backdrop
        ctx.draw_rect(
            Rect::new(0.0, 0.0, 10000.0, 10000.0),
            self.backdrop_color,
        );

        // Draw dialog
        let rect = self.bounds();
        ctx.draw_rect(rect, style.background_color);
        ctx.draw_text(
            &self.title,
            Vec2::new(rect.x + 16.0, rect.y + 16.0),
            style.text_color,
        );
    }

    fn handle_mouse_event(&mut self, _event: &MouseEvent) -> bool { false }
    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Color picker widget
pub struct ColorPicker {
    base: BaseWidget,
    hue: f32,
    saturation: f32,
    value: f32,
    on_change: Option<Arc<dyn Fn(&mut ColorPicker, Color) + Send + Sync>>,
}

impl ColorPicker {
    pub fn new(x: f32, y: f32) -> Self {
        ColorPicker {
            base: BaseWidget::new(x, y, 256.0, 300.0),
            hue: 0.0,
            saturation: 1.0,
            value: 1.0,
            on_change: None,
        }
    }

    pub fn color(&self) -> Color {
        // HSV to RGB conversion
        let h = self.hue;
        let s = self.saturation;
        let v = self.value;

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

        Color::rgb(r + m, g + m, b + m)
    }

    pub fn set_color(&mut self, color: Color) {
        // RGB to HSV conversion
        let r = color.r;
        let g = color.g;
        let b = color.b;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;

        self.value = max;

        if delta == 0.0 {
            self.hue = 0.0;
        } else if max == r {
            self.hue = 60.0 * (((g - b) / delta) % 6.0);
        } else if max == g {
            self.hue = 60.0 * ((b - r) / delta + 2.0);
        } else {
            self.hue = 60.0 * ((r - g) / delta + 4.0);
        }

        if max == 0.0 {
            self.saturation = 0.0;
        } else {
            self.saturation = delta / max;
        }
    }
}

impl Widget for ColorPicker {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;

        // Draw color preview
        let preview_rect = Rect::new(rect.x, rect.y, rect.width, 40.0);
        ctx.draw_rect(preview_rect, self.color());

        // Draw hue bar
        let hue_rect = Rect::new(rect.x, rect.y + 50.0, rect.width, 20.0);
        ctx.draw_rect(hue_rect, style.background_color);

        // Draw saturation/value picker
        let sv_rect = Rect::new(rect.x, rect.y + 80.0, rect.width, rect.width);
        ctx.draw_rect(sv_rect, style.background_color);
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        let rect = self.bounds();

        match event {
            MouseEvent::Pressed { x, y, button: MouseButton::Left, .. } => {
                let sv_rect = Rect::new(rect.x, rect.y + 80.0, rect.width, rect.width);
                if sv_rect.contains_point(*x, *y) {
                    let rel_x = (*x - sv_rect.x) / sv_rect.width;
                    let rel_y = (*y - sv_rect.y) / sv_rect.height;
                    self.saturation = rel_x;
                    self.value = 1.0 - rel_y;
                    return true;
                }
                false
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

/// Tree view node
#[derive(Debug, Clone)]
pub struct TreeNode {
    pub label: String,
    pub expanded: bool,
    pub children: Vec<TreeNode>,
    pub depth: usize,
}

impl TreeNode {
    pub fn new(label: &str) -> Self {
        TreeNode {
            label: label.to_string(),
            expanded: false,
            children: Vec::new(),
            depth: 0,
        }
    }

    pub fn add_child(&mut self, child: TreeNode) {
        self.children.push(child);
    }
}

/// Tree view widget
pub struct TreeView {
    base: BaseWidget,
    root: Vec<TreeNode>,
    selected: Option<(usize, usize)>,
    on_select: Option<Arc<dyn Fn(&TreeNode) + Send + Sync>>,
}

impl TreeView {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        TreeView {
            base: BaseWidget::new(x, y, width, height),
            root: Vec::new(),
            selected: None,
            on_select: None,
        }
    }

    pub fn add_root(&mut self, node: TreeNode) {
        self.root.push(node);
    }

    pub fn clear(&mut self) {
        self.root.clear();
        self.selected = None;
    }
}

impl Widget for TreeView {
    fn id(&self) -> WidgetId { self.base.id() }
    fn bounds(&self) -> Rect { self.base.bounds() }
    fn set_position(&mut self, x: f32, y: f32) { self.base.set_position(x, y); }
    fn set_size(&mut self, width: f32, height: f32) { self.base.set_size(width, height); }
    fn state(&self) -> WidgetState { self.base.state() }
    fn set_state(&mut self, state: WidgetState) { self.base.set_state(state); }
    fn is_enabled(&self) -> bool { self.base.is_enabled() }
    fn set_enabled(&mut self, enabled: bool) { self.base.set_enabled(enabled); }
    fn is_visible(&self) -> bool { self.base.is_visible() }
    fn set_visible(&mut self, visible: bool) { self.base.set_visible(visible); }

    fn draw(&self, ctx: &mut WidgetRenderContext) {
        if !self.visible {
            return;
        }

        let rect = self.bounds();
        let style = &self.base.style;
        let item_height = 24.0;

        ctx.draw_rect(rect, style.background_color);

        let mut y = rect.y;
        for node in &self.root {
            self.draw_node(ctx, node, rect.x, &mut y, item_height, style);
        }
    }

    fn handle_mouse_event(&mut self, event: &MouseEvent) -> bool {
        if !self.enabled {
            return false;
        }

        match event {
            MouseEvent::Pressed { x, y, button: MouseButton::Left, .. } => {
                // Handle selection
                true
            }
            _ => false,
        }
    }

    fn handle_keyboard_event(&mut self, _event: &KeyboardEvent) -> bool { false }
}

impl TreeView {
    fn draw_node(&self, ctx: &mut WidgetRenderContext, node: &TreeNode, x: f32, y: &mut f32, item_height: f32, style: &WidgetStyle) {
        let node_x = x + node.depth as f32 * 16.0;
        let node_rect = Rect::new(node_x, *y, 200.0, item_height);
        ctx.draw_text(&node.label, Vec2::new(node_x, *y), style.text_color);
        *y += item_height;

        if node.expanded {
            for child in &node.children {
                self.draw_node(ctx, child, x, y, item_height, style);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_creation() {
        let mut button = Button::new(10.0, 10.0, 100.0, 32.0, "Click me");
        assert_eq!(button.text(), "Click me");
        assert!(button.is_enabled());
    }

    #[test]
    fn test_slider_value() {
        let mut slider = Slider::new(0.0, 0.0, 200.0, 0.0, 100.0, 50.0);
        assert!((slider.value() - 50.0).abs() < 0.01);
        slider.set_value(75.0);
        assert!((slider.value() - 75.0).abs() < 0.01);
    }

    #[test]
    fn test_checkbox_toggle() {
        let mut checkbox = Checkbox::new(0.0, 0.0, "Option");
        assert!(!checkbox.is_checked());
        checkbox.toggle();
        assert!(checkbox.is_checked());
    }

    #[test]
    fn test_text_input() {
        let mut input = TextInput::new(0.0, 0.0, 200.0);
        input.insert_text("Hello");
        assert_eq!(input.text(), "Hello");
    }

    #[test]
    fn test_color_picker() {
        let mut picker = ColorPicker::new(0.0, 0.0);
        picker.set_color(Color::RED);
        let color = picker.color();
        assert!((color.r - 1.0).abs() < 0.01);
    }
}
