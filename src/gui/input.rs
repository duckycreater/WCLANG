//! Input handling - keyboard, mouse, gamepad
//! Phase 8: GUI Framework

use std::collections::HashMap;
use std::sync::Arc;
use parking_lot::RwLock;

/// Virtual key code for cross-platform input
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VirtualKey {
    // Keyboard
    Key0, Key1, Key2, Key3, Key4, Key5, Key6, Key7, Key8, Key9,
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    Escape, Tab, CapsLock, Shift, Control, Alt, Super, Menu,
    Enter, Space, Backspace, Delete,
    Left, Right, Up, Down,
    Home, End, PageUp, PageDown, Insert,
    Numpad0, Numpad1, Numpad2, Numpad3, Numpad4,
    Numpad5, Numpad6, Numpad7, Numpad8, Numpad9,
    NumpadAdd, NumpadSubtract, NumpadMultiply, NumpadDivide, NumpadEnter, NumpadDecimal,
    // Mouse
    MouseLeft, MouseRight, MouseMiddle, MouseX1, MouseX2,
    // Gamepad (virtual)
    GamepadUp, GamepadDown, GamepadLeft, GamepadRight,
    GamepadA, GamepadB, GamepadX, GamepadY,
    GamepadStart, GamepadSelect, GamepadL1, GamepadR1, GamepadL2, GamepadR2,
    GamepadL3, GamepadR3,
    // Custom actions
    Custom(u32),
}

impl VirtualKey {
    pub fn from_winit_keycode(code: winit::event::KeyCode) -> Option<Self> {
        use winit::event::KeyCode::*;
        Some(match code {
            Key0 => VirtualKey::Key0, Key1 => VirtualKey::Key1, Key2 => VirtualKey::Key2,
            Key3 => VirtualKey::Key3, Key4 => VirtualKey::Key4, Key5 => VirtualKey::Key5,
            Key6 => VirtualKey::Key6, Key7 => VirtualKey::Key7, Key8 => VirtualKey::Key8,
            Key9 => VirtualKey::Key9,
            KeyA => VirtualKey::A, KeyB => VirtualKey::B, KeyC => VirtualKey::C,
            KeyD => VirtualKey::D, KeyE => VirtualKey::E, KeyF => VirtualKey::F,
            KeyG => VirtualKey::G, KeyH => VirtualKey::H, KeyI => VirtualKey::I,
            KeyJ => VirtualKey::J, KeyK => VirtualKey::K, KeyL => VirtualKey::L,
            KeyM => VirtualKey::M, KeyN => VirtualKey::N, KeyO => VirtualKey::O,
            KeyP => VirtualKey::P, KeyQ => VirtualKey::Q, KeyR => VirtualKey::R,
            KeyS => VirtualKey::S, KeyT => VirtualKey::T, KeyU => VirtualKey::U,
            KeyV => VirtualKey::V, KeyW => VirtualKey::W, KeyX => VirtualKey::X,
            KeyY => VirtualKey::Y, KeyZ => VirtualKey::Z,
            F1 => VirtualKey::F1, F2 => VirtualKey::F2, F3 => VirtualKey::F3,
            F4 => VirtualKey::F4, F5 => VirtualKey::F5, F6 => VirtualKey::F6,
            F7 => VirtualKey::F7, F8 => VirtualKey::F8, F9 => VirtualKey::F9,
            F10 => VirtualKey::F10, F11 => VirtualKey::F11, F12 => VirtualKey::F12,
            Escape => VirtualKey::Escape, Tab => VirtualKey::Tab,
            CapsLock => VirtualKey::CapsLock,
            ShiftLeft | ShiftRight => VirtualKey::Shift,
            ControlLeft | ControlRight => VirtualKey::Control,
            AltLeft | AltRight => VirtualKey::Alt,
            SuperLeft | SuperRight => VirtualKey::Super,
            Menu => VirtualKey::Menu,
            Enter => VirtualKey::Enter, Space => VirtualKey::Space,
            Backspace => VirtualKey::Backspace, Delete => VirtualKey::Delete,
            ArrowLeft => VirtualKey::Left, ArrowRight => VirtualKey::Right,
            ArrowUp => VirtualKey::Up, ArrowDown => VirtualKey::Down,
            Home => VirtualKey::Home, End => VirtualKey::End,
            PageUp => VirtualKey::PageUp, PageDown => VirtualKey::PageDown,
            Insert => VirtualKey::Insert,
            Numpad0 => VirtualKey::Numpad0, Numpad1 => VirtualKey::Numpad1,
            Numpad2 => VirtualKey::Numpad2, Numpad3 => VirtualKey::Numpad3,
            Numpad4 => VirtualKey::Numpad4, Numpad5 => VirtualKey::Numpad5,
            Numpad6 => VirtualKey::Numpad6, Numpad7 => VirtualKey::Numpad7,
            Numpad8 => VirtualKey::Numpad8, Numpad9 => VirtualKey::Numpad9,
            NumpadAdd => VirtualKey::NumpadAdd, NumpadSubtract => VirtualKey::NumpadSubtract,
            NumpadMultiply => VirtualKey::NumpadMultiply, NumpadDivide => VirtualKey::NumpadDivide,
            NumpadEnter => VirtualKey::NumpadEnter, NumpadDecimal => VirtualKey::NumpadDecimal,
            _ => return None,
        })
    }
}

/// Mouse button state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    X1,
    X2,
}

impl MouseButton {
    pub fn from_winit(button: winit::event::MouseButton) -> Self {
        use winit::event::MouseButton::*;
        match button {
            Left => MouseButton::Left,
            Right => MouseButton::Right,
            Middle => MouseButton::Middle,
            X1 => MouseButton::X1,
            X2 => MouseButton::X2,
            _ => MouseButton::Left,
        }
    }
}

/// Mouse scroll delta
#[derive(Debug, Clone, Copy)]
pub enum MouseScrollDelta {
    LineDelta(f32, f32),
    PixelDelta(f64, f64),
}

/// Input state for a key or button
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputState {
    Pressed,
    Held,
    Released,
    JustPressed,
    JustReleased,
}

/// Input event types
#[derive(Debug, Clone)]
pub enum InputEvent {
    KeyDown(VirtualKey),
    KeyUp(VirtualKey),
    MouseMove(f64, f64),
    MouseButtonDown(MouseButton),
    MouseButtonUp(MouseButton),
    MouseWheel(MouseScrollDelta),
    MouseEnter,
    MouseLeave,
    TouchStart { id: u64, x: f64, y: f64 },
    TouchMove { id: u64, x: f64, y: f64 },
    TouchEnd { id: u64 },
    GamepadButtonDown { gamepad: usize, button: GamepadButton },
    GamepadButtonUp { gamepad: usize, button: GamepadButton },
    GamepadAxis { gamepad: usize, axis: GamepadAxis, value: f32 },
    TextInput(char),
    ImePreedit(String),
    ImeCommit(String),
}

/// Gamepad button mapping (standard layout)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadButton {
    Up, Down, Left, Right,
    A, B, X, Y,
    Start, Select,
    L1, R1, L2, R2,
    L3, R3,
    Vendor,
}

/// Gamepad axis mapping
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GamepadAxis {
    LeftX, LeftY, RightX, RightY, L2, R2,
}

/// Touch gesture types
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesture {
    Tap { x: f64, y: f64 },
    DoubleTap { x: f64, y: f64 },
    LongPress { x: f64, y: f64, duration: f64 },
    Swipe { start_x: f64, start_y: f64, end_x: f64, end_y: f64, direction: SwipeDirection },
    Pinch { scale: f32, center_x: f64, center_y: f64 },
    Pan { delta_x: f64, delta_y: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SwipeDirection {
    Up, Down, Left, Right,
}

/// Input action binding
#[derive(Debug, Clone)]
pub struct InputBinding {
    pub action: String,
    pub keys: Vec<VirtualKey>,
    pub gamepad_buttons: Vec<GamepadButton>,
    pub mouse_buttons: Vec<MouseButton>,
}

/// Centralized input manager
pub struct InputManager {
    // Key states
    keys: HashMap<VirtualKey, InputState>,
    prev_keys: HashMap<VirtualKey, InputState>,
    
    // Mouse state
    mouse_pos: (f64, f64),
    prev_mouse_pos: (f64, f64),
    mouse_delta: (f64, f64),
    mouse_buttons: HashMap<MouseButton, InputState>,
    prev_mouse_buttons: HashMap<MouseButton, InputState>,
    scroll_delta: (f32, f32),
    
    // Touch state
    touches: HashMap<u64, (f64, f64)>,
    prev_touches: HashMap<u64, (f64, f64)>,
    
    // Gamepad state
    gamepads: Vec<GamepadState>,
    
    // Input bindings
    bindings: HashMap<String, InputBinding>,
    action_states: HashMap<String, InputState>,
    
    // Input buffering (for fighting games)
    buffer_size: usize,
    input_buffer: Vec<InputEvent>,
    
    // Recording/playback
    recording: Option<Vec<InputEvent>>,
    playback: Option<Vec<InputEvent>>,
    playback_index: usize,
    
    // Text input
    text_input_active: bool,
    text_input_buffer: String,
    
    // Touch gesture recognition
    gesture_recognizer: GestureRecognizer,
    
    // Event listeners
    listeners: Vec<Arc<dyn Fn(&InputEvent) + Send + Sync>>,
}

#[derive(Debug, Clone)]
struct GamepadState {
    connected: bool,
    buttons: HashMap<GamepadButton, f32>,
    axes: HashMap<GamepadAxis, f32>,
}

struct GestureRecognizer {
    tap_timeout: f64,
    double_tap_interval: f64,
    long_press_duration: f64,
    swipe_threshold: f64,
    
    last_tap: Option<(f64, f64, f64)>,
    touch_start: Option<(u64, f64, f64)>,
    long_press_timer: Option<(u64, f64)>,
    pinch_start: Option<(f64, f64, f64)>,
}

impl Default for GestureRecognizer {
    fn default() -> Self {
        GestureRecognizer {
            tap_timeout: 0.3,
            double_tap_interval: 0.3,
            long_press_duration: 0.5,
            swipe_threshold: 50.0,
            last_tap: None,
            touch_start: None,
            long_press_timer: None,
            pinch_start: None,
        }
    }
}

impl InputManager {
    pub fn new() -> Self {
        InputManager {
            keys: HashMap::new(),
            prev_keys: HashMap::new(),
            mouse_pos: (0.0, 0.0),
            prev_mouse_pos: (0.0, 0.0),
            mouse_delta: (0.0, 0.0),
            mouse_buttons: HashMap::new(),
            prev_mouse_buttons: HashMap::new(),
            scroll_delta: (0.0, 0.0),
            touches: HashMap::new(),
            prev_touches: HashMap::new(),
            gamepads: Vec::new(),
            bindings: HashMap::new(),
            action_states: HashMap::new(),
            buffer_size: 60,
            input_buffer: Vec::with_capacity(60),
            recording: None,
            playback: None,
            playback_index: 0,
            text_input_active: false,
            text_input_buffer: String::new(),
            gesture_recognizer: GestureRecognizer::default(),
            listeners: Vec::new(),
        }
    }
    
    /// Update input state each frame (call at start of frame)
    pub fn update(&mut self) {
        // Store previous states
        self.prev_keys = self.keys.clone();
        self.prev_mouse_pos = self.mouse_pos;
        self.prev_mouse_buttons = self.mouse_buttons.clone();
        self.prev_touches = self.touches.clone();
        
        // Calculate mouse delta
        self.mouse_delta = (
            self.mouse_pos.0 - self.prev_mouse_pos.0,
            self.mouse_pos.1 - self.prev_mouse_pos.1,
        );
        
        // Update key states from Pressed -> Held, JustReleased -> Released
        for (key, state) in self.keys.iter_mut() {
            *state = match *state {
                InputState::Pressed => InputState::Held,
                InputState::JustPressed => InputState::Held,
                InputState::JustReleased => InputState::Released,
                other => other,
            };
        }
        
        // Update mouse button states
        for (btn, state) in self.mouse_buttons.iter_mut() {
            *state = match *state {
                InputState::Pressed => InputState::Held,
                InputState::JustPressed => InputState::Held,
                InputState::JustReleased => InputState::Released,
                other => other,
            };
        }
        
        // Update action states based on bindings
        self.update_action_states();
        
        // Process playback
        if let Some(ref playback) = self.playback {
            if self.playback_index < playback.len() {
                // Events will be consumed during playback
            }
        }
    }
    
    /// Process a raw input event
    pub fn handle_event(&mut self, event: &InputEvent) {
        match event {
            InputEvent::KeyDown(key) => {
                let state = self.keys.entry(*key).or_insert(InputState::Released);
                if *state == InputState::Released || *state == InputState::JustReleased {
                    *state = InputState::JustPressed;
                }
                if let Some(ref mut recording) = self.recording {
                    recording.push(event.clone());
                }
            }
            InputEvent::KeyUp(key) => {
                let state = self.keys.entry(*key).or_insert(InputState::Released);
                if *state == InputState::Held || *state == InputState::Pressed || *state == InputState::JustPressed {
                    *state = InputState::JustReleased;
                }
                if let Some(ref mut recording) = self.recording {
                    recording.push(event.clone());
                }
            }
            InputEvent::MouseMove(x, y) => {
                self.mouse_pos = (*x, *y);
            }
            InputEvent::MouseButtonDown(btn) => {
                let state = self.mouse_buttons.entry(*btn).or_insert(InputState::Released);
                if *state == InputState::Released || *state == InputState::JustReleased {
                    *state = InputState::JustPressed;
                }
                if let Some(ref mut recording) = self.recording {
                    recording.push(event.clone());
                }
            }
            InputEvent::MouseButtonUp(btn) => {
                let state = self.mouse_buttons.entry(*btn).or_insert(InputState::Released);
                if *state == InputState::Held || *state == InputState::Pressed || *state == InputState::JustPressed {
                    *state = InputState::JustReleased;
                }
                if let Some(ref mut recording) = self.recording {
                    recording.push(event.clone());
                }
            }
            InputEvent::MouseWheel(delta) => {
                self.scroll_delta = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (*x, *y),
                    MouseScrollDelta::PixelDelta(x, y) => (*x as f32, *y as f32),
                };
            }
            _ => {}
        }
        
        // Notify listeners
        for listener in &self.listeners {
            listener(event);
        }
    }
    
    /// Check if a key is currently pressed or held
    pub fn is_key_down(&self, key: VirtualKey) -> bool {
        matches!(
            self.keys.get(&key),
            Some(InputState::Pressed) | Some(InputState::Held) | Some(InputState::JustPressed)
        )
    }
    
    /// Check if a key was just pressed this frame
    pub fn is_key_just_pressed(&self, key: VirtualKey) -> bool {
        self.keys.get(&key) == Some(&InputState::JustPressed)
    }
    
    /// Check if a key was just released this frame
    pub fn is_key_just_released(&self, key: VirtualKey) -> bool {
        self.keys.get(&key) == Some(&InputState::JustReleased)
    }
    
    /// Get current mouse position
    pub fn mouse_position(&self) -> (f64, f64) {
        self.mouse_pos
    }
    
    /// Get mouse position delta this frame
    pub fn mouse_delta(&self) -> (f64, f64) {
        self.mouse_delta
    }
    
    /// Check if mouse button is down
    pub fn is_mouse_down(&self, button: MouseButton) -> bool {
        matches!(
            self.mouse_buttons.get(&button),
            Some(InputState::Pressed) | Some(InputState::Held) | Some(InputState::JustPressed)
        )
    }
    
    /// Check if mouse button was just pressed
    pub fn is_mouse_just_pressed(&self, button: MouseButton) -> bool {
        self.mouse_buttons.get(&button) == Some(&InputState::JustPressed)
    }
    
    /// Get scroll delta
    pub fn scroll_delta(&self) -> (f32, f32) {
        self.scroll_delta
    }
    
    /// Clear scroll delta after reading
    pub fn clear_scroll_delta(&mut self) {
        self.scroll_delta = (0.0, 0.0);
    }
    
    /// Bind an action to input keys
    pub fn bind_action(&mut self, action: &str, binding: InputBinding) {
        self.bindings.insert(action.to_string(), binding);
    }
    
    /// Update action states based on bindings
    fn update_action_states(&mut self) {
        for (action, binding) in &self.bindings {
            let state = self.compute_action_state(binding);
            self.action_states.insert(action.clone(), state);
        }
    }
    
    fn compute_action_state(&self, binding: &InputBinding) -> InputState {
        // Check keys
        for key in &binding.keys {
            if self.is_key_just_pressed(*key) {
                return InputState::JustPressed;
            }
            if self.is_key_down(*key) {
                return InputState::Held;
            }
        }
        
        // Check mouse buttons
        for btn in &binding.mouse_buttons {
            if self.is_mouse_just_pressed(*btn) {
                return InputState::JustPressed;
            }
            if self.is_mouse_down(*btn) {
                return InputState::Held;
            }
        }
        
        // Check gamepad buttons
        for gamepad_idx in 0..self.gamepads.len() {
            for btn in &binding.gamepad_buttons {
                if let Some(&value) = self.gamepads[gamepad_idx].buttons.get(btn) {
                    if value > 0.5 {
                        return InputState::Held;
                    }
                }
            }
        }
        
        InputState::Released
    }
    
    /// Check if an action is active
    pub fn is_action_down(&self, action: &str) -> bool {
        matches!(
            self.action_states.get(action),
            Some(InputState::Held) | Some(InputState::Pressed) | Some(InputState::JustPressed)
        )
    }
    
    /// Check if action was just triggered
    pub fn is_action_just_pressed(&self, action: &str) -> bool {
        self.action_states.get(action) == Some(&InputState::JustPressed)
    }
    
    /// Start input recording
    pub fn start_recording(&mut self) {
        self.recording = Some(Vec::new());
    }
    
    /// Stop recording and return the recorded events
    pub fn stop_recording(&mut self) -> Option<Vec<InputEvent>> {
        self.recording.take()
    }
    
    /// Start playback of recorded input
    pub fn start_playback(&mut self, events: Vec<InputEvent>) {
        self.playback = Some(events);
        self.playback_index = 0;
    }
    
    /// Get next playback event (call during update)
    pub fn next_playback_event(&mut self) -> Option<InputEvent> {
        if let Some(ref playback) = self.playback {
            if self.playback_index < playback.len() {
                let event = playback[self.playback_index].clone();
                self.playback_index += 1;
                return Some(event);
            }
        }
        None
    }
    
    /// Add an event listener
    pub fn add_listener(&mut self, listener: Arc<dyn Fn(&InputEvent) + Send + Sync>) {
        self.listeners.push(listener);
    }
    
    /// Enable text input mode
    pub fn start_text_input(&mut self) {
        self.text_input_active = true;
        self.text_input_buffer.clear();
    }
    
    /// Disable text input mode
    pub fn end_text_input(&mut self) {
        self.text_input_active = false;
    }
    
    /// Get accumulated text input
    pub fn get_text_input(&self) -> &str {
        &self.text_input_buffer
    }
    
    /// Clear text input buffer
    pub fn clear_text_input(&mut self) {
        self.text_input_buffer.clear();
    }
    
    /// Process IME preedit
    pub fn handle_ime_preedit(&mut self, text: &str) {
        // This would be handled by the window event handler
    }
    
    /// Process IME commit
    pub fn handle_ime_commit(&mut self, text: &str) {
        self.text_input_buffer.push_str(text);
    }
    
    /// Get touch position by id
    pub fn get_touch(&self, id: u64) -> Option<(f64, f64)> {
        self.touches.get(&id).copied()
    }
    
    /// Update gamepad state
    pub fn update_gamepad(&mut self, gamepad_idx: usize, state: GamepadState) {
        if gamepad_idx >= self.gamepads.len() {
            self.gamepads.resize(gamepad_idx + 1, GamepadState {
                connected: false,
                buttons: HashMap::new(),
                axes: HashMap::new(),
            });
        }
        self.gamepads[gamepad_idx] = state;
    }
    
    /// Get number of connected gamepads
    pub fn gamepad_count(&self) -> usize {
        self.gamepads.iter().filter(|g| g.connected).count()
    }
    
    /// Get gamepad button value (0.0 to 1.0)
    pub fn gamepad_button(&self, gamepad_idx: usize, button: GamepadButton) -> f32 {
        self.gamepads
            .get(gamepad_idx)
            .and_then(|g| g.buttons.get(&button))
            .copied()
            .unwrap_or(0.0)
    }
    
    /// Get gamepad axis value (-1.0 to 1.0)
    pub fn gamepad_axis(&self, gamepad_idx: usize, axis: GamepadAxis) -> f32 {
        self.gamepads
            .get(gamepad_idx)
            .and_then(|g| g.axes.get(&axis))
            .copied()
            .unwrap_or(0.0)
    }
    
    /// Reset all input state
    pub fn reset(&mut self) {
        self.keys.clear();
        self.prev_keys.clear();
        self.mouse_buttons.clear();
        self.prev_mouse_buttons.clear();
        self.touches.clear();
        self.prev_touches.clear();
        self.scroll_delta = (0.0, 0.0);
        self.mouse_delta = (0.0, 0.0);
        self.input_buffer.clear();
        self.text_input_buffer.clear();
    }
}

impl Default for InputManager {
    fn default() -> Self {
        Self::new()
    }
}

/// IME handler for complex text input
pub struct ImeHandler {
    active: bool,
    preedit: Option<String>,
    cursor_pos: usize,
}

impl ImeHandler {
    pub fn new() -> Self {
        ImeHandler {
            active: false,
            preedit: None,
            cursor_pos: 0,
        }
    }
    
    pub fn start(&mut self) {
        self.active = true;
        self.preedit = Some(String::new());
        self.cursor_pos = 0;
    }
    
    pub fn end(&mut self) {
        self.active = false;
        self.preedit = None;
        self.cursor_pos = 0;
    }
    
    pub fn update_preedit(&mut self, text: &str, cursor: usize) {
        self.preedit = Some(text.to_string());
        self.cursor_pos = cursor;
    }
    
    pub fn commit(&mut self) -> Option<String> {
        let committed = self.preedit.clone();
        self.preedit = None;
        self.cursor_pos = 0;
        committed
    }
    
    pub fn is_active(&self) -> bool {
        self.active
    }
    
    pub fn get_preedit(&self) -> Option<&str> {
        self.preedit.as_deref()
    }
    
    pub fn cursor_position(&self) -> usize {
        self.cursor_pos
    }
}

impl Default for ImeHandler {
    fn default() -> Self {
        Self::new()
    }
}

/// Keyboard layout handler
pub struct KeyboardLayout {
    // Maps physical keycodes to character output based on current layout
    layout_map: HashMap<VirtualKey, HashMap<KeyboardModifier, char>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyboardModifier {
    None,
    Shift,
    AltGr,
    ShiftAltGr,
}

impl KeyboardLayout {
    pub fn new() -> Self {
        KeyboardLayout {
            layout_map: HashMap::new(),
        }
    }
    
    /// Get character for a key with current modifiers
    pub fn get_char(&self, key: VirtualKey, shift: bool, altgr: bool) -> Option<char> {
        let modifier = match (shift, altgr) {
            (false, false) => KeyboardModifier::None,
            (true, false) => KeyboardModifier::Shift,
            (false, true) => KeyboardModifier::AltGr,
            (true, true) => KeyboardModifier::ShiftAltGr,
        };
        
        self.layout_map
            .get(&key)
            .and_then(|m| m.get(&modifier))
            .copied()
    }
}

impl Default for KeyboardLayout {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_input_manager_key_state() {
        let mut input = InputManager::new();
        
        // Key should not be down initially
        assert!(!input.is_key_down(VirtualKey::A));
        
        // Simulate key press
        input.handle_event(&InputEvent::KeyDown(VirtualKey::A));
        assert!(input.is_key_just_pressed(VirtualKey::A));
        
        // Update frame
        input.update();
        assert!(!input.is_key_just_pressed(VirtualKey::A));
        assert!(input.is_key_down(VirtualKey::A));
        
        // Simulate key release
        input.handle_event(&InputEvent::KeyUp(VirtualKey::A));
        assert!(input.is_key_just_released(VirtualKey::A));
        
        input.update();
        assert!(!input.is_key_just_released(VirtualKey::A));
        assert!(!input.is_key_down(VirtualKey::A));
    }
    
    #[test]
    fn test_action_binding() {
        let mut input = InputManager::new();
        
        input.bind_action("jump", InputBinding {
            action: "jump".to_string(),
            keys: vec![VirtualKey::Space, VirtualKey::W],
            gamepad_buttons: vec![GamepadButton::A],
            mouse_buttons: vec![],
        });
        
        // Test key binding
        input.handle_event(&InputEvent::KeyDown(VirtualKey::Space));
        assert!(input.is_action_just_pressed("jump"));
        
        input.update();
        assert!(input.is_action_down("jump"));
        
        input.handle_event(&InputEvent::KeyUp(VirtualKey::Space));
        input.update();
        assert!(!input.is_action_down("jump"));
    }
    
    #[test]
    fn test_recording_playback() {
        let mut input = InputManager::new();
        
        input.start_recording();
        input.handle_event(&InputEvent::KeyDown(VirtualKey::A));
        input.handle_event(&InputEvent::KeyUp(VirtualKey::A));
        let recorded = input.stop_recording().unwrap();
        
        assert_eq!(recorded.len(), 2);
        
        // Playback
        input.start_playback(recorded);
        assert!(input.next_playback_event().is_some());
        assert!(input.next_playback_event().is_some());
        assert!(input.next_playback_event().is_none());
    }
}
