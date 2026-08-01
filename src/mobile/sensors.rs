// Mobile sensors - accelerometer, gyroscope, GPS
// Phase 9: Mobile

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// ============================================================================
// Core Types
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SensorType {
    Accelerometer,
    Gyroscope,
    Magnetometer,
    GPS,
    Barometer,
    Light,
    Proximity,
    StepCounter,
    HeartRate,
    Camera,
}

impl SensorType {
    pub fn name(&self) -> &'static str {
        match self {
            SensorType::Accelerometer => "accelerometer",
            SensorType::Gyroscope => "gyroscope",
            SensorType::Magnetometer => "magnetometer",
            SensorType::GPS => "gps",
            SensorType::Barometer => "barometer",
            SensorType::Light => "light",
            SensorType::Proximity => "proximity",
            SensorType::StepCounter => "step_counter",
            SensorType::HeartRate => "heart_rate",
            SensorType::Camera => "camera",
        }
    }

    pub fn is_available() -> Vec<SensorType> {
        vec![
            SensorType::Accelerometer,
            SensorType::Gyroscope,
            SensorType::Magnetometer,
            SensorType::GPS,
            SensorType::Barometer,
            SensorType::Light,
            SensorType::Proximity,
            SensorType::StepCounter,
        ]
    }
}

#[derive(Debug, Clone)]
pub struct SensorData {
    pub sensor_type: SensorType,
    pub timestamp: u64,
    pub accuracy: SensorAccuracy,
    pub values: Vec<f64>,
}

impl SensorData {
    pub fn new(sensor_type: SensorType, values: Vec<f64>) -> Self {
        Self {
            sensor_type,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as u64,
            accuracy: SensorAccuracy::Medium,
            values,
        }
    }

    pub fn x(&self) -> f64 {
        self.values.first().copied().unwrap_or(0.0)
    }

    pub fn y(&self) -> f64 {
        self.values.get(1).copied().unwrap_or(0.0)
    }

    pub fn z(&self) -> f64 {
        self.values.get(2).copied().unwrap_or(0.0)
    }

    pub fn magnitude(&self) -> f64 {
        self.values.iter().map(|v| v * v).sum::<f64>().sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SensorAccuracy {
    Unreliable,
    Low,
    Medium,
    High,
}

impl SensorAccuracy {
    pub fn to_i32(&self) -> i32 {
        match self {
            SensorAccuracy::Unreliable => 0,
            SensorAccuracy::Low => 1,
            SensorAccuracy::Medium => 2,
            SensorAccuracy::High => 3,
        }
    }
}

// ============================================================================
// Accelerometer
// ============================================================================

#[derive(Debug, Clone)]
pub struct AccelerometerData {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub timestamp: u64,
}

impl AccelerometerData {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x,
            y,
            z,
            timestamp: current_timestamp(),
        }
    }

    pub fn magnitude(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn is_stationary(&self, threshold: f64) -> bool {
        self.magnitude().abs_diff(9.81) < threshold
    }

    pub fn tilt_x(&self) -> f64 {
        let mag = self.magnitude();
        if mag > 0.0 {
            (self.x / mag).acos().to_degrees() - 90.0
        } else {
            0.0
        }
    }

    pub fn tilt_y(&self) -> f64 {
        let mag = self.magnitude();
        if mag > 0.0 {
            (self.y / mag).acos().to_degrees() - 90.0
        } else {
            0.0
        }
    }

    pub fn tilt_z(&self) -> f64 {
        let mag = self.magnitude();
        if mag > 0.0 {
            (self.z / mag).acos().to_degrees() - 90.0
        } else {
            0.0
        }
    }

    pub fn to_g_force(&self) -> (f64, f64, f64) {
        let g = 9.81;
        (self.x / g, self.y / g, self.z / g)
    }

    pub fn from_g_force(x: f64, y: f64, z: f64) -> Self {
        let g = 9.81;
        Self::new(x * g, y * g, z * g)
    }
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

// ============================================================================
// Gyroscope
// ============================================================================

#[derive(Debug, Clone)]
pub struct GyroscopeData {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub timestamp: u64,
}

impl GyroscopeData {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x,
            y,
            z,
            timestamp: current_timestamp(),
        }
    }

    pub fn rotation_rate(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn integrate(&self, dt_secs: f64) -> (f64, f64, f64) {
        (self.x * dt_secs, self.y * dt_secs, self.z * dt_secs)
    }

    pub fn is_rotating(&self, threshold: f64) -> bool {
        self.rotation_rate() > threshold
    }
}

// ============================================================================
// Magnetometer
// ============================================================================

#[derive(Debug, Clone)]
pub struct MagnetometerData {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub timestamp: u64,
}

impl MagnetometerData {
    pub fn new(x: f64, y: f64, z: f64) -> Self {
        Self {
            x,
            y,
            z,
            timestamp: current_timestamp(),
        }
    }

    pub fn heading(&self) -> f64 {
        let heading_rad = self.y.atan2(self.x);
        let heading_deg = heading_rad.to_degrees();
        (heading_deg + 360.0) % 360.0
    }

    pub fn magnetic_field_strength(&self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn inclination(&self) -> f64 {
        let h = (self.x * self.x + self.y * self.y).sqrt();
        (self.z / h).atan().to_degrees()
    }
}

// ============================================================================
// GPS / Location
// ============================================================================

#[derive(Debug, Clone)]
pub struct LocationData {
    pub latitude: f64,
    pub longitude: f64,
    pub altitude: f64,
    pub accuracy: f64,
    pub altitude_accuracy: f64,
    pub speed: f64,
    pub heading: f64,
    pub timestamp: u64,
}

impl LocationData {
    pub fn new(latitude: f64, longitude: f64) -> Self {
        Self {
            latitude,
            longitude,
            altitude: 0.0,
            accuracy: 0.0,
            altitude_accuracy: 0.0,
            speed: 0.0,
            heading: 0.0,
            timestamp: current_timestamp(),
        }
    }

    pub fn distance_to(&self, other: &LocationData) -> f64 {
        const EARTH_RADIUS_M: f64 = 6371000.0;
        
        let lat1 = self.latitude.to_radians();
        let lat2 = other.latitude.to_radians();
        let dlat = (other.latitude - self.latitude).to_radians();
        let dlon = (other.longitude - self.longitude).to_radians();

        let a = (dlat / 2.0).sin().powi(2) 
            + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
        let c = 2.0 * a.sqrt().asin();
        
        EARTH_RADIUS_M * c
    }

    pub fn bearing_to(&self, other: &LocationData) -> f64 {
        let lat1 = self.latitude.to_radians();
        let lat2 = other.latitude.to_radians();
        let dlon = (other.longitude - self.longitude).to_radians();

        let y = dlon.sin() * lat2.cos();
        let x = lat1.cos() * lat2.sin() - lat1.sin() * lat2.cos() * dlon.cos();
        
        ((y / x).atan().to_degrees() + 360.0) % 360.0
    }

    pub fn speed_kmh(&self) -> f64 {
        self.speed * 3.6
    }

    pub fn speed_mph(&self) -> f64 {
        self.speed * 2.237
    }

    pub fn is_valid(&self) -> bool {
        self.latitude != 0.0 && self.longitude != 0.0 && self.accuracy > 0.0
    }
}

// ============================================================================
// Barometer
// ============================================================================

#[derive(Debug, Clone)]
pub struct BarometerData {
    pub pressure: f64,
    pub timestamp: u64,
}

impl BarometerData {
    pub fn new(pressure_hpa: f64) -> Self {
        Self {
            pressure: pressure_hpa,
            timestamp: current_timestamp(),
        }
    }

    pub fn pressure_hpa(&self) -> f64 {
        self.pressure
    }

    pub fn pressure_kpa(&self) -> f64 {
        self.pressure / 10.0
    }

    pub fn pressure_atm(&self) -> f64 {
        self.pressure / 1013.25
    }

    pub fn estimated_altitude(&self) -> f64 {
        const SEA_LEVEL_PRESSURE: f64 = 1013.25;
        let altitude = 44330.0 * (1.0 - (self.pressure / SEA_LEVEL_PRESSURE).powf(1.0 / 5.255));
        altitude
    }

    pub fn relative_altitude(&self, reference_pressure: f64) -> f64 {
        let altitude = 44330.0 * (1.0 - (self.pressure / reference_pressure).powf(1.0 / 5.255));
        altitude
    }
}

// ============================================================================
// Light Sensor
// ============================================================================

#[derive(Debug, Clone)]
pub struct LightData {
    pub lux: f64,
    pub timestamp: u64,
}

impl LightData {
    pub fn new(lux: f64) -> Self {
        Self {
            lux,
            timestamp: current_timestamp(),
        }
    }

    pub fn brightness_level(&self) -> BrightnessLevel {
        match self.lux {
            0.0..=10.0 => BrightnessLevel::Dark,
            10.0..=50.0 => BrightnessLevel::Dim,
            50.0..=500.0 => BrightnessLevel::Normal,
            500.0..=10000.0 => BrightnessLevel::Bright,
            _ => BrightnessLevel::VeryBright,
        }
    }

    pub fn estimated_screen_brightness(&self) -> f64 {
        match self.brightness_level() {
            BrightnessLevel::Dark => 0.1,
            BrightnessLevel::Dim => 0.3,
            BrightnessLevel::Normal => 0.6,
            BrightnessLevel::Bright => 0.8,
            BrightnessLevel::VeryBright => 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BrightnessLevel {
    Dark,
    Dim,
    Normal,
    Bright,
    VeryBright,
}

// ============================================================================
// Proximity Sensor
// ============================================================================

#[derive(Debug, Clone)]
pub struct ProximityData {
    pub is_near: bool,
    pub distance_cm: f64,
    pub timestamp: u64,
}

impl ProximityData {
    pub fn new(is_near: bool) -> Self {
        Self {
            is_near,
            distance_cm: if is_near { 1.0 } else { 5.0 },
            timestamp: current_timestamp(),
        }
    }

    pub fn with_distance(is_near: bool, distance_cm: f64) -> Self {
        Self {
            is_near,
            distance_cm,
            timestamp: current_timestamp(),
        }
    }
}

// ============================================================================
// Step Counter / Pedometer
// ============================================================================

#[derive(Debug, Clone)]
pub struct StepData {
    pub steps: u64,
    pub timestamp: u64,
    pub stride_length: f64,
}

impl StepData {
    pub fn new(steps: u64) -> Self {
        Self {
            steps,
            timestamp: current_timestamp(),
            stride_length: 0.75,
        }
    }

    pub fn distance_meters(&self) -> f64 {
        self.steps as f64 * self.stride_length
    }

    pub fn distance_km(&self) -> f64 {
        self.distance_meters() / 1000.0
    }

    pub fn calories_burned(&self, weight_kg: f64) -> f64 {
        let distance_km = self.distance_km();
        let met = 3.5;
        let hours = 0.0;
        let calories = met * weight_kg * (1.0 + hours);
        distance_km * weight_kg * 0.5
    }
}

// ============================================================================
// Heart Rate Sensor
// ============================================================================

#[derive(Debug, Clone)]
pub struct HeartRateData {
    pub bpm: u32,
    pub quality: SensorAccuracy,
    pub timestamp: u64,
}

impl HeartRateData {
    pub fn new(bpm: u32) -> Self {
        Self {
            bpm,
            quality: SensorAccuracy::Medium,
            timestamp: current_timestamp(),
        }
    }

    pub fn with_quality(bpm: u32, quality: SensorAccuracy) -> Self {
        Self {
            bpm,
            quality,
            timestamp: current_timestamp(),
        }
    }

    pub fn is_normal(&self) -> bool {
        matches!(self.bpm, 60..=100)
    }

    pub fn zone(&self) -> HeartRateZone {
        match self.bpm {
            0..=99 => HeartRateZone::Rest,
            100..=119 => HeartRateZone::WarmUp,
            120..=139 => HeartRateZone::FatBurn,
            140..=159 => HeartRateZone::Cardio,
            _ => HeartRateZone::Peak,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeartRateZone {
    Rest,
    WarmUp,
    FatBurn,
    Cardio,
    Peak,
}

// ============================================================================
// Camera
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CameraPosition {
    Front,
    Back,
}

#[derive(Debug, Clone)]
pub struct CameraConfig {
    pub position: CameraPosition,
    pub resolution_width: u32,
    pub resolution_height: u32,
    pub fps: u32,
    pub flash_enabled: bool,
    pub auto_focus: bool,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            position: CameraPosition::Back,
            resolution_width: 1920,
            resolution_height: 1080,
            fps: 30,
            flash_enabled: false,
            auto_focus: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CameraFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub format: PixelFormat,
    pub timestamp: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PixelFormat {
    RGBA,
    RGB,
    YUV420,
    JPEG,
}

impl CameraFrame {
    pub fn size_bytes(&self) -> usize {
        self.data.len()
    }

    pub fn aspect_ratio(&self) -> f64 {
        self.width as f64 / self.height as f64
    }

    pub fn to_rgb(&self) -> Option<Vec<u8>> {
        match self.format {
            PixelFormat::RGB => Some(self.data.clone()),
            PixelFormat::RGBA => {
                let mut rgb = Vec::with_capacity((self.width * self.height * 3) as usize);
                for chunk in self.data.chunks(4) {
                    if chunk.len() >= 3 {
                        rgb.extend_from_slice(&chunk[..3]);
                    }
                }
                Some(rgb)
            }
            _ => None,
        }
    }
}

// ============================================================================
// Sensor Manager
// ============================================================================

pub struct SensorManager {
    sensors: HashMap<SensorType, SensorState>,
    listeners: HashMap<SensorType, Vec<Arc<Mutex<SensorListener>>>>,
    sampling_rate: Duration,
    is_running: bool,
}

struct SensorState {
    enabled: bool,
    last_data: Option<SensorData>,
}

use std::collections::HashMap;

impl SensorManager {
    pub fn new() -> Self {
        Self {
            sensors: HashMap::new(),
            listeners: HashMap::new(),
            sampling_rate: Duration::from_millis(100),
            is_running: false,
        }
    }

    pub fn is_available(&self, sensor_type: SensorType) -> bool {
        self.sensors.contains_key(&sensor_type)
    }

    pub fn enable(&mut self, sensor_type: SensorType) -> bool {
        if !self.sensors.contains_key(&sensor_type) {
            self.sensors.insert(sensor_type, SensorState {
                enabled: true,
                last_data: None,
            });
            self.listeners.insert(sensor_type, Vec::new());
            true
        } else {
            if let Some(state) = self.sensors.get_mut(&sensor_type) {
                state.enabled = true;
            }
            true
        }
    }

    pub fn disable(&mut self, sensor_type: SensorType) {
        if let Some(state) = self.sensors.get_mut(&sensor_type) {
            state.enabled = false;
        }
    }

    pub fn set_sampling_rate(&mut self, rate: Duration) {
        self.sampling_rate = rate;
    }

    pub fn start(&mut self) {
        self.is_running = true;
        for (sensor_type, state) in &mut self.sensors {
            if state.enabled {
                println!("Started sensor: {:?}", sensor_type);
            }
        }
    }

    pub fn stop(&mut self) {
        self.is_running = false;
        for sensor_type in self.sensors.keys() {
            println!("Stopped sensor: {:?}", sensor_type);
        }
    }

    pub fn add_listener(&mut self, sensor_type: SensorType, listener: Arc<Mutex<SensorListener>>) {
        self.listeners.entry(sensor_type).or_insert_with(Vec::new).push(listener);
    }

    pub fn remove_listener(&mut self, sensor_type: SensorType, listener_id: &str) {
        if let Some(listeners) = self.listeners.get_mut(&sensor_type) {
            listeners.retain(|l| {
                let l = l.lock().unwrap();
                l.id != listener_id
            });
        }
    }

    pub fn get_last_data(&self, sensor_type: SensorType) -> Option<&SensorData> {
        self.sensors.get(&sensor_type).and_then(|s| s.last_data.as_ref())
    }

    pub fn update(&mut self, sensor_type: SensorType, data: SensorData) {
        if let Some(state) = self.sensors.get_mut(&sensor_type) {
            state.last_data = Some(data.clone());
        }

        if let Some(listeners) = self.listeners.get(&sensor_type) {
            for listener in listeners {
                if let Ok(mut l) = listener.try_lock() {
                    l.on_sensor_data(data.clone());
                }
            }
        }
    }
}

impl Default for SensorManager {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Sensor Listener
// ============================================================================

#[derive(Debug)]
pub struct SensorListener {
    pub id: String,
    callbacks: Vec<Box<dyn Fn(SensorData) + Send + Sync>>,
}

impl SensorListener {
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_string(),
            callbacks: Vec::new(),
        }
    }

    pub fn on_sensor_data(&mut self, data: SensorData) {
        for callback in &self.callbacks {
            callback(data.clone());
        }
    }
}

// ============================================================================
// Sensor Fusion
// ============================================================================

pub struct SensorFusion {
    accel: Option<AccelerometerData>,
    gyro: Option<GyroscopeData>,
    mag: Option<MagnetometerData>,
    fused_orientation: [f64; 4],
    last_update: Option<Instant>,
}

impl SensorFusion {
    pub fn new() -> Self {
        Self {
            accel: None,
            gyro: None,
            mag: None,
            fused_orientation: [0.0, 0.0, 0.0, 1.0],
            last_update: None,
        }
    }

    pub fn update_accelerometer(&mut self, data: AccelerometerData) {
        self.accel = Some(data);
        self.fuse();
    }

    pub fn update_gyroscope(&mut self, data: GyroscopeData) {
        self.gyro = Some(data);
        self.fuse();
    }

    pub fn update_magnetometer(&mut self, data: MagnetometerData) {
        self.mag = Some(data);
        self.fuse();
    }

    fn fuse(&mut self) {
        let now = Instant::now();
        let dt = self.last_update.map(|t| now - t).unwrap_or(Duration::ZERO);
        self.last_update = Some(now);

        if let (Some(accel), Some(gyro)) = (&self.accel, &self.gyro) {
            let alpha = 0.98;
            let beta = 1.0 - alpha;

            let (ax, ay, az) = (accel.x, accel.y, accel.z);
            let (gx, gy, gz) = (gyro.x, gyro.y, gyro.z);

            let pitch = ay.atan2(az);
            let roll = (-ax).atan2((ay * ay + az * az).sqrt());
            
            let dt_s = dt.as_secs_f64();
            let fused_pitch = self.fused_orientation[0] + gx * dt_s * alpha + pitch * beta;
            let fused_roll = self.fused_orientation[1] + gy * dt_s * alpha + roll * beta;

            self.fused_orientation[0] = fused_pitch;
            self.fused_orientation[1] = fused_roll;
        }
    }

    pub fn get_pitch(&self) -> f64 {
        self.fused_orientation[0].to_degrees()
    }

    pub fn get_roll(&self) -> f64 {
        self.fused_orientation[1].to_degrees()
    }

    pub fn get_yaw(&self) -> f64 {
        if let Some(mag) = &self.mag {
            mag.heading()
        } else {
            0.0
        }
    }
}

impl Default for SensorFusion {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Permissions
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum PermissionStatus {
    Granted,
    Denied,
    Restricted,
    NotDetermined,
}

pub struct PermissionManager;

impl PermissionManager {
    pub fn check_location() -> PermissionStatus {
        PermissionStatus::NotDetermined
    }

    pub fn check_camera() -> PermissionStatus {
        PermissionStatus::NotDetermined
    }

    pub fn check_sensors() -> PermissionStatus {
        PermissionStatus::Granted
    }

    pub fn request_location() -> PermissionStatus {
        println!("Requesting location permission");
        PermissionStatus::NotDetermined
    }

    pub fn request_camera() -> PermissionStatus {
        println!("Requesting camera permission");
        PermissionStatus::NotDetermined
    }

    pub fn should_show_rationale(sensor_type: SensorType) -> bool {
        matches!(sensor_type, SensorType::GPS | SensorType::Camera)
    }
}

// ============================================================================
// Platform-specific implementations
// ============================================================================

pub struct IosSensorManager;

impl IosSensorManager {
    pub fn new() -> Self {
        Self
    }

    pub fn start_updates(&mut self, sensor_type: SensorType) {
        println!("iOS: Starting {} updates", sensor_type.name());
    }

    pub fn stop_updates(&mut self, sensor_type: SensorType) {
        println!("iOS: Stopping {} updates", sensor_type.name());
    }
}

impl Default for IosSensorManager {
    fn default() -> Self {
        Self::new()
    }
}

pub struct AndroidSensorManager;

impl AndroidSensorManager {
    pub fn new() -> Self {
        Self
    }

    pub fn register_listener(&mut self, sensor_type: SensorType, delay_ms: i32) {
        println!("Android: Registering listener for {} with delay {}ms", sensor_type.name(), delay_ms);
    }

    pub fn unregister_listener(&mut self, sensor_type: SensorType) {
        println!("Android: Unregistering listener for {}", sensor_type.name());
    }

    pub fn get_supported_sensors(&self) -> Vec<SensorType> {
        SensorType::is_available()
    }
}

impl Default for AndroidSensorManager {
    fn default() -> Self {
        Self::new()
    }
}

}











}


}





