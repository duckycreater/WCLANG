//! Window management with winit
//! Phase 8: GUI Framework

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::event::{
    AxisId, DeviceId, ElementState, Event, MouseButton as WinitMouseButton,
    MouseScrollDelta as WinitMouseScrollDelta, TouchPhase,
};
use winit::event_loop::{ControlFlow, EventLoop, EventLoopBuilder};
use winit::monitor::MonitorHandle;
use winit::window::{
    BorderColor, CursorGrabMode, CursorIcon, Fullscreen, Icon, ResizeDirection,
    Theme, WindowAttributes, WindowId,
};

use crate::gui::input::{GamepadAxis, GamepadButton, InputEvent, InputManager, MouseButton, MouseScrollDelta, VirtualKey};
use crate::gui::rendering::Renderer;

/// Window configuration
#[derive(Debug, Clone)]
pub struct WindowConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub min_width: Option<u32>,
    pub min_height: Option<u32>,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub resizable: bool,
    pub decorations: bool,
    pub transparent: bool,
    pub always_on_top: bool,
    pub vsync: bool,
    pub fullscreen: bool,
    pub maximized: bool,
    pub visible: bool,
    pub focused: bool,
    pub icon: Option<PathBuf>,
}

impl Default for WindowConfig {
    fn default() -> Self {
        WindowConfig {
            title: "WClang".to_string(),
            width: 1280,
            height: 720,
            min_width: None,
            min_height: None,
            max_width: None,
            max_height: None,
            x: None,
            y: None,
            resizable: true,
            decorations: true,
            transparent: false,
            always_on_top: false,
            vsync: true,
            fullscreen: false,
            maximized: false,
            visible: true,
            focused: true,
            icon: None,
        }
    }
}

/// Window state flags
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Minimized,
    Maximized,
    Fullscreen,
    FullscreenBorderless,
}

/// Window event types
#[derive(Debug, Clone)]
pub enum WindowEvent {
    Resized { width: u32, height: u32 },
    Moved { x: i32, y: i32 },
    CloseRequested,
    Destroyed,
    Focused(bool),
    Unfocused,
    Minimized,
    Maximized,
    Restored,
    ScaleFactorChanged { scale_factor: f64, new_size: (u32, u32) },
    ThemeChanged(Theme),
    DroppedFile(PathBuf),
    HoveredFile(PathBuf),
    HoveredFileCancelled,
}

/// Input event types (mirror from input module for window events)
#[derive(Debug, Clone)]
pub enum WindowInputEvent {
    CursorMoved { x: f64, y: f64 },
    CursorEntered,
    CursorLeft,
    MouseInput { button: MouseButton, state: ElementState },
    MouseWheel { delta: MouseScrollDelta },
    Touch(TouchEvent),
    KeyboardInput { key: VirtualKey, state: ElementState, modifiers: Modifiers },
    ReceivedCharacter(char),
    ImePreedit { text: String, cursor: usize },
    ImeCommit { text: String },
}

/// Touch event data
#[derive(Debug, Clone)]
pub struct TouchEvent {
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub phase: TouchPhase,
}

/// Keyboard modifiers state
#[derive(Debug, Clone, Copy, Default)]
pub struct Modifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub super_key: bool,
    pub caps_lock: bool,
    pub num_lock: bool,
    pub scroll_lock: bool,
}

impl Modifiers {
    pub fn is_empty(&self) -> bool {
        !self.shift && !self.ctrl && !self.alt && !self.super_key
    }
}

impl From<winit::event::ModifiersState> for Modifiers {
    fn from(state: winit::event::ModifiersState) -> Self {
        Modifiers {
            shift: state.shift(),
            ctrl: state.ctrl(),
            alt: state.alt(),
            super_key: state.super_(),
            caps_lock: state.caps_lock(),
            num_lock: state.num_lock(),
            scroll_lock: state.scroll_lock(),
        }
    }
}

/// User event types for the event loop
#[derive(Debug, Clone)]
pub enum UserEvent {
    Custom(Vec<u8>),
    Update,
    Render,
    GamepadEvent(GamepadEventType),
    ClipboardPaste(String),
}

#[derive(Debug, Clone)]
pub enum GamepadEventType {
    Connected { gamepad_id: usize },
    Disconnected { gamepad_id: usize },
    ButtonPressed { gamepad_id: usize, button: GamepadButton, value: f32 },
    ButtonReleased { gamepad_id: usize, button: GamepadButton },
    AxisMoved { gamepad_id: usize, axis: GamepadAxis, value: f32 },
}

/// Core window wrapper
pub struct Window {
    inner: winit::window::Window,
    event_loop: EventLoop<UserEvent>,
    config: WindowConfig,
    state: WindowState,
    scale_factor: f64,
    mouse_position: (f64, f64),
    mouse_inside: bool,
    input_manager: Arc<Mutex<InputManager>>,
    renderer: Arc<Mutex<Option<Renderer>>>,
    running: bool,
    frame_time: Duration,
    last_frame: Instant,
}

/// Window handle for sharing
pub struct WindowHandle {
    window: Arc<Mutex<Option<winit::window::Window>>>,
    id: WindowId,
}

impl Window {
    /// Create a new window with the given configuration
    pub fn new(config: WindowConfig) -> Result<Self, winit::error::OsError> {
        let event_loop = EventLoopBuilder::with_user_event().build()?;
        
        let mut window_attrs = WindowAttributes::default()
            .with_title(&config.title)
            .with_inner_size(winit::dpi::PhysicalSize::new(config.width, config.height))
            .with_resizable(config.resizable)
            .with_decorations(config.decorations)
            .with_transparent(config.transparent)
            .with_always_on_top(config.always_on_top)
            .with_visible(config.visible);

        // Set min/max size constraints
        if let (Some(min_w), Some(min_h)) = (config.min_width, config.min_height) {
            window_attrs = window_attrs.with_min_inner_size(winit::dpi::PhysicalSize::new(min_w, min_h));
        }
        if let (Some(max_w), Some(max_h)) = (config.max_width, config.max_height) {
            window_attrs = window_attrs.with_max_inner_size(winit::dpi::PhysicalSize::new(max_w, max_h));
        }

        // Set initial position
        if let (Some(x), Some(y)) = (config.x, config.y) {
            window_attrs = window_attrs.with_position(winit::dpi::PhysicalPosition::new(x, y));
        }

        // Load icon if specified
        if let Some(icon_path) = &config.icon {
            if let Ok(icon) = load_icon(icon_path) {
                window_attrs = window_attrs.with_window_icon(Some(icon));
            }
        }

        let window = event_loop.create_window(window_attrs)?;
        let scale_factor = window.scale_factor();
        
        // Apply initial state
        if config.maximized {
            window.maximize().ok();
        }

        Ok(Window {
            inner: window,
            event_loop,
            config,
            state: WindowState::Normal,
            scale_factor,
            mouse_position: (0.0, 0.0),
            mouse_inside: false,
            input_manager: Arc::new(Mutex::new(InputManager::new())),
            renderer: Arc::new(Mutex::new(None)),
            running: false,
            frame_time: Duration::from_millis(16),
            last_frame: Instant::now(),
        })
    }

    /// Run the window event loop with callbacks
    pub fn run<E: EventHandler + 'static>(mut self, mut event_handler: E) {
        self.running = true;
        let window_handle = WindowHandle {
            window: Arc::new(Mutex::new(Some(self.inner.clone()))),
            id: self.inner.id(),
        };

        let input_manager = self.input_manager.clone();
        let scale_factor = self.scale_factor;

        self.event_loop.run(move |event, target| {
            match event {
                Event::WindowEvent { window_id, event } => {
                    if window_id != window_handle.id {
                        return;
                    }

                    let mut input = input_manager.lock().unwrap();
                    
                    match event {
                        winit::event::WindowEvent::Resized(size) => {
                            event_handler.on_window_event(WindowEvent::Resized {
                                width: size.width,
                                height: size.height,
                            });
                        }
                        winit::event::WindowEvent::Moved(position) => {
                            event_handler.on_window_event(WindowEvent::Moved {
                                x: position.x,
                                y: position.y,
                            });
                        }
                        winit::event::WindowEvent::CloseRequested => {
                            event_handler.on_window_event(WindowEvent::CloseRequested);
                        }
                        winit::event::WindowEvent::Destroyed => {
                            event_handler.on_window_event(WindowEvent::Destroyed);
                        }
                        winit::event::WindowEvent::Focused(focused) => {
                            if focused {
                                event_handler.on_window_event(WindowEvent::Focused(true));
                            } else {
                                event_handler.on_window_event(WindowEvent::Unfocused);
                            }
                        }
                        winit::event::WindowEvent::MouseInput { device_id, button, state } => {
                            let mouse_btn = MouseButton::from_winit(button);
                            input.handle_event(&InputEvent::MouseButtonDown(mouse_btn));
                            if state == ElementState::Released {
                                input.handle_event(&InputEvent::MouseButtonUp(mouse_btn));
                            }
                            event_handler.on_input_event(WindowInputEvent::MouseInput {
                                button: mouse_btn,
                                state,
                            });
                        }
                        winit::event::WindowEvent::CursorMoved { device_id, position, modifiers } => {
                            let (x, y) = (position.x, position.y);
                            input.handle_event(&InputEvent::MouseMove(x, y));
                            event_handler.on_input_event(WindowInputEvent::CursorMoved { x, y });
                        }
                        winit::event::WindowEvent::CursorEntered { device_id } => {
                            input.handle_event(&InputEvent::MouseEnter);
                            event_handler.on_input_event(WindowInputEvent::CursorEntered);
                        }
                        winit::event::WindowEvent::CursorLeft { device_id } => {
                            input.handle_event(&InputEvent::MouseLeave);
                            event_handler.on_input_event(WindowInputEvent::CursorLeft);
                        }
                        winit::event::WindowEvent::MouseWheel { device_id, delta, phase } => {
                            let scroll_delta = match delta {
                                WinitMouseScrollDelta::LineDelta(x, y) => MouseScrollDelta::LineDelta(x, y),
                                WinitMouseScrollDelta::PixelDelta(pos) => MouseScrollDelta::PixelDelta(pos.x, pos.y),
                            };
                            input.handle_event(&InputEvent::MouseWheel(scroll_delta));
                            event_handler.on_input_event(WindowInputEvent::MouseWheel { delta: scroll_delta });
                        }
                        winit::event::WindowEvent::Touch(touch) => {
                            let phase = match touch.phase {
                                TouchPhase::Started => TouchPhase::Started,
                                TouchPhase::Moved => TouchPhase::Moved,
                                TouchPhase::Ended => TouchPhase::Ended,
                                TouchPhase::Cancelled => TouchPhase::Cancelled,
                            };
                            let touch_event = TouchEvent {
                                id: touch.id,
                                x: touch.position.x,
                                y: touch.position.y,
                                phase,
                            };
                            let input_event = match touch.phase {
                                TouchPhase::Started => InputEvent::TouchStart {
                                    id: touch.id,
                                    x: touch.position.x,
                                    y: touch.position.y,
                                },
                                TouchPhase::Moved => InputEvent::TouchMove {
                                    id: touch.id,
                                    x: touch.position.x,
                                    y: touch.position.y,
                                },
                                _ => return,
                            };
                            input.handle_event(&input_event);
                            event_handler.on_input_event(WindowInputEvent::Touch(touch_event));
                        }
                        winit::event::WindowEvent::KeyboardInput { device_id, input, is_synthetic } => {
                            if let Some(keycode) = input.keycode {
                                if let Some(vkey) = VirtualKey::from_winit_keycode(keycode) {
                                    let state = input.state;
                                    if state == ElementState::Pressed {
                                        input.handle_event(&InputEvent::KeyDown(vkey));
                                    } else {
                                        input.handle_event(&InputEvent::KeyUp(vkey));
                                    }
                                    let modifiers = Modifiers::from(input.modifiers);
                                    event_handler.on_input_event(WindowInputEvent::KeyboardInput {
                                        key: vkey,
                                        state,
                                        modifiers,
                                    });
                                }
                            }
                        }
                        winit::event::WindowEvent::ReceivedCharacter(ch) => {
                            if !ch.is_control() {
                                input.handle_event(&InputEvent::TextInput(ch));
                            }
                            event_handler.on_input_event(WindowInputEvent::ReceivedCharacter(ch));
                        }
                        winit::event::WindowEvent::Ime(ime) => {
                            match ime {
                                winit::event::Ime::Preedit(text, cursor) => {
                                    event_handler.on_input_event(WindowInputEvent::ImePreedit {
                                        text,
                                        cursor,
                                    });
                                }
                                winit::event::Ime::Commit(text) => {
                                    event_handler.on_input_event(WindowInputEvent::ImeCommit {
                                        text,
                                    });
                                }
                            }
                        }
                        winit::event::WindowEvent::ScaleFactorChanged { scale_factor, new_inner_size } => {
                            event_handler.on_window_event(WindowEvent::ScaleFactorChanged {
                                scale_factor,
                                new_size: (new_inner_size.width, new_inner_size.height),
                            });
                        }
                        winit::event::WindowEvent::ThemeChanged(theme) => {
                            event_handler.on_window_event(WindowEvent::ThemeChanged(theme));
                        }
                        winit::event::WindowEvent::DragDropped { paths } => {
                            for path in paths {
                                event_handler.on_window_event(WindowEvent::DroppedFile(path));
                            }
                        }
                        winit::event::WindowEvent::DragOver => {
                            event_handler.on_window_event(WindowEvent::HoveredFileCancelled);
                        }
                        _ => {}
                    }
                }
                Event::DeviceEvent { device_id, event } => {
                    // Gamepad events would be handled here via gilrs
                    if let winit::event::DeviceEvent::Added = event {
                        // Gamepad connected
                    }
                }
                Event::UserEvent(user_event) => {
                    match user_event {
                        UserEvent::Update => {
                            input.lock().unwrap().update();
                            event_handler.on_update(1.0 / 60.0);
                        }
                        UserEvent::Render => {
                            if let Ok(mut renderer_guard) = self.renderer.lock() {
                                if let Some(ref mut renderer) = *renderer_guard {
                                    // event_handler.on_render(&mut RenderContext::new(renderer));
                                }
                            }
                        }
                        UserEvent::GamepadEvent(ge) => {
                            event_handler.on_gamepad_event(ge);
                        }
                        UserEvent::ClipboardPaste(text) => {
                            event_handler.on_clipboard_paste(&text);
                        }
                        UserEvent::Custom(data) => {
                            event_handler.on_custom_event(&data);
                        }
                    }
                }
                Event::RedrawRequested(window_id) => {
                    if window_id == window_handle.id {
                        // Render frame
                        target.set_control_flow(ControlFlow::Wait);
                    }
                }
                Event::RedrawEventsCleared => {
                    // Frame completed
                }
                Event::LoopDestroyed => {
                    // Cleanup
                }
            }

            if self.running {
                target.set_control_flow(ControlFlow::Poll);
            } else {
                target.set_control_flow(ControlFlow::Exit);
            }
        });
    }

    /// Request the window to close
    pub fn close(&mut self) {
        self.running = false;
    }

    /// Set window title
    pub fn set_title(&self, title: &str) {
        self.inner.set_title(title);
    }

    /// Get window title
    pub fn title(&self) -> String {
        self.inner.title()
    }

    /// Set window size
    pub fn set_size(&self, width: u32, height: u32) {
        self.inner
            .set_inner_size(winit::dpi::PhysicalSize::new(width, height));
    }

    /// Get window size
    pub fn size(&self) -> (u32, u32) {
        let size = self.inner.inner_size();
        (size.width, size.height)
    }

    /// Set window position
    pub fn set_position(&self, x: i32, y: i32) {
        self.inner
            .set_position(winit::dpi::PhysicalPosition::new(x, y));
    }

    /// Get window position
    pub fn position(&self) -> (i32, i32) {
        let pos = self.inner.outer_position().unwrap_or_default();
        (pos.x, pos.y)
    }

    /// Minimize the window
    pub fn minimize(&self) {
        self.inner.minimize().ok();
    }

    /// Maximize the window
    pub fn maximize(&self) {
        self.inner.maximize().ok();
    }

    /// Restore the window
    pub fn restore(&self) {
        self.inner.restore().ok();
    }

    /// Set window to fullscreen mode
    pub fn set_fullscreen(&self, fullscreen: bool) {
        if fullscreen {
            self.inner.set_fullscreen(Some(Fullscreen::Borderless(None)));
        } else {
            self.inner.set_fullscreen(None);
        }
    }

    /// Toggle fullscreen
    pub fn toggle_fullscreen(&self) {
        let is_fullscreen = self.inner.fullscreen().is_some();
        self.set_fullscreen(!is_fullscreen);
    }

    /// Set window decorations visibility
    pub fn set_decorations(&self, visible: bool) {
        self.inner.set_decorations(visible);
    }

    /// Set always on top
    pub fn set_always_on_top(&self, always_on_top: bool) {
        self.inner.set_always_on_top(always_on_top).ok();
    }

    /// Set cursor visibility
    pub fn set_cursor_visible(&self, visible: bool) {
        self.inner.set_cursor_visible(visible);
    }

    /// Set cursor icon
    pub fn set_cursor_icon(&self, icon: CursorIcon) {
        self.inner.set_cursor_icon(icon);
    }

    /// Grab/ungrab cursor
    pub fn set_cursor_grab(&self, grab: bool) -> Result<(), String> {
        let mode = if grab {
            CursorGrabMode::Confined
        } else {
            CursorGrabMode::None
        };
        self.inner.set_cursor_grab(mode).map_err(|e| e.to_string())
    }

    /// Set resize constraints
    pub fn set_resize_constraints(&self, min_width: Option<u32>, min_height: Option<u32>, 
                                   max_width: Option<u32>, max_height: Option<u32>) {
        use winit::dpi::Size;
        let min = match (min_width, min_height) {
            (Some(w), Some(h)) => Some(Size::Physical(winit::dpi::PhysicalSize::new(w, h))),
            _ => None,
        };
        let max = match (max_width, max_height) {
            (Some(w), Some(h)) => Some(Size::Physical(winit::dpi::PhysicalSize::new(w, h))),
            _ => None,
        };
        self.inner.set_resize_constraints(winit::window::ResizeConstraints::new(min, max));
    }

    /// Get scale factor
    pub fn scale_factor(&self) -> f64 {
        self.scale_factor
    }

    /// Get window state
    pub fn state(&self) -> WindowState {
        if self.inner.fullscreen().is_some() {
            WindowState::Fullscreen
        } else if self.inner.is_maximized() {
            WindowState::Maximized
        } else if self.inner.is_minimized() {
            WindowState::Minimized
        } else {
            WindowState::Normal
        }
    }

    /// Get primary monitor info
    pub fn current_monitor(&self) -> Option<MonitorHandle> {
        self.inner.current_monitor()
    }

    /// Get available monitors
    pub fn available_monitors(&self) -> impl Iterator<Item = MonitorHandle> {
        self.inner.available_monitors()
    }

    /// Request user attention
    pub fn request_attention(&self) {
        self.inner.request_attention(Some(winit::window::UserAttentionType::Informational));
    }

    /// Set drag region for custom title bar
    pub fn drag_window(&self) -> Result<(), String> {
        self.inner.drag_window().map_err(|e| e.to_string())
    }

    /// Begin resize drag
    pub fn begin_resize_drag(&self, direction: ResizeDirection) -> Result<(), String> {
        self.inner.begin_resize_drag(direction, winit::dpi::PhysicalPosition::new(0, 0))
            .map_err(|e| e.to_string())
    }
}

/// Event handler trait for window events
pub trait EventHandler {
    /// Handle window events
    fn on_window_event(&mut self, event: WindowEvent);
    
    /// Handle input events
    fn on_input_event(&mut self, event: WindowInputEvent);
    
    /// Handle gamepad events
    fn on_gamepad_event(&mut self, event: GamepadEventType);
    
    /// Handle clipboard paste
    fn on_clipboard_paste(&mut self, text: &str);
    
    /// Handle custom user events
    fn on_custom_event(&mut self, data: &[u8]);
    
    /// Called each frame for updates
    fn on_update(&mut self, dt: f64);
}

/// Default event handler implementation
impl EventHandler for () {
    fn on_window_event(&mut self, _event: WindowEvent) {}
    fn on_input_event(&mut self, _event: WindowInputEvent) {}
    fn on_gamepad_event(&mut self, _event: GamepadEventType) {}
    fn on_clipboard_paste(&mut self, _text: &str) {}
    fn on_custom_event(&mut self, _data: &[u8]) {}
    fn on_update(&mut self, _dt: f64) {}
}

/// Load window icon from file
fn load_icon(path: &PathBuf) -> Result<Icon, Box<dyn std::error::Error>> {
    use image::GenericImageView;
    
    let img = image::open(path)?;
    let (width, height) = img.dimensions();
    let rgba = img.to_rgba8().into_raw();
    
    let icon = Icon::from_rgba(rgba, width, height)?;
    Ok(icon)
}

/// Clipboard helper
pub struct Clipboard;

impl Clipboard {
    /// Get text from clipboard
    pub fn get_text() -> Option<String> {
        // Platform-specific clipboard access would go here
        None
    }

    /// Set text to clipboard
    pub fn set_text(_text: &str) -> bool {
        // Platform-specific clipboard access would go here
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_window_config_default() {
        let config = WindowConfig::default();
        assert_eq!(config.title, "WClang");
        assert_eq!(config.width, 1280);
        assert_eq!(config.height, 720);
        assert!(config.resizable);
        assert!(config.decorations);
    }

    #[test]
    fn test_modifiers_from_winit() {
        let winit_mods = winit::event::ModifiersState::SHIFT | winit::event::ModifiersState::CTRL;
        let mods = Modifiers::from(winit_mods);
        assert!(mods.shift);
        assert!(mods.ctrl);
        assert!(!mods.alt);
    }
}
