// Mobile notifications
// Phase 9: Mobile

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

// ============================================================================
// Core Types
// ============================================================================

#[derive(Debug, Clone)]
pub struct Notification {
    pub id: String,
    pub title: String,
    pub body: String,
    pub subtitle: Option<String>,
    pub category: String,
    pub badge: Option<u32>,
    pub sound: Option<NotificationSound>,
    pub vibration: Option<NotificationVibration>,
    pub data: HashMap<String, String>,
    pub thread_id: Option<String>,
    pub content_available: bool,
    pub mutable_content: bool,
}

impl Notification {
    pub fn new(title: &str, body: &str) -> Self {
        Self {
            id: generate_notification_id(),
            title: title.to_string(),
            body: body.to_string(),
            subtitle: None,
            category: "default".to_string(),
            badge: None,
            sound: Some(NotificationSound::Default),
            vibration: None,
            data: HashMap::new(),
            thread_id: None,
            content_available: false,
            mutable_content: false,
        }
    }

    pub fn with_subtitle(mut self, subtitle: &str) -> Self {
        self.subtitle = Some(subtitle.to_string());
        self
    }

    pub fn with_category(mut self, category: &str) -> Self {
        self.category = category.to_string();
        self
    }

    pub fn with_badge(mut self, count: u32) -> Self {
        self.badge = Some(count);
        self
    }

    pub fn with_sound(mut self, sound: NotificationSound) -> Self {
        self.sound = Some(sound);
        self
    }

    pub fn silent(self) -> Self {
        Self {
            sound: None,
            vibration: None,
            ..self
        }
    }

    pub fn with_data(mut self, key: &str, value: &str) -> Self {
        self.data.insert(key.to_string(), value.to_string());
        self
    }

    pub fn with_thread(mut self, thread_id: &str) -> Self {
        self.thread_id = Some(thread_id.to_string());
        self
    }

    pub fn with_actionable(mut self) -> Self {
        self.mutable_content = true;
        self
    }
}

fn generate_notification_id() -> String {
    format!("notif_{}", std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos())
}

// ============================================================================
// Notification Sound
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum NotificationSound {
    Default,
    Custom(String),
    Silent,
}

impl NotificationSound {
    pub fn name(&self) -> Option<&str> {
        match self {
            NotificationSound::Default => Some("default"),
            NotificationSound::Custom(name) => Some(name),
            NotificationSound::Silent => None,
        }
    }

    pub fn is_default(&self) -> bool {
        matches!(self, NotificationSound::Default)
    }

    pub fn is_silent(&self) -> bool {
        matches!(self, NotificationSound::Silent)
    }
}

// ============================================================================
// Notification Vibration
// ============================================================================

#[derive(Debug, Clone)]
pub struct NotificationVibration {
    pub pattern: Vec<u64>,
    pub repeat: Option<usize>,
}

impl NotificationVibration {
    pub fn short() -> Self {
        Self {
            pattern: vec![100],
            repeat: None,
        }
    }

    pub fn long() -> Self {
        Self {
            pattern: vec![500],
            repeat: None,
        }
    }

    pub fn double() -> Self {
        Self {
            pattern: vec![100, 100, 100],
            repeat: None,
        }
    }

    pub fn pattern(pattern: Vec<u64>) -> Self {
        Self {
            pattern,
            repeat: None,
        }
    }

    pub fn with_repeat(mut self, index: usize) -> Self {
        self.repeat = Some(index);
        self
    }

    pub fn duration_ms(&self) -> u64 {
        self.pattern.iter().sum()
    }
}

// ============================================================================
// Notification Actions
// ============================================================================

#[derive(Debug, Clone)]
pub struct NotificationAction {
    pub id: String,
    pub title: String,
    pub icon: Option<String>,
    pub foreground: bool,
    pub destructive: bool,
    pub authentication_required: bool,
}

impl NotificationAction {
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_string(),
            title: title.to_string(),
            icon: None,
            foreground: false,
            destructive: false,
            authentication_required: false,
        }
    }

    pub fn with_icon(mut self, icon: &str) -> Self {
        self.icon = Some(icon.to_string());
        self
    }

    pub fn foreground(self) -> Self {
        Self {
            foreground: true,
            ..self
        }
    }

    pub fn destructive(self) -> Self {
        Self {
            destructive: true,
            ..self
        }
    }

    pub fn requires_auth(self) -> Self {
        Self {
            authentication_required: true,
            ..self
        }
    }
}

#[derive(Debug, Clone)]
pub struct NotificationCategory {
    pub id: String,
    pub actions: Vec<NotificationAction>,
    pub intent_ids: Vec<String>,
    pub hidden_previews: HiddenPreviewsBehavior,
}

impl NotificationCategory {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            actions: Vec::new(),
            intent_ids: Vec::new(),
            hidden_previews: HiddenPreviewsBehavior::Default,
        }
    }

    pub fn with_action(mut self, action: NotificationAction) -> Self {
        self.actions.push(action);
        self
    }

    pub fn with_hidden_previews(mut self, behavior: HiddenPreviewsBehavior) -> Self {
        self.hidden_previews = behavior;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HiddenPreviewsBehavior {
    Always,
    WhenAuthenticated,
    Never,
}

impl Default for HiddenPreviewsBehavior {
    fn default() -> Self {
        Self::Default
    }
}

// ============================================================================
// Notification Channel (Android)
// ============================================================================

#[derive(Debug, Clone)]
pub struct NotificationChannel {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub importance: ChannelImportance,
    pub enable_vibration: bool,
    pub enable_lights: bool,
    pub light_color: Option<[u8; 3]>,
    pub sound: NotificationSound,
    pub bypass_dnd: bool,
    pub show_badge: bool,
    pub lock_screen_visibility: LockScreenVisibility,
}

impl NotificationChannel {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            description: None,
            importance: ChannelImportance::Default,
            enable_vibration: true,
            enable_lights: true,
            light_color: None,
            sound: NotificationSound::Default,
            bypass_dnd: false,
            show_badge: true,
            lock_screen_visibility: LockScreenVisibility::Public,
        }
    }

    pub fn with_description(mut self, description: &str) -> Self {
        self.description = Some(description.to_string());
        self
    }

    pub fn with_importance(mut self, importance: ChannelImportance) -> Self {
        self.importance = importance;
        self
    }

    pub fn with_sound(mut self, sound: NotificationSound) -> Self {
        self.sound = sound;
        self
    }

    pub fn silent(self) -> Self {
        Self {
            sound: NotificationSound::Silent,
            ..self
        }
    }

    pub fn with_light_color(mut self, r: u8, g: u8, b: u8) -> Self {
        self.light_color = Some([r, g, b]);
        self
    }

    pub fn bypass_dnd(mut self) -> Self {
        self.bypass_dnd = true;
        self
    }

    pub fn no_badge(self) -> Self {
        Self {
            show_badge: false,
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ChannelImportance {
    Lowest,
    Low,
    Default,
    High,
    Highest,
}

impl ChannelImportance {
    pub fn to_i32(&self) -> i32 {
        match self {
            ChannelImportance::Lowest => 1,
            ChannelImportance::Low => 2,
            ChannelImportance::Default => 3,
            ChannelImportance::High => 4,
            ChannelImportance::Highest => 5,
        }
    }

    pub fn to_android_constant(&self) -> &'static str {
        match self {
            ChannelImportance::Lowest => "MIN",
            ChannelImportance::Low => "LOW",
            ChannelImportance::Default => "DEFAULT",
            ChannelImportance::High => "HIGH",
            ChannelImportance::Highest => "MAX",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LockScreenVisibility {
    Public,
    Private,
    Secret,
}

impl LockScreenVisibility {
    pub fn to_android_constant(&self) -> &'static str {
        match self {
            LockScreenVisibility::Public => "VISIBILITY_PUBLIC",
            LockScreenVisibility::Private => "VISIBILITY_PRIVATE",
            LockScreenVisibility::Secret => "VISIBILITY_SECRET",
        }
    }
}

// ============================================================================
// Scheduled Notification
// ============================================================================

#[derive(Debug, Clone)]
pub struct ScheduledNotification {
    pub notification: Notification,
    pub trigger_time: SystemTime,
    pub repeat_interval: Option<RepeatInterval>,
    pub repeat_count: Option<u32>,
}

impl ScheduledNotification {
    pub fn at(notification: Notification, trigger_time: SystemTime) -> Self {
        Self {
            notification,
            trigger_time,
            repeat_interval: None,
            repeat_count: None,
        }
    }

    pub fn daily_at(notification: Notification, hour: u32, minute: u32) -> Option<Self> {
        let now = SystemTime::now();
        let duration_since_epoch = now.duration_since(UNIX_EPOCH).ok()?;
        let current_seconds = duration_since_epoch.as_secs() % 86400;
        let target_seconds = (hour * 3600 + minute) as u64;
        
        let days_offset = if current_seconds <= target_seconds {
            0
        } else {
            1
        };
        
        let offset_seconds = days_offset * 86400 + target_seconds - current_seconds;
        let trigger_time = now + std::time::Duration::from_secs(offset_seconds);
        
        Some(Self {
            notification,
            trigger_time,
            repeat_interval: Some(RepeatInterval::Daily),
            repeat_count: None,
        })
    }

    pub fn with_repeat(mut self, interval: RepeatInterval) -> Self {
        self.repeat_interval = Some(interval);
        self
    }

    pub fn with_count(mut self, count: u32) -> Self {
        self.repeat_count = Some(count);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RepeatInterval {
    Hourly,
    Daily,
    Weekly,
    Monthly,
}

impl RepeatInterval {
    pub fn to_duration(&self) -> std::time::Duration {
        match self {
            RepeatInterval::Hourly => std::time::Duration::from_secs(3600),
            RepeatInterval::Daily => std::time::Duration::from_secs(86400),
            RepeatInterval::Weekly => std::time::Duration::from_secs(604800),
            RepeatInterval::Monthly => std::time::Duration::from_secs(2592000),
        }
    }
}

// ============================================================================
// Notification Manager
// ============================================================================

pub struct NotificationManager {
    channels: HashMap<String, NotificationChannel>,
    categories: HashMap<String, NotificationCategory>,
    scheduled: Vec<ScheduledNotification>,
    pending: Vec<Notification>,
    delivered: Vec<Notification>,
    badge_count: u32,
    listeners: Vec<Arc<Mutex<NotificationListener>>>,
    push_token: Option<String>,
    is_foreground_enabled: bool,
}

impl NotificationManager {
    pub fn new() -> Self {
        let mut channels = HashMap::new();
        channels.insert("default".to_string(), NotificationChannel::new("default", "Default"));
        channels.insert("important".to_string(), NotificationChannel::new("important", "Important")
            .with_importance(ChannelImportance::High));

        Self {
            channels,
            categories: HashMap::new(),
            scheduled: Vec::new(),
            pending: Vec::new(),
            delivered: Vec::new(),
            badge_count: 0,
            listeners: Vec::new(),
            push_token: None,
            is_foreground_enabled: true,
        }
    }

    pub fn create_channel(&mut self, channel: NotificationChannel) {
        self.channels.insert(channel.id.clone(), channel);
        println!("Created notification channel: {}", channel.id);
    }

    pub fn get_channel(&self, id: &str) -> Option<&NotificationChannel> {
        self.channels.get(id)
    }

    pub fn delete_channel(&mut self, id: &str) {
        self.channels.remove(id);
    }

    pub fn list_channels(&self) -> Vec<&NotificationChannel> {
        self.channels.values().collect()
    }

    pub fn register_category(&mut self, category: NotificationCategory) {
        self.categories.insert(category.id.clone(), category);
    }

    pub fn get_category(&self, id: &str) -> Option<&NotificationCategory> {
        self.categories.get(id)
    }

    pub fn schedule(&mut self, scheduled: ScheduledNotification) {
        self.scheduled.push(scheduled);
    }

    pub fn cancel_scheduled(&mut self, notification_id: &str) {
        self.scheduled.retain(|s| s.notification.id != notification_id);
    }

    pub fn cancel_all_scheduled(&mut self) {
        self.scheduled.clear();
    }

    pub fn get_scheduled(&self) -> Vec<&ScheduledNotification> {
        self.scheduled.iter().collect()
    }

    pub fn show(&mut self, notification: Notification) {
        if let Some(badge) = notification.badge {
            self.badge_count = badge;
        }
        
        self.pending.push(notification.clone());
        self.delivered.push(notification);
        
        for listener in &self.listeners {
            if let Ok(mut l) = listener.try_lock() {
                l.on_notificationPresented(notification.clone());
            }
        }
        
        println!("Showing notification: {}", notification.title);
    }

    pub fn dismiss(&mut self, notification_id: &str) {
        self.pending.retain(|n| n.id != notification_id);
        self.delivered.retain(|n| n.id != notification_id);
        
        for listener in &self.listeners {
            if let Ok(mut l) = listener.try_lock() {
                l.on_notificationDismissed(notification_id.to_string());
            }
        }
        
        println!("Dismissed notification: {}", notification_id);
    }

    pub fn dismiss_all(&mut self) {
        let ids: Vec<String> = self.delivered.iter().map(|n| n.id.clone()).collect();
        for id in &ids {
            self.dismiss(id);
        }
    }

    pub fn set_badge_count(&mut self, count: u32) {
        self.badge_count = count;
    }

    pub fn get_badge_count(&self) -> u32 {
        self.badge_count
    }

    pub fn clear_badge(&mut self) {
        self.badge_count = 0;
    }

    pub fn add_listener(&mut self, listener: Arc<Mutex<NotificationListener>>) {
        self.listeners.push(listener);
    }

    pub fn remove_listener(&mut self, listener_id: &str) {
        self.listeners.retain(|l| {
            let l = l.lock().unwrap();
            l.id != listener_id
        });
    }

    pub fn set_push_token(&mut self, token: &str) {
        self.push_token = Some(token.to_string());
    }

    pub fn get_push_token(&self) -> Option<&str> {
        self.push_token.as_deref()
    }

    pub fn enable_foreground(&mut self) {
        self.is_foreground_enabled = true;
    }

    pub fn disable_foreground(&mut self) {
        self.is_foreground_enabled = false;
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn delivered_count(&self) -> usize {
        self.delivered.len()
    }
}

impl Default for NotificationManager {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Notification Listener
// ============================================================================

#[derive(Debug)]
pub struct NotificationListener {
    pub id: String,
    on_presented: Vec<Box<dyn Fn(Notification) + Send + Sync>>,
    on_dismissed: Vec<Box<dyn Fn(String) + Send + Sync>>,
    on_action: Vec<Box<dyn Fn(String, NotificationAction) + Send + Sync>>,
    on_error: Vec<Box<dyn Fn(String) + Send + Sync>>,
}

impl NotificationListener {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            on_presented: Vec::new(),
            on_dismissed: Vec::new(),
            on_action: Vec::new(),
            on_error: Vec::new(),
        }
    }

    pub fn on_notificationPresented(&mut self, notification: Notification) {
        for callback in &self.on_presented {
            callback(notification.clone());
        }
    }

    pub fn on_notificationDismissed(&mut self, notification_id: String) {
        for callback in &self.on_dismissed {
            callback(notification_id.clone());
        }
    }

    pub fn on_action(&mut self, notification_id: String, action: NotificationAction) {
        for callback in &self.on_action {
            callback(notification_id.clone(), action.clone());
        }
    }

    pub fn on_error(&mut self, error: String) {
        for callback in &self.on_error {
            callback(error.clone());
        }
    }
}

// ============================================================================
// Push Notification Registration
// ============================================================================

pub trait PushNotificationProvider {
    fn register(&self) -> Result<String, PushError>;
    fn unregister(&self) -> Result<(), PushError>;
    fn handle_notification(&self, payload: &[u8]) -> Result<Notification, PushError>;
}

#[derive(Debug, Clone)]
pub enum PushError {
    DeviceNotSupported,
    PermissionDenied,
    NetworkError(String),
    InvalidPayload,
    ServerError(String),
    Unknown(String),
}

impl std::fmt::Display for PushError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PushError::DeviceNotSupported => write!(f, "Device does not support push notifications"),
            PushError::PermissionDenied => write!(f, "Push notification permission denied"),
            PushError::NetworkError(e) => write!(f, "Network error: {}", e),
            PushError::InvalidPayload => write!(f, "Invalid push notification payload"),
            PushError::ServerError(e) => write!(f, "Server error: {}", e),
            PushError::Unknown(e) => write!(f, "Unknown error: {}", e),
        }
    }
}

// ============================================================================
// FCM (Firebase Cloud Messaging) - Android
// ============================================================================

pub struct FcmProvider {
    sender_id: String,
}

impl FcmProvider {
    pub fn new(sender_id: &str) -> Self {
        Self {
            sender_id: sender_id.to_string(),
        }
    }

    pub fn register(&self) -> Result<String, PushError> {
        println!("FCM: Registering with sender ID {}", self.sender_id);
        let token = format!("fcm_token_{}", generate_token_suffix());
        Ok(token)
    }

    pub fn unregister(&self) -> Result<(), PushError> {
        println!("FCM: Unregistering");
        Ok(())
    }

    pub fn subscribe_to_topic(&self, topic: &str) -> Result<(), PushError> {
        println!("FCM: Subscribing to topic '{}'", topic);
        Ok(())
    }

    pub fn unsubscribe_from_topic(&self, topic: &str) -> Result<(), PushError> {
        println!("FCM: Unsubscribing from topic '{}'", topic);
        Ok(())
    }
}

impl PushNotificationProvider for FcmProvider {
    fn register(&self) -> Result<String, PushError> {
        self.register()
    }

    fn unregister(&self) -> Result<(), PushError> {
        self.unregister()
    }

    fn handle_notification(&self, payload: &[u8]) -> Result<Notification, PushError> {
        let payload_str = String::from_utf8_lossy(payload);
        println!("FCM: Handling notification payload: {}", payload_str);
        
        Ok(Notification::new("Push Message", &payload_str))
    }
}

// ============================================================================
// APNs (Apple Push Notification service) - iOS
// ============================================================================

pub struct ApnsProvider {
    bundle_id: String,
    environment: ApnsEnvironment,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ApnsEnvironment {
    Development,
    Production,
}

impl ApnsProvider {
    pub fn new(bundle_id: &str) -> Self {
        Self {
            bundle_id: bundle_id.to_string(),
            environment: ApnsEnvironment::Development,
        }
    }

    pub fn in_production(mut self) -> Self {
        self.environment = ApnsEnvironment::Production;
        self
    }

    pub fn register(&self) -> Result<String, PushError> {
        println!("APNs: Registering with bundle ID {} in {:?} mode", 
            self.bundle_id, self.environment);
        let token = format!("apns_token_{}", generate_token_suffix());
        Ok(token)
    }

    pub fn unregister(&self) -> Result<(), PushError> {
        println!("APNs: Unregistering");
        Ok(())
    }
}

impl PushNotificationProvider for ApnsProvider {
    fn register(&self) -> Result<String, PushError> {
        self.register()
    }

    fn unregister(&self) -> Result<(), PushError> {
        self.unregister()
    }

    fn handle_notification(&self, payload: &[u8]) -> Result<Notification, PushError> {
        let payload_str = String::from_utf8_lossy(payload);
        println!("APNs: Handling notification payload: {}", payload_str);
        
        Ok(Notification::new("Push Message", &payload_str))
    }
}

fn generate_token_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("{:x}", timestamp)
}

// ============================================================================
// Grouped Notifications
// ============================================================================

#[derive(Debug, Clone)]
pub struct NotificationGroup {
    pub id: String,
    pub name: String,
    pub sort_key: String,
    pub is_collapsed: bool,
}

impl NotificationGroup {
    pub fn new(id: &str, name: &str) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            sort_key: id.to_string(),
            is_collapsed: true,
        }
    }

    pub fn with_sort_key(mut self, sort_key: &str) -> Self {
        self.sort_key = sort_key.to_string();
        self
    }

    pub fn expanded(mut self) -> Self {
        self.is_collapsed = false;
        self
    }
}

// ============================================================================
// In-App Notifications
// ============================================================================

#[derive(Debug, Clone)]
pub struct InAppNotification {
    pub id: String,
    pub notification: Notification,
    pub position: InAppPosition,
    pub duration_ms: u64,
    pub dismiss_on_tap: bool,
    pub actions: Vec<NotificationAction>,
}

impl InAppNotification {
    pub fn new(notification: Notification) -> Self {
        Self {
            id: generate_notification_id(),
            notification,
            position: InAppPosition::Top,
            duration_ms: 5000,
            dismiss_on_tap: true,
            actions: Vec::new(),
        }
    }

    pub fn at_bottom(mut self) -> Self {
        self.position = InAppPosition::Bottom;
        self
    }

    pub fn at_top(mut self) -> Self {
        self.position = InAppPosition::Top;
        self
    }

    pub fn with_duration(mut self, duration_ms: u64) -> Self {
        self.duration_ms = duration_ms;
        self
    }

    pub fn no_dismiss_on_tap(mut self) -> Self {
        self.dismiss_on_tap = false;
        self
    }

    pub fn with_action(mut self, action: NotificationAction) -> Self {
        self.actions.push(action);
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InAppPosition {
    Top,
    Bottom,
    Center,
}

// ============================================================================
// Permission Management
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum NotificationPermission {
    Authorized,
    Denied,
    Provisional,
    Ephemeral,
    NotDetermined,
}

pub struct NotificationPermissionManager;

impl NotificationPermissionManager {
    pub fn check() -> NotificationPermission {
        NotificationPermission::NotDetermined
    }

    pub fn request() -> NotificationPermission {
        println!("Requesting notification permission");
        NotificationPermission::NotDetermined
    }

    pub fn settings_url() -> String {
        "app-settings:notifications".to_string()
    }

    pub fn can_request() -> bool {
        matches!(Self::check(), NotificationPermission::NotDetermined)
    }
}
