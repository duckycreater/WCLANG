//! Audio module - spatial audio, streaming, effects
//! Phase 7: Game Engine

use std::{
    collections::HashMap,
    f32::consts::PI,
    fmt::Debug,
    sync::{Arc, RwLock},
};

use crate::Vec2;

// ============================================================================
// Configuration and Types
// ============================================================================

/// Audio format
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioFormat {
    Mono8,
    Mono16,
    Stereo8,
    Stereo16,
    F32,
}

/// Sample rate
pub const SAMPLE_RATE: u32 = 44100;

/// Channel count
pub const CHANNELS: u16 = 2;

/// Audio configuration
#[derive(Debug, Clone)]
pub struct AudioConfig {
    pub sample_rate: u32,
    pub channels: u16,
    pub buffer_size: usize,
    pub master_volume: f32,
    pub spatial_enabled: bool,
}

impl Default for AudioConfig {
    fn default() -> Self {
        Self {
            sample_rate: SAMPLE_RATE,
            channels: CHANNELS,
            buffer_size: 1024,
            master_volume: 1.0,
            spatial_enabled: true,
        }
    }
}

// ============================================================================
// Audio Buffer
// ============================================================================

/// Audio buffer for storing audio data
#[derive(Clone)]
pub struct AudioBuffer {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
    pub frame_count: usize,
}

impl AudioBuffer {
    pub fn new(sample_rate: u32, channels: u16, frame_count: usize) -> Self {
        let total_samples = frame_count * channels as usize;
        Self {
            samples: vec![0.0; total_samples],
            sample_rate,
            channels,
            frame_count,
        }
    }

    pub fn from_samples(samples: Vec<f32>, sample_rate: u32, channels: u16) -> Self {
        let frame_count = samples.len() / channels as usize;
        Self {
            samples,
            sample_rate,
            channels,
            frame_count,
        }
    }

    pub fn get_sample(&self, frame: usize, channel: usize) -> f32 {
        let idx = frame * self.channels as usize + channel as usize;
        self.samples.get(idx).copied().unwrap_or(0.0)
    }

    pub fn set_sample(&mut self, frame: usize, channel: usize, value: f32) {
        let idx = frame * self.channels as usize + channel as usize;
        if idx < self.samples.len() {
            self.samples[idx] = value;
        }
    }

    pub fn get_frame(&self, frame: usize) -> Vec<f32> {
        let start = frame * self.channels as usize;
        let end = start + self.channels as usize;
        self.samples[start..end.min(self.samples.len())].to_vec()
    }

    pub fn mix(&self, other: &AudioBuffer, gain: f32) -> AudioBuffer {
        let frame_count = self.frame_count.min(other.frame_count);
        let mut result = AudioBuffer::new(self.sample_rate, self.channels, frame_count);

        for frame in 0..frame_count {
            for channel in 0..self.channels as usize {
                let s1 = self.get_sample(frame, channel);
                let s2 = other.get_sample(frame, channel);
                result.set_sample(
                    frame,
                    channel,
                    (s1 + s2 * gain).clamp(-1.0, 1.0),
                );
            }
        }

        result
    }

    pub fn apply_gain(&mut self, gain: f32) {
        for sample in &mut self.samples {
            *sample = (*sample * gain).clamp(-1.0, 1.0);
        }
    }

    pub fn append(&mut self, other: &AudioBuffer) {
        if other.channels != self.channels || other.sample_rate != self.sample_rate {
            return;
        }
        self.samples.extend_from_slice(&other.samples);
        self.frame_count += other.frame_count;
    }

    pub fn resize(&mut self, new_frame_count: usize) {
        let new_size = new_frame_count * self.channels as usize;
        self.samples.resize(new_size, 0.0);
        self.frame_count = new_frame_count;
    }

    pub fn to_mono(&self) -> AudioBuffer {
        if self.channels == 1 {
            return self.clone();
        }

        let mut mono = AudioBuffer::new(self.sample_rate, 1, self.frame_count);
        for frame in 0..self.frame_count {
            let sum: f32 = (0..self.channels as usize)
                .map(|ch| self.get_sample(frame, ch))
                .sum();
            mono.set_sample(frame, 0, sum / self.channels as f32);
        }
        mono
    }

    pub fn reverse(&mut self) {
        let samples_per_channel = self.frame_count;
        for ch in 0..self.channels as usize {
            let offset = ch;
            let slice = &mut self.samples[offset..];
            for i in 0..samples_per_channel / 2 {
                slice.swap(i, samples_per_channel - 1 - i);
            }
        }
    }

    pub fn fade_in(&mut self, start_frame: usize, duration_frames: usize) {
        for frame in start_frame..(start_frame + duration_frames).min(self.frame_count) {
            let t = (frame - start_frame) as f32 / duration_frames as f32;
            for ch in 0..self.channels as usize {
                let sample = self.get_sample(frame, ch);
                self.set_sample(frame, ch, sample * t);
            }
        }
    }

    pub fn fade_out(&mut self, end_frame: usize, duration_frames: usize) {
        let start = end_frame.saturating_sub(duration_frames);
        for frame in start..end_frame {
            let t = 1.0 - (frame - start) as f32 / duration_frames as f32;
            for ch in 0..self.channels as usize {
                let sample = self.get_sample(frame, ch);
                self.set_sample(frame, ch, sample * t);
            }
        }
    }

    pub fn normalize(&mut self, target_db: f32) {
        let target_amplitude = 10f32.powf(target_db / 20.0);
        let max_amplitude = self
            .samples
            .iter()
            .map(|s| s.abs())
            .fold(0.0f32, f32::max);

        if max_amplitude > 0.0 {
            let gain = target_amplitude / max_amplitude;
            self.apply_gain(gain);
        }
    }

    pub fn duration_ms(&self) -> u64 {
        (self.frame_count as u64 * 1000) / self.sample_rate as u64
    }
}

impl Debug for AudioBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioBuffer")
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .field("frame_count", &self.frame_count)
            .finish()
    }
}

// ============================================================================
// Audio Source
// ============================================================================

/// Audio source state
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AudioSourceState {
    Stopped,
    Playing,
    Paused,
}

/// Audio source for playback
#[derive(Debug, Clone)]
pub struct AudioSource {
    pub buffer: Option<AudioBuffer>,
    pub state: AudioSourceState,
    pub position: usize,
    pub loop_enabled: bool,
    pub volume: f32,
    pub pitch: f32,
    pub pan: f32,
    pub playback_rate: f32,
    pub offset_ms: u64,
}

impl AudioSource {
    pub fn new() -> Self {
        Self {
            buffer: None,
            state: AudioSourceState::Stopped,
            position: 0,
            loop_enabled: false,
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            playback_rate: 1.0,
            offset_ms: 0,
        }
    }

    pub fn with_buffer(buffer: AudioBuffer) -> Self {
        Self {
            buffer: Some(buffer),
            state: AudioSourceState::Stopped,
            position: 0,
            loop_enabled: false,
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            playback_rate: 1.0,
            offset_ms: 0,
        }
    }

    pub fn load(buffer: AudioBuffer) -> Arc<RwLock<Self>> {
        Arc::new(RwLock::new(Self::with_buffer(buffer)))
    }

    pub fn play(&mut self) {
        if self.buffer.is_some() {
            self.state = AudioSourceState::Playing;
        }
    }

    pub fn pause(&mut self) {
        if self.state == AudioSourceState::Playing {
            self.state = AudioSourceState::Paused;
        }
    }

    pub fn stop(&mut self) {
        self.state = AudioSourceState::Stopped;
        self.position = 0;
    }

    pub fn seek(&mut self, frame: usize) {
        if let Some(ref buffer) = self.buffer {
            self.position = frame.min(buffer.frame_count.saturating_sub(1));
        }
    }

    pub fn seek_ms(&mut self, ms: u64) {
        if let Some(ref buffer) = self.buffer {
            let frame = ((ms * buffer.sample_rate as u64) / 1000) as usize;
            self.seek(frame);
        }
    }

    pub fn get_position(&self) -> usize {
        self.position
    }

    pub fn get_duration(&self) -> usize {
        self.buffer.as_ref().map(|b| b.frame_count).unwrap_or(0)
    }

    pub fn is_playing(&self) -> bool {
        self.state == AudioSourceState::Playing
    }

    pub fn is_finished(&self) -> bool {
        if let Some(ref buffer) = self.buffer {
            self.position >= buffer.frame_count && !self.loop_enabled
        } else {
            true
        }
    }

    pub fn fill_buffer(&mut self, output: &mut [f32], channels: u16) -> usize {
        if self.state != AudioSourceState::Playing {
            return 0;
        }

        let Some(ref buffer) = self.buffer else {
            return 0;
        };

        let mut samples_filled = 0;
        let frames_to_fill = output.len() / channels as usize;

        for frame in 0..frames_to_fill {
            if self.position >= buffer.frame_count {
                if self.loop_enabled {
                    self.position = 0;
                } else {
                    self.state = AudioSourceState::Stopped;
                    break;
                }
            }

            let src_frame = (self.position as f32 * self.playback_rate) as usize;
            for ch in 0..channels as usize {
                let src_ch = if buffer.channels == 1 {
                    0
                } else {
                    ch.min(buffer.channels as usize - 1)
                };

                let sample = if src_frame < buffer.frame_count {
                    buffer.get_sample(src_frame, src_ch)
                } else {
                    0.0
                };

                // Apply volume and panning
                let (left_gain, right_gain) = Self::calculate_pan_gains(self.pan);
                let gain = self.volume;
                let out_sample = match ch {
                    0 => sample * gain * left_gain,
                    1 => sample * gain * right_gain,
                    _ => sample * gain,
                };

                output[frame * channels as usize + ch] = out_sample.clamp(-1.0, 1.0);
                samples_filled += 1;
            }

            self.position += 1;
        }

        samples_filled
    }

    fn calculate_pan_gains(pan: f32) -> (f32, f32) {
        let pan = pan.clamp(-1.0, 1.0);
        // Equal power panning
        let angle = (pan + 1.0) * PI / 4.0;
        (angle.cos(), angle.sin())
    }
}

impl Default for AudioSource {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Spatial Audio
// ============================================================================

/// Listener for spatial audio
#[derive(Debug, Clone)]
pub struct AudioListener {
    pub position: Vec2,
    pub velocity: Vec2,
    pub forward: Vec2,
    pub up: Vec2,
    pub rolloff_factor: f32,
    pub reference_distance: f32,
    pub max_distance: f32,
    pub cone_inner_angle: f32,
    pub cone_outer_angle: f32,
    pub cone_outer_gain: f32,
}

impl AudioListener {
    pub fn new(position: Vec2) -> Self {
        Self {
            position,
            velocity: Vec2::ZERO,
            forward: Vec2::new(0.0, 1.0),
            up: Vec2::new(0.0, 0.0),
            rolloff_factor: 1.0,
            reference_distance: 1.0,
            max_distance: f32::MAX,
            cone_inner_angle: 360.0,
            cone_outer_angle: 360.0,
            cone_outer_gain: 0.0,
        }
    }

    pub fn set_position(&mut self, position: Vec2) {
        self.position = position;
    }

    pub fn set_orientation(&mut self, forward: Vec2, up: Vec2) {
        self.forward = forward;
        self.up = up;
    }
}

impl Default for AudioListener {
    fn default() -> Self {
        Self::new(Vec2::ZERO)
    }
}

/// Emitter for spatial audio
#[derive(Debug, Clone)]
pub struct SpatialEmitter {
    pub position: Vec2,
    pub velocity: Vec2,
    pub direction: Vec2,
    pub min_distance: f32,
    pub rolloff_factor: f32,
    pub max_distance: f32,
    pub volume: f32,
    pub is_looping: bool,
    pub pitch: f32,
}

impl SpatialEmitter {
    pub fn new(position: Vec2) -> Self {
        Self {
            position,
            velocity: Vec2::ZERO,
            direction: Vec2::new(0.0, 1.0),
            min_distance: 1.0,
            rolloff_factor: 1.0,
            max_distance: f32::MAX,
            volume: 1.0,
            is_looping: true,
            pitch: 1.0,
        }
    }

    pub fn calculate_gain(&self, listener: &AudioListener) -> f32 {
        let offset = self.position - listener.position;
        let distance = offset.length();

        if distance >= self.max_distance {
            return 0.0;
        }

        let mut gain = if distance <= self.min_distance {
            1.0
        } else {
            (self.min_distance / distance).powf(self.rolloff_factor)
        };

        // Directional attenuation
        let to_emitter = offset.normalize_or_zero();
        let angle = self.direction.dot(to_emitter).acos().to_degrees();

        if angle > self.direction.length().sqrt().atan2(1.0) * 180.0 / PI {
            let inner = self.min_distance;
            let outer = self.max_distance;
            let t = ((angle - inner) / (outer - inner)).clamp(0.0, 1.0);
            gain *= 1.0 - t;
        }

        gain * self.volume
    }

    pub fn calculate_doppler_shift(&self, listener: &AudioListener) -> f32 {
        let to_listener = listener.position - self.position;
        let distance = to_listener.length();

        if distance < 0.0001 {
            return 1.0;
        }

        let relative_velocity = (listener.velocity - self.velocity).dot(to_listener.normalize_or_zero());
        let speed_of_sound = 343.0; // m/s at sea level

        1.0 / (1.0 - relative_velocity / speed_of_sound)
    }
}

impl Default for SpatialEmitter {
    fn default() -> Self {
        Self::new(Vec2::ZERO)
    }
}

// ============================================================================
// Audio Effects
// ============================================================================

/// Audio effect trait
pub trait AudioEffect: Send + Sync {
    fn process(&self, input: &[f32], output: &mut [f32]);
    fn reset(&mut self);
}

/// Reverb effect using Freeverb algorithm
#[derive(Debug, Clone)]
pub struct ReverbEffect {
    pub wet: f32,
    pub dry: f32,
    pub room_size: f32,
    pub damping: f32,
    comb_delays: [usize; 8],
    allpass_delays: [usize; 4],
    comb_filters: [[f32; 8]; 8],
    allpass_filters: [[f32; 4]; 4],
}

impl ReverbEffect {
    pub fn new(sample_rate: u32) -> Self {
        let comb_count = 8;
        let allpass_count = 4;

        let base_delay = (0.001 * sample_rate as f32) as usize;

        let comb_delays: [usize; 8] = [
            base_delay * 23,
            base_delay * 29,
            base_delay * 37,
            base_delay * 41,
            base_delay * 43,
            base_delay * 47,
            base_delay * 53,
            base_delay * 59,
        ];

        let allpass_delays: [usize; 4] = [
            base_delay * 5,
            base_delay * 12,
            base_delay * 19,
            base_delay * 27,
        ];

        Self {
            wet: 0.5,
            dry: 0.5,
            room_size: 0.5,
            damping: 0.5,
            comb_delays,
            allpass_delays,
            comb_filters: [[0.0; 8]; 8],
            allpass_filters: [[0.0; 4]; 4],
        }
    }

    fn process_comb(&mut self, input: f32, index: usize) -> f32 {
        let delay = self.comb_delays[index];
        let feedback = self.room_size * 0.28 + 0.7;
        let filter = self.damping;

        self.comb_filters[index][index] = input + self.comb_filters[index][index] * feedback * (1.0 - filter);
        
        // Simplified comb filter
        (self.comb_filters[index][index] + input) * 0.015
    }

    fn process_allpass(&mut self, input: f32, index: usize) -> f32 {
        let buffer = self.allpass_filters[index][index];
        let output = -input + buffer;
        self.allpass_filters[index][index] = input + buffer * 0.5;
        output
    }
}

impl AudioEffect for ReverbEffect {
    fn process(&self, input: &[f32], output: &mut [f32]) {
        for (i, sample) in input.iter().enumerate() {
            let mut wet_sample = 0.0f32;

            // Process parallel comb filters
            for j in 0..8 {
                wet_sample += self.process_comb(*sample, j);
            }

            // Process series allpass filters
            for j in 0..4 {
                wet_sample = self.process_allpass(wet_sample, j);
            }

            output[i] = wet_sample * self.wet + sample * self.dry;
        }
    }

    fn reset(&mut self) {
        self.comb_filters = [[0.0; 8]; 8];
        self.allpass_filters = [[0.0; 4]; 4];
    }
}

/// Delay effect
#[derive(Debug, Clone)]
pub struct DelayEffect {
    pub wet: f32,
    pub dry: f32,
    pub delay_ms: f32,
    pub feedback: f32,
    buffer: Vec<f32>,
    write_pos: usize,
    sample_rate: u32,
}

impl DelayEffect {
    pub fn new(sample_rate: u32) -> Self {
        let max_delay_ms = 2000.0;
        let buffer_size = ((max_delay_ms * sample_rate as f32) / 1000.0) as usize;
        
        Self {
            wet: 0.5,
            dry: 0.5,
            delay_ms: 500.0,
            feedback: 0.5,
            buffer: vec![0.0; buffer_size],
            write_pos: 0,
            sample_rate,
        }
    }

    pub fn set_delay(&mut self, ms: f32) {
        self.delay_ms = ms.clamp(0.0, 2000.0);
    }

    fn get_delay_samples(&self) -> usize {
        ((self.delay_ms * self.sample_rate as f32) / 1000.0) as usize
    }

    fn read_delayed(&self) -> f32 {
        let delay_samples = self.get_delay_samples();
        let read_pos = (self.write_pos + self.buffer.len() - delay_samples) % self.buffer.len();
        self.buffer[read_pos]
    }
}

impl AudioEffect for DelayEffect {
    fn process(&self, input: &[f32], output: &mut [f32]) {
        for (i, &sample) in input.iter().enumerate() {
            let delayed = self.buffer[(self.write_pos + i) % self.buffer.len()];
            output[i] = sample * self.dry + delayed * self.wet;
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }
}

/// Equalizer effect
#[derive(Debug, Clone)]
pub struct EQEffect {
    pub low_gain: f32,
    pub mid_gain: f32,
    pub high_gain: f32,
    pub low_freq: f32,
    pub mid_freq: f32,
    pub high_freq: f32,
    sample_rate: u32,
}

impl EQEffect {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            low_gain: 1.0,
            mid_gain: 1.0,
            high_gain: 1.0,
            low_freq: 200.0,
            mid_freq: 1000.0,
            high_freq: 5000.0,
            sample_rate,
        }
    }

    fn process_sample(&self, sample: f32) -> f32 {
        // Simplified 3-band EQ using shelf filters
        let low = sample * self.low_gain;
        let mid = sample * self.mid_gain;
        let high = sample * self.high_gain;
        (low + mid + high) / 3.0
    }
}

impl AudioEffect for EQEffect {
    fn process(&self, input: &[f32], output: &mut [f32]) {
        for (i, &sample) in input.iter().enumerate() {
            output[i] = self.process_sample(sample);
        }
    }

    fn reset(&mut self) {}
}

/// Distortion effect
#[derive(Debug, Clone)]
pub struct DistortionEffect {
    pub drive: f32,
    pub wet: f32,
    pub dry: f32,
    pub tone: f32,
}

impl DistortionEffect {
    pub fn new() -> Self {
        Self {
            drive: 0.5,
            wet: 0.5,
            dry: 0.5,
            tone: 0.5,
        }
    }

    fn process_sample(&self, sample: f32) -> f32 {
        let gain = 1.0 + self.drive * 10.0;
        let distorted = (sample * gain).tanh() / (sample * gain).abs();
        distorted * (1.0 - self.tone) + sample * self.tone
    }
}

impl AudioEffect for DistortionEffect {
    fn process(&self, input: &[f32], output: &mut [f32]) {
        for (i, &sample) in input.iter().enumerate() {
            let distorted = self.process_sample(sample);
            output[i] = distorted * self.wet + sample * self.dry;
        }
    }

    fn reset(&mut self) {}
}

impl Default for DistortionEffect {
    fn default() -> Self {
        Self::new()
    }
}

/// Compressor effect
#[derive(Debug, Clone)]
pub struct CompressorEffect {
    pub threshold: f32,
    pub ratio: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub makeup_gain: f32,
    sample_rate: u32,
    envelope: f32,
}

impl CompressorEffect {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            threshold: 0.5,
            ratio: 4.0,
            attack_ms: 10.0,
            release_ms: 100.0,
            makeup_gain: 1.0,
            sample_rate,
            envelope: 0.0,
        }
    }

    fn process_sample(&mut self, sample: f32) -> f32 {
        let input_level = sample.abs();
        
        let attack_coeff = (-1.0 / (self.attack_ms * self.sample_rate as f32 / 1000.0)).exp();
        let release_coeff = (-1.0 / (self.release_ms * self.sample_rate as f32 / 1000.0)).exp();

        if input_level > self.envelope {
            self.envelope = attack_coeff * self.envelope + (1.0 - attack_coeff) * input_level;
        } else {
            self.envelope = release_coeff * self.envelope + (1.0 - release_coeff) * input_level;
        }

        let gain_reduction = if self.envelope > self.threshold {
            let db_over = 20.0 * (self.envelope / self.threshold).log10();
            let db_reduction = db_over * (1.0 - 1.0 / self.ratio);
            10.0_f32.powf(-db_reduction / 20.0)
        } else {
            1.0
        };

        sample * gain_reduction * self.makeup_gain
    }
}

impl AudioEffect for CompressorEffect {
    fn process(&self, input: &[f32], output: &mut [f32]) {
        for (i, &sample) in input.iter().enumerate() {
            output[i] = self.process_sample(sample);
        }
    }

    fn reset(&mut self) {
        self.envelope = 0.0;
    }
}

impl Default for CompressorEffect {
    fn default() -> Self {
        Self::new(SAMPLE_RATE)
    }
}

// ============================================================================
// Procedural Synthesis
// ============================================================================

/// Oscillator waveform type
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Waveform {
    Sine,
    Square,
    Sawtooth,
    Triangle,
    Noise,
}

/// Oscillator for procedural audio generation
#[derive(Debug, Clone)]
pub struct Oscillator {
    pub waveform: Waveform,
    pub frequency: f32,
    pub amplitude: f32,
    pub phase: f32,
    pub duty_cycle: f32,
}

impl Oscillator {
    pub fn new(waveform: Waveform, frequency: f32) -> Self {
        Self {
            waveform,
            frequency,
            amplitude: 1.0,
            phase: 0.0,
            duty_cycle: 0.5,
        }
    }

    pub fn set_frequency(&mut self, frequency: f32) {
        self.frequency = frequency;
    }

    pub fn set_amplitude(&mut self, amplitude: f32) {
        self.amplitude = amplitude.clamp(0.0, 1.0);
    }

    pub fn process(&mut self, sample_rate: u32) -> f32 {
        let phase_increment = self.frequency / sample_rate as f32;
        let sample = match self.waveform {
            Waveform::Sine => self.sine_sample(),
            Waveform::Square => self.square_sample(),
            Waveform::Sawtooth => self.sawtooth_sample(),
            Waveform::Triangle => self.triangle_sample(),
            Waveform::Noise => self.noise_sample(),
        };

        self.phase += phase_increment;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }

        sample * self.amplitude
    }

    fn sine_sample(&self) -> f32 {
        (self.phase * 2.0 * PI).sin()
    }

    fn square_sample(&self) -> f32 {
        if self.phase < self.duty_cycle {
            1.0
        } else {
            -1.0
        }
    }

    fn sawtooth_sample(&self) -> f32 {
        2.0 * self.phase - 1.0
    }

    fn triangle_sample(&self) -> f32 {
        if self.phase < 0.5 {
            4.0 * self.phase - 1.0
        } else {
            3.0 - 4.0 * self.phase
        }
    }

    fn noise_sample(&self) -> f32 {
        use std::collections::hash_map::RandomState;
        use std::hash::{BuildHasher, Hash, Hasher};
        
        let random_state = RandomState::new();
        let mut hasher = random_state.build_hasher();
        (std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos() ^ (self.phase as u128 * 1000))
            .hash(&mut hasher);
        let hash = hasher.finish();
        ((hash as f64 / u64::MAX as f64) * 2.0 - 1.0) as f32
    }

    pub fn fill_buffer(&mut self, buffer: &mut [f32], sample_rate: u32) {
        for sample in buffer.iter_mut() {
            *sample = self.process(sample_rate);
        }
    }

    pub fn to_buffer(&mut self, duration_ms: u32, sample_rate: u32) -> AudioBuffer {
        let frame_count = ((duration_ms as f32 * sample_rate as f32) / 1000.0) as usize;
        let mut buffer = AudioBuffer::new(sample_rate, 1, frame_count);
        self.fill_buffer(&mut buffer.samples, sample_rate);
        buffer
    }
}

/// ADSR envelope
#[derive(Debug, Clone)]
pub struct ADSREnvelope {
    pub attack: f32,   // seconds
    pub decay: f32,    // seconds
    pub sustain: f32,   // level (0-1)
    pub release: f32,   // seconds
    state: ADSRState,
    level: f32,
    sample_rate: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum ADSRState {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

impl ADSREnvelope {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            attack: 0.01,
            decay: 0.1,
            sustain: 0.7,
            release: 0.3,
            state: ADSRState::Idle,
            level: 0.0,
            sample_rate,
        }
    }

    pub fn trigger(&mut self) {
        self.state = ADSRState::Attack;
    }

    pub fn release(&mut self) {
        self.state = ADSRState::Release;
    }

    pub fn process(&mut self) -> f32 {
        let dt = 1.0 / self.sample_rate as f32;

        match self.state {
            ADSRState::Idle => 0.0,
            ADSRState::Attack => {
                let attack_rate = 1.0 / (self.attack * self.sample_rate as f32);
                self.level += attack_rate;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.state = ADSRState::Decay;
                }
                self.level
            }
            ADSRState::Decay => {
                let decay_rate = (1.0 - self.sustain) / (self.decay * self.sample_rate as f32);
                self.level -= decay_rate;
                if self.level <= self.sustain {
                    self.level = self.sustain;
                    self.state = ADSRState::Sustain;
                }
                self.level
            }
            ADSRState::Sustain => self.sustain,
            ADSRState::Release => {
                let release_rate = self.sustain / (self.release * self.sample_rate as f32);
                self.level -= release_rate;
                if self.level <= 0.0 {
                    self.level = 0.0;
                    self.state = ADSRState::Idle;
                }
                self.level
            }
        }
    }

    pub fn reset(&mut self) {
        self.state = ADSRState::Idle;
        self.level = 0.0;
    }

    pub fn is_active(&self) -> bool {
        self.state != ADSRState::Idle
    }

    pub fn fill_buffer(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process();
        }
    }
}

/// Polyphonic synthesizer
#[derive(Debug, Clone)]
pub struct Synthesizer {
    oscillators: Vec<Oscillator>,
    envelope: ADSREnvelope,
    filter_cutoff: f32,
    filter_resonance: f32,
    sample_rate: u32,
}

impl Synthesizer {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            oscillators: Vec::new(),
            envelope: ADSREnvelope::new(sample_rate),
            filter_cutoff: 1.0,
            filter_resonance: 0.0,
            sample_rate,
        }
    }

    pub fn add_oscillator(&mut self, waveform: Waveform, frequency: f32) {
        self.oscillators.push(Oscillator::new(waveform, frequency));
    }

    pub fn set_envelope(&mut self, attack: f32, decay: f32, sustain: f32, release: f32) {
        self.envelope.attack = attack;
        self.envelope.decay = decay;
        self.envelope.sustain = sustain;
        self.envelope.release = release;
    }

    pub fn note_on(&mut self, frequency: f32) {
        self.envelope.trigger();
        for osc in &mut self.oscillators {
            osc.set_frequency(frequency);
        }
    }

    pub fn note_off(&mut self) {
        self.envelope.release();
    }

    pub fn process(&mut self) -> f32 {
        let mut sample = 0.0f32;
        for osc in &mut self.oscillators {
            sample += osc.process(self.sample_rate);
        }
        sample /= self.oscillators.len() as f32;
        sample * self.envelope.process()
    }

    pub fn fill_buffer(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process();
        }
    }

    pub fn to_buffer(&mut self, duration_ms: u32) -> AudioBuffer {
        let frame_count = ((duration_ms as f32 * self.sample_rate as f32) / 1000.0) as usize;
        let mut buffer = AudioBuffer::new(self.sample_rate, 1, frame_count);
        self.fill_buffer(&mut buffer.samples);
        buffer
    }
}

/// Generate a tone
pub fn generate_tone(frequency: f32, duration_ms: u32, sample_rate: u32) -> AudioBuffer {
    let mut oscillator = Oscillator::new(Waveform::Sine, frequency);
    oscillator.to_buffer(duration_ms, sample_rate)
}

/// Generate white noise
pub fn generate_noise(duration_ms: u32, sample_rate: u32) -> AudioBuffer {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hash, Hasher};
    
    let frame_count = ((duration_ms as f32 * sample_rate as f32) / 1000.0) as usize;
    let random_state = RandomState::new();
    
    let samples: Vec<f32> = (0..frame_count)
        .map(|_| {
            let mut hasher = random_state.build_hasher();
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
                .hash(&mut hasher);
            let hash = hasher.finish();
            (hash as f64 / u64::MAX as f64 * 2.0 - 1.0) as f32
        })
        .collect();
    
    AudioBuffer::from_samples(samples, sample_rate, 1)
}

/// Generate DTMF tone
pub fn generate_dtmf(digit: char, duration_ms: u32, sample_rate: u32) -> AudioBuffer {
    let (low_freq, high_freq) = match digit {
        '1' => (697.0, 1209.0),
        '2' => (697.0, 1336.0),
        '3' => (697.0, 1477.0),
        '4' => (770.0, 1209.0),
        '5' => (770.0, 1336.0),
        '6' => (770.0, 1477.0),
        '7' => (852.0, 1209.0),
        '8' => (852.0, 1336.0),
        '9' => (852.0, 1477.0),
        '0' => (941.0, 1336.0),
        '*' => (941.0, 1209.0),
        '#' => (941.0, 1477.0),
        _ => (1000.0, 1000.0),
    };

    let mut osc1 = Oscillator::new(Waveform::Sine, low_freq);
    let mut osc2 = Oscillator::new(Waveform::Sine, high_freq);

    let frame_count = ((duration_ms as f32 * sample_rate as f32) / 1000.0) as usize;
    let mut buffer = AudioBuffer::new(sample_rate, 1, frame_count);

    for i in 0..frame_count {
        let sample = osc1.process(sample_rate) + osc2.process(sample_rate);
        buffer.set_sample(i, 0, sample * 0.5);
    }

    buffer
}

// ============================================================================
// Mixer
// ============================================================================

/// Audio mixer channel
#[derive(Debug, Clone)]
pub struct MixerChannel {
    pub name: String,
    pub volume: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub effects: Vec<Box<dyn AudioEffect>>,
}

impl MixerChannel {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            volume: 1.0,
            pan: 0.0,
            muted: false,
            solo: false,
            effects: Vec::new(),
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume.clamp(0.0, 2.0);
    }

    pub fn set_pan(&mut self, pan: f32) {
        self.pan = pan.clamp(-1.0, 1.0);
    }

    pub fn add_effect<E: AudioEffect + 'static>(&mut self, effect: E) {
        self.effects.push(Box::new(effect));
    }
}

/// Audio mixer
#[derive(Debug, Clone)]
pub struct Mixer {
    pub master_volume: f32,
    channels: HashMap<String, MixerChannel>,
    solo_active: bool,
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            master_volume: 1.0,
            channels: HashMap::new(),
            solo_active: false,
        }
    }

    pub fn add_channel(&mut self, name: &str) {
        self.channels.insert(name.to_string(), MixerChannel::new(name));
    }

    pub fn get_channel(&self, name: &str) -> Option<&MixerChannel> {
        self.channels.get(name)
    }

    pub fn get_channel_mut(&mut self, name: &str) -> Option<&mut MixerChannel> {
        self.channels.get_mut(name)
    }

    pub fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = volume.clamp(0.0, 2.0);
    }

    pub fn process(&self, input: &[f32], output: &mut [f32], channels: u16) {
        let mut mixed = vec![0.0f32; input.len()];

        for channel in self.channels.values() {
            if channel.muted {
                continue;
            }

            // Check solo
            if self.solo_active && !channel.solo {
                continue;
            }

            let (left_gain, right_gain) = calculate_pan_gains(channel.pan);

            for (i, &sample) in input.iter().enumerate() {
                let channel_idx = i % channels as usize;
                let gain = match channel_idx {
                    0 => left_gain,
                    1 => right_gain,
                    _ => 1.0,
                };
                mixed[i] += sample * channel.volume * gain;
            }
        }

        // Apply master volume and clip
        for (i, sample) in mixed.iter().enumerate() {
            output[i] = (sample * self.master_volume).clamp(-1.0, 1.0);
        }
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

fn calculate_pan_gains(pan: f32) -> (f32, f32) {
    let pan = pan.clamp(-1.0, 1.0);
    let angle = (pan + 1.0) * PI / 4.0;
    (angle.cos(), angle.sin())
}

// ============================================================================
// Audio Engine
// ============================================================================

/// Main audio engine
pub struct AudioEngine {
    config: AudioConfig,
    listener: AudioListener,
    mixer: Mixer,
    sources: HashMap<u64, Arc<RwLock<AudioSource>>>,
    spatial_emitters: HashMap<u64, SpatialEmitter>,
    active_effects: Vec<Box<dyn AudioEffect>>,
    source_id_counter: u64,
}

impl AudioEngine {
    pub fn new(config: AudioConfig) -> Self {
        let mut mixer = Mixer::new();
        mixer.add_channel("master");
        mixer.add_channel("sfx");
        mixer.add_channel("music");
        mixer.add_channel("voice");

        Self {
            config,
            listener: AudioListener::new(Vec2::ZERO),
            mixer,
            sources: HashMap::new(),
            spatial_emitters: HashMap::new(),
            active_effects: Vec::new(),
            source_id_counter: 0,
        }
    }

    pub fn with_default_config() -> Self {
        Self::new(AudioConfig::default())
    }

    pub fn set_listener_position(&mut self, position: Vec2) {
        self.listener.set_position(position);
    }

    pub fn set_listener_orientation(&mut self, forward: Vec2, up: Vec2) {
        self.listener.set_orientation(forward, up);
    }

    pub fn create_source(&mut self, buffer: AudioBuffer) -> u64 {
        let id = self.source_id_counter;
        self.source_id_counter += 1;
        let source = AudioSource::with_buffer(buffer);
        self.sources.insert(id, Arc::new(RwLock::new(source)));
        id
    }

    pub fn create_spatial_emitter(&mut self, position: Vec2) -> u64 {
        let id = self.source_id_counter;
        self.source_id_counter += 1;
        self.spatial_emitters.insert(id, SpatialEmitter::new(position));
        id
    }

    pub fn play(&mut self, source_id: u64) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.play();
                return true;
            }
        }
        false
    }

    pub fn pause(&mut self, source_id: u64) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.pause();
                return true;
            }
        }
        false
    }

    pub fn stop(&mut self, source_id: u64) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.stop();
                return true;
            }
        }
        false
    }

    pub fn set_volume(&mut self, source_id: u64, volume: f32) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.volume = volume.clamp(0.0, 1.0);
                return true;
            }
        }
        false
    }

    pub fn set_pitch(&mut self, source_id: u64, pitch: f32) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.pitch = pitch.clamp(0.1, 10.0);
                return true;
            }
        }
        false
    }

    pub fn set_loop(&mut self, source_id: u64, loop_enabled: bool) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.loop_enabled = loop_enabled;
                return true;
            }
        }
        false
    }

    pub fn seek(&mut self, source_id: u64, ms: u64) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(mut s) = source.write() {
                s.seek_ms(ms);
                return true;
            }
        }
        false
    }

    pub fn is_playing(&self, source_id: u64) -> bool {
        if let Some(source) = self.sources.get(&source_id) {
            if let Ok(s) = source.read() {
                return s.is_playing();
            }
        }
        false
    }

    pub fn remove_source(&mut self, source_id: u64) -> bool {
        self.sources.remove(&source_id).is_some()
    }

    pub fn update_spatial_emitter(&mut self, emitter_id: u64, position: Vec2) -> bool {
        if let Some(emitter) = self.spatial_emitters.get_mut(&emitter_id) {
            emitter.position = position;
            return true;
        }
        false
    }

    pub fn add_effect<E: AudioEffect + 'static>(&mut self, effect: E) {
        self.active_effects.push(Box::new(effect));
    }

    pub fn set_mixer_volume(&mut self, channel: &str, volume: f32) {
        if let Some(ch) = self.mixer.get_channel_mut(channel) {
            ch.set_volume(volume);
        }
    }

    pub fn render(&mut self, output: &mut [f32]) {
        // Mix all active sources
        let mut mixed = vec![0.0f32; output.len()];
        let channels = self.config.channels as usize;

        for source_arc in self.sources.values() {
            if let Ok(source) = source_arc.read() {
                if source.is_playing() {
                    let mut source_output = vec![0.0f32; output.len()];
                    let frames = source_output.len() / channels;
                    for frame in 0..frames {
                        let frame_start = frame * channels;
                        let frame_end = frame_start + channels;
                        let count = source.fill_buffer(
                            &mut source_output[frame_start..frame_end],
                            self.config.channels,
                        );
                        if count == 0 {
                            break;
                        }
                    }

                    // Apply spatial audio if enabled
                    for (emitter_id, emitter) in &self.spatial_emitters {
                        let gain = emitter.calculate_gain(&self.listener);
                        for (i, sample) in source_output.iter().enumerate() {
                            if i < mixed.len() {
                                mixed[i] += sample * gain;
                            }
                        }
                    }

                    // Or apply regular volume/pan
                    if self.spatial_emitters.is_empty() {
                        let (left_gain, right_gain) = calculate_pan_gains(source.pan);
                        for (i, &sample) in source_output.iter().enumerate() {
                            let gain = if i % 2 == 0 {
                                left_gain * source.volume
                            } else {
                                right_gain * source.volume
                            };
                            mixed[i] += sample * gain;
                        }
                    }
                }
            }
        }

        // Apply master volume and effects
        for (i, sample) in mixed.iter().enumerate() {
            let mut processed = *sample;
            for effect in &self.active_effects {
                let mut temp = vec![0.0f32; 1];
                effect.process(&[processed], &mut temp);
                processed = temp[0];
            }
            output[i] = (processed * self.mixer.master_volume).clamp(-1.0, 1.0);
        }
    }

    pub fn get_listener(&self) -> &AudioListener {
        &self.listener
    }

    pub fn get_config(&self) -> &AudioConfig {
        &self.config
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    pub fn active_source_count(&self) -> usize {
        self.sources
            .values()
            .filter(|s| {
                if let Ok(source) = s.read() {
                    source.is_playing()
                } else {
                    false
                }
            })
            .count()
    }

    pub fn clear(&mut self) {
        self.sources.clear();
        self.spatial_emitters.clear();
        self.active_effects.clear();
    }
}

impl Default for AudioEngine {
    fn default() -> Self {
        Self::with_default_config()
    }
}

// ============================================================================
// Music Streamer
// ============================================================================

/// Music streaming manager
#[derive(Debug, Clone)]
pub struct MusicStreamer {
    current_track: Option<u64>,
    next_track: Option<u64>,
    crossfade_duration_ms: u32,
    is_crossfading: bool,
    crossfade_position: f32,
}

impl MusicStreamer {
    pub fn new() -> Self {
        Self {
            current_track: None,
            next_track: None,
            crossfade_duration_ms: 2000,
            is_crossfading: false,
            crossfade_position: 0.0,
        }
    }

    pub fn play(&mut self, source_id: u64, engine: &mut AudioEngine) {
        if let Some(current) = self.current_track {
            engine.stop(current);
        }
        self.current_track = Some(source_id);
        engine.play(source_id);
    }

    pub fn queue_next(&mut self, source_id: u64) {
        self.next_track = Some(source_id);
    }

    pub fn crossfade(&mut self, engine: &mut AudioEngine) {
        if let (Some(current), Some(next)) = (self.current_track, self.next_track) {
            engine.play(next);
            self.is_crossfading = true;
            self.crossfade_position = 0.0;

            // After crossfade, stop current
            self.current_track = self.next_track;
            self.next_track = None;
        }
    }

    pub fn update(&mut self, engine: &mut AudioEngine, delta_ms: u32) {
        if self.is_crossfading {
            self.crossfade_position += delta_ms as f32 / self.crossfade_duration_ms as f32;

            if let (Some(current), Some(next)) = (self.current_track, self.next_track) {
                let fade_out = 1.0 - self.crossfade_position;
                let fade_in = self.crossfade_position;

                engine.set_volume(current, fade_out);
                engine.set_volume(next, fade_in);

                if self.crossfade_position >= 1.0 {
                    engine.stop(current);
                    self.is_crossfading = false;
                    self.current_track = self.next_track;
                    self.next_track = None;
                }
            }
        }
    }

    pub fn stop(&mut self, engine: &mut AudioEngine) {
        if let Some(current) = self.current_track.take() {
            engine.stop(current);
        }
        self.next_track = None;
        self.is_crossfading = false;
    }
}

impl Default for MusicStreamer {
    fn default() -> Self {
        Self::new()
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Convert decibels to linear gain
pub fn db_to_gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Convert linear gain to decibels
pub fn gain_to_db(gain: f32) -> f32 {
    20.0 * gain.log10()
}

/// Convert frequency to MIDI note number
pub fn freq_to_midi(freq: f32) -> f32 {
    12.0 * (freq / 440.0).log2() + 69.0
}

/// Convert MIDI note number to frequency
pub fn midi_to_freq(midi: f32) -> f32 {
    440.0 * 2f32.powf((midi - 69.0) / 12.0)
}

/// Apply distance attenuation using inverse rolloff
pub fn inverse_rolloff(distance: f32, reference_distance: f32, max_distance: f32, rolloff: f32) -> f32 {
    if distance <= reference_distance {
        1.0
    } else if distance >= max_distance {
        0.0
    } else {
        (reference_distance / (reference_distance + rolloff * (distance - reference_distance)))
            .max(0.0)
    }
}

/// Apply distance attenuation using linear rolloff
pub fn linear_rolloff(distance: f32, reference_distance: f32, max_distance: f32) -> f32 {
    if distance <= reference_distance {
        1.0
    } else if distance >= max_distance {
        0.0
    } else {
        ((max_distance - distance) / (max_distance - reference_distance)).max(0.0)
    }
}

/// Apply distance attenuation using exponential rolloff
pub fn exponential_rolloff(distance: f32, reference_distance: f32, rolloff: f32) -> f32 {
    if distance <= reference_distance {
        1.0
    } else {
        (reference_distance / distance).powf(rolloff)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_audio_buffer_creation() {
        let buffer = AudioBuffer::new(44100, 2, 1000);
        assert_eq!(buffer.frame_count, 1000);
        assert_eq!(buffer.channels, 2);
        assert_eq!(buffer.samples.len(), 2000);
    }

    #[test]
    fn test_audio_source() {
        let buffer = AudioBuffer::new(44100, 1, 1000);
        let mut source = AudioSource::with_buffer(buffer);
        
        source.play();
        assert!(source.is_playing());
        
        source.stop();
        assert!(!source.is_playing());
        assert_eq!(source.get_position(), 0);
    }

    #[test]
    fn test_oscillator() {
        let mut osc = Oscillator::new(Waveform::Sine, 440.0);
        let buffer = osc.to_buffer(100, 44100);
        
        assert!(buffer.frame_count > 0);
        assert!(buffer.samples.iter().all(|s| s.abs() <= 1.0));
    }

    #[test]
    fn test_adsr_envelope() {
        let mut envelope = ADSREnvelope::new(44100);
        envelope.attack = 0.1;
        envelope.decay = 0.1;
        envelope.sustain = 0.5;
        envelope.release = 0.1;
        
        envelope.trigger();
        assert_eq!(envelope.state, ADSRState::Attack);
        
        // Process some samples
        for _ in 0..1000 {
            envelope.process();
        }
        assert_eq!(envelope.state, ADSRState::Sustain);
        
        envelope.release();
        assert_eq!(envelope.state, ADSRState::Release);
    }

    #[test]
    fn test_distance_attenuation() {
        let gain = inverse_rolloff(2.0, 1.0, 10.0, 1.0);
        assert!(gain > 0.0 && gain < 1.0);
        
        let gain_near = inverse_rolloff(0.5, 1.0, 10.0, 1.0);
        assert_eq!(gain_near, 1.0);
        
        let gain_far = inverse_rolloff(10.0, 1.0, 10.0, 1.0);
        assert_eq!(gain_far, 0.0);
    }

    #[test]
    fn test_midi_conversion() {
        let midi = freq_to_midi(440.0);
        assert!((midi - 69.0).abs() < 0.01);
        
        let freq = midi_to_freq(69.0);
        assert!((freq - 440.0).abs() < 0.01);
    }

    #[test]
    fn test_spatial_emitter() {
        let emitter = SpatialEmitter::new(Vec2::new(10.0, 0.0));
        let mut listener = AudioListener::new(Vec2::ZERO);
        
        let gain = emitter.calculate_gain(&listener);
        assert!(gain > 0.0);
        
        // Move listener far away
        listener.position = Vec2::new(100.0, 0.0);
        let gain_far = emitter.calculate_gain(&listener);
        assert!(gain_far < gain);
    }
}
