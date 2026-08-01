//! Bare-metal embedded support for WClang
//! Phase 9: Embedded & Mobile
//!
//! This module provides comprehensive support for bare-metal embedded development,
//! including GPIO, UART, I2C, SPI, ADC, PWM, Timer, RTC, DMA, Watchdog, and more.

#![no_std]
#![no_main]
#![feature(const_option)]
#![feature(const_maybe_uninit_write)]
#![feature(const_mut_refs)]
#![feature(const_fn_floating_point_arithmetic)]

// Re-export commonly used items
pub use super::allocators::tlsf::TLSFAllocator;

// ============================================================================
// Error Types
// ============================================================================

/// Error type for embedded operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Operation completed successfully
    Ok,
    /// Device is busy
    Busy,
    /// Operation timed out
    Timeout,
    /// Invalid argument
    InvalidArgument,
    /// Device not found
    NotFound,
    /// Communication error
    CommunicationError,
    /// CRC mismatch
    CrcError,
    /// Buffer overflow
    Overflow,
    /// Buffer underflow
    Underflow,
    /// Device not initialized
    NotInitialized,
    /// Device already initialized
    AlreadyInitialized,
    /// Permission denied
    PermissionDenied,
    /// Hardware fault
    HardwareFault,
    /// Memory allocation failure
    OutOfMemory,
    /// Feature not supported
    NotSupported,
}

impl Error {
    /// Convert error to error code (for FFI compatibility)
    pub const fn as_i32(self) -> i32 {
        match self {
            Error::Ok => 0,
            Error::Busy => 1,
            Error::Timeout => 2,
            Error::InvalidArgument => 3,
            Error::NotFound => 4,
            Error::CommunicationError => 5,
            Error::CrcError => 6,
            Error::Overflow => 7,
            Error::Underflow => 8,
            Error::NotInitialized => 9,
            Error::AlreadyInitialized => 10,
            Error::PermissionDenied => 11,
            Error::HardwareFault => 12,
            Error::OutOfMemory => 13,
            Error::NotSupported => 14,
        }
    }

    /// Create error from error code
    pub const fn from_i32(code: i32) -> Self {
        match code {
            0 => Error::Ok,
            1 => Error::Busy,
            2 => Error::Timeout,
            3 => Error::InvalidArgument,
            4 => Error::NotFound,
            5 => Error::CommunicationError,
            6 => Error::CrcError,
            7 => Error::Overflow,
            8 => Error::Underflow,
            9 => Error::NotInitialized,
            10 => Error::AlreadyInitialized,
            11 => Error::PermissionDenied,
            12 => Error::HardwareFault,
            13 => Error::OutOfMemory,
            _ => Error::NotSupported,
        }
    }
}

// ============================================================================
// Pin State and Configuration
// ============================================================================

/// GPIO pin state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinState {
    /// Pin is in low state
    Low,
    /// Pin is in high state
    High,
}

/// GPIO pin mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PinMode {
    /// Input mode
    Input,
    /// Output mode
    Output,
    /// Analog mode
    Analog,
    /// Alternate function mode
    AlternateFunction,
    /// Floating input
    FloatingInput,
    /// Pull-up input
    PullUpInput,
    /// Pull-down input
    PullDownInput,
    /// Open-drain output
    OpenDrainOutput,
    /// Push-pull output
    PushPullOutput,
}

/// GPIO interrupt mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterruptMode {
    /// No interrupt
    None,
    /// Interrupt on rising edge
    RisingEdge,
    /// Interrupt on falling edge
    FallingEdge,
    /// Interrupt on both edges
    BothEdges,
    /// Interrupt on high level
    HighLevel,
    /// Interrupt on low level
    LowLevel,
}

// ============================================================================
// DateTime and Alarm for RTC
// ============================================================================

/// Date and time structure for RTC
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    /// Year (e.g., 2024)
    pub year: u16,
    /// Month (1-12)
    pub month: u8,
    /// Day (1-31)
    pub day: u8,
    /// Hour (0-23)
    pub hour: u8,
    /// Minute (0-59)
    pub minute: u8,
    /// Second (0-59)
    pub second: u8,
    /// Day of week (0-6, where 0 = Sunday)
    pub day_of_week: u8,
    /// Day of year (1-366)
    pub day_of_year: u16,
}

impl DateTime {
    /// Create a new DateTime
    pub const fn new(
        year: u16,
        month: u8,
        day: u8,
        hour: u8,
        minute: u8,
        second: u8,
    ) -> Self {
        let day_of_week = Self::calculate_day_of_week(year, month, day);
        let day_of_year = Self::calculate_day_of_year(year, month, day);
        Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            day_of_week,
            day_of_year,
        }
    }

    /// Calculate day of week using Zeller's congruence
    const fn calculate_day_of_week(year: u16, month: u8, day: u8) -> u8 {
        let y = year as i32;
        let m = month as i32;
        let d = day as i32;
        
        let adjusted_month = if m < 3 { m + 12 } else { m };
        let adjusted_year = if m < 3 { y - 1 } else { y };
        
        let k = (adjusted_year % 100) as i32;
        let j = (adjusted_year / 100) as i32;
        
        let h = (d + (13 * (adjusted_month + 1)) / 5 + k + k / 4 + j / 4 - 2 * j) % 7;
        // Convert from Zeller's (0=Saturday) to 0=Sunday
        ((h + 6) % 7) as u8
    }

    /// Calculate day of year
    const fn calculate_day_of_year(year: u16, month: u8, day: u8) -> u16 {
        let days_in_month: [u8; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut doy = day as u16;
        let mut m = 1;
        while m < month {
            doy += days_in_month[(m - 1) as usize] as u16;
            m += 1;
        }
        // Adjust for leap year
        if month > 2 && Self::is_leap_year(year) {
            doy += 1;
        }
        doy
    }

    /// Check if year is a leap year
    pub const fn is_leap_year(year: u16) -> bool {
        (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
    }

    /// Get timestamp (seconds since epoch - assumes Unix epoch)
    pub fn to_timestamp(&self) -> u64 {
        let days = self.days_since_epoch();
        let seconds = days * 86400 
            + (self.hour as u64) * 3600 
            + (self.minute as u64) * 60 
            + (self.second as u64);
        seconds
    }

    /// Calculate days since Unix epoch (1970-01-01)
    const fn days_since_epoch(&self) -> u64 {
        let mut total_days = 0u64;
        
        // Count days from 1970 to year
        let mut y = 1970;
        while y < self.year as u32 {
            total_days += if Self::is_leap_year(y as u16) { 366 } else { 365 };
            y += 1;
        }
        
        // Add days for current year (up to current month/day)
        total_days += (self.day_of_year - 1) as u64;
        
        total_days
    }

    /// Create DateTime from timestamp
    pub fn from_timestamp(timestamp: u64) -> Self {
        let seconds = timestamp;
        let days = seconds / 86400;
        let remaining = seconds % 86400;
        
        let hour = (remaining / 3600) as u8;
        let minute = ((remaining % 3600) / 60) as u8;
        let second = (remaining % 60) as u8;
        
        // Simple day calculation (not accounting for leap seconds)
        let mut year = 1970u16;
        let mut remaining_days = days;
        
        loop {
            let days_in_year = if Self::is_leap_year(year) { 366 } else { 365 };
            if remaining_days < days_in_year {
                break;
            }
            remaining_days -= days_in_year;
            year += 1;
        }
        
        // Find month
        let days_in_month: [u8; 12] = if Self::is_leap_year(year) {
            [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        } else {
            [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
        };
        
        let mut month = 1u8;
        while month <= 12 && remaining_days >= (days_in_month[(month - 1) as usize] as u64) {
            remaining_days -= days_in_month[(month - 1) as usize] as u64;
            month += 1;
        }
        
        let day = remaining_days as u8 + 1;
        let day_of_week = Self::calculate_day_of_week(year, month, day);
        
        Self {
            year,
            month,
            day,
            hour,
            minute,
            second,
            day_of_week,
            day_of_year: Self::calculate_day_of_year(year, month, day),
        }
    }
}

/// RTC alarm configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Alarm {
    /// Alarm time
    pub datetime: DateTime,
    /// Enable alarm interrupt
    pub interrupt_enabled: bool,
    /// Repeat pattern (0 = one-shot, 1-7 = weekly repeat for specific days)
    pub repeat_mask: u8,
}

impl Alarm {
    /// Create a new alarm
    pub const fn new(datetime: DateTime) -> Self {
        Self {
            datetime,
            interrupt_enabled: true,
            repeat_mask: 0,
        }
    }

    /// Set alarm to repeat weekly on specific day
    pub const fn with_weekly_repeat(mut self, day_of_week: u8) -> Self {
        self.repeat_mask = 1 << (day_of_week % 7);
        self
    }

    /// Enable interrupt
    pub const fn with_interrupt(mut self, enabled: bool) -> Self {
        self.interrupt_enabled = enabled;
        self
    }
}

// ============================================================================
// DMA Configuration
// ============================================================================

/// DMA transfer direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaDirection {
    /// Memory to peripheral
    PeripheraltoMemory,
    /// Peripheral to memory
    MemoryToPeripheral,
    /// Memory to memory
    MemoryToMemory,
}

/// DMA data width
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaDataWidth {
    /// 8-bit
    Byte,
    /// 16-bit
    HalfWord,
    /// 32-bit
    Word,
}

/// DMA priority
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaPriority {
    /// Low priority
    Low,
    /// Medium priority
    Medium,
    /// High priority
    High,
    /// Very high priority
    VeryHigh,
}

/// DMA configuration
#[derive(Debug, Clone, Copy)]
pub struct DmaConfig {
    /// Transfer direction
    pub direction: DmaDirection,
    /// Source address
    pub src_address: u32,
    /// Destination address
    pub dst_address: u32,
    /// Number of bytes to transfer
    pub transfer_size: u32,
    /// Source data width
    pub src_width: DmaDataWidth,
    /// Destination data width
    pub dst_width: DmaDataWidth,
    /// Memory increment
    pub mem_increment: bool,
    /// Peripheral increment
    pub per_increment: bool,
    /// Priority
    pub priority: DmaPriority,
    /// Circular mode
    pub circular: bool,
    /// Enable interrupt on complete
    pub interrupt_on_complete: bool,
    /// Enable interrupt on half complete
    pub interrupt_on_half: bool,
}

impl DmaConfig {
    /// Create a basic DMA configuration
    pub const fn new(
        direction: DmaDirection,
        src_address: u32,
        dst_address: u32,
        transfer_size: u32,
    ) -> Self {
        Self {
            direction,
            src_address,
            dst_address,
            transfer_size,
            src_width: DmaDataWidth::Byte,
            dst_width: DmaDataWidth::Byte,
            mem_increment: true,
            per_increment: false,
            priority: DmaPriority::Medium,
            circular: false,
            interrupt_on_complete: false,
            interrupt_on_half: false,
        }
    }

    /// Set source data width
    pub const fn with_src_width(mut self, width: DmaDataWidth) -> Self {
        self.src_width = width;
        self
    }

    /// Set destination data width
    pub const fn with_dst_width(mut self, width: DmaDataWidth) -> Self {
        self.dst_width = width;
        self
    }

    /// Enable memory increment
    pub const fn with_mem_increment(mut self, enabled: bool) -> Self {
        self.mem_increment = enabled;
        self
    }

    /// Enable peripheral increment
    pub const fn with_per_increment(mut self, enabled: bool) -> Self {
        self.per_increment = enabled;
        self
    }

    /// Set priority
    pub const fn with_priority(mut self, priority: DmaPriority) -> Self {
        self.priority = priority;
        self
    }

    /// Enable circular mode
    pub const fn with_circular(mut self, enabled: bool) -> Self {
        self.circular = enabled;
        self
    }

    /// Enable complete interrupt
    pub const fn with_interrupt_on_complete(mut self, enabled: bool) -> Self {
        self.interrupt_on_complete = enabled;
        self
    }

    /// Enable half-complete interrupt
    pub const fn with_interrupt_on_half(mut self, enabled: bool) -> Self {
        self.interrupt_on_half = enabled;
        self
    }
}

// ============================================================================
// Interrupt Handler Trait
// ============================================================================

/// Interrupt handler trait for custom interrupt routines
pub trait InterruptHandler {
    /// Called when an interrupt is triggered
    fn on_interrupt(&mut self);
}

/// Simple interrupt handler that can be used with closures
pub struct ClosureInterruptHandler<F>
where
    F: FnMut(),
{
    handler: F,
}

impl<F> ClosureInterruptHandler<F>
where
    F: FnMut(),
{
    /// Create a new closure interrupt handler
    pub fn new(handler: F) -> Self {
        Self { handler }
    }
}

impl<F> InterruptHandler for ClosureInterruptHandler<F>
where
    F: FnMut(),
{
    fn on_interrupt(&mut self) {
        (self.handler)();
    }
}

// ============================================================================
// GPIO Pin Trait and Implementations
// ============================================================================

/// General Purpose Input/Output pin trait
pub trait GpioPin {
    /// Set pin to high state
    fn set_high(&mut self);
    
    /// Set pin to low state
    fn set_low(&mut self);
    
    /// Toggle pin state
    fn toggle(&mut self);
    
    /// Check if pin is in high state
    fn is_high(&self) -> bool;
    
    /// Check if pin is in low state
    fn is_low(&self) -> bool;
    
    /// Configure pin as input
    fn into_input(&mut self);
    
    /// Configure pin as output with initial state
    fn into_output(&mut self, state: PinState);
    
    /// Configure pin as floating input
    fn into_floating_input(&mut self);
    
    /// Configure pin as input with pull-up
    fn into_pull_up_input(&mut self);
    
    /// Configure pin as input with pull-down
    fn into_pull_down_input(&mut self);
    
    /// Configure pin as open-drain output
    fn into_open_drain_output(&mut self);
    
    /// Configure interrupt mode
    fn set_interrupt(&mut self, mode: InterruptMode);
    
    /// Get current pin mode
    fn get_mode(&self) -> PinMode;
}

/// GPIO port for grouped operations
pub struct GpioPort {
    /// Base address of the GPIO port
    base_address: u32,
    /// Number of pins in this port
    pin_count: u8,
}

impl GpioPort {
    /// Create a new GPIO port
    pub const fn new(base_address: u32, pin_count: u8) -> Self {
        Self {
            base_address,
            pin_count,
        }
    }

    /// Read all pins (returns current state)
    pub fn read_all(&self) -> u32 {
        // In a real implementation, this would read from hardware
        0
    }

    /// Write to all pins
    pub fn write_all(&mut self, value: u32) {
        // In a real implementation, this would write to hardware
        let _ = value;
    }

    /// Set multiple pins high (using bitmask)
    pub fn set_high_mask(&mut self, mask: u32) {
        // In a real implementation, this would set bits in the output register
        let _ = mask;
    }

    /// Set multiple pins low (using bitmask)
    pub fn set_low_mask(&mut self, mask: u32) {
        // In a real implementation, this would clear bits in the output register
        let _ = mask;
    }

    /// Toggle multiple pins (using bitmask)
    pub fn toggle_mask(&mut self, mask: u32) {
        // In a real implementation, this would toggle bits in the output register
        let _ = mask;
    }

    /// Configure pin mode for multiple pins
    pub fn configure_pins(&mut self, mask: u32, mode: PinMode) {
        // In a real implementation, this would configure the mode register
        let _ = mask;
        let _ = mode;
    }
}

/// Simple GPIO pin implementation for testing/simulation
pub struct SimpleGpioPin {
    /// Current state
    state: PinState,
    /// Current mode
    mode: PinMode,
}

impl SimpleGpioPin {
    /// Create a new GPIO pin
    pub const fn new() -> Self {
        Self {
            state: PinState::Low,
            mode: PinMode::Input,
        }
    }

    /// Create with initial state
    pub const fn with_state(state: PinState) -> Self {
        Self {
            state,
            mode: PinMode::Output,
        }
    }
}

impl Default for SimpleGpioPin {
    fn default() -> Self {
        Self::new()
    }
}

impl GpioPin for SimpleGpioPin {
    fn set_high(&mut self) {
        self.state = PinState::High;
    }

    fn set_low(&mut self) {
        self.state = PinState::Low;
    }

    fn toggle(&mut self) {
        self.state = match self.state {
            PinState::High => PinState::Low,
            PinState::Low => PinState::High,
        };
    }

    fn is_high(&self) -> bool {
        self.state == PinState::High
    }

    fn is_low(&self) -> bool {
        self.state == PinState::Low
    }

    fn into_input(&mut self) {
        self.mode = PinMode::Input;
    }

    fn into_output(&mut self, state: PinState) {
        self.mode = PinMode::Output;
        self.state = state;
    }

    fn into_floating_input(&mut self) {
        self.mode = PinMode::FloatingInput;
    }

    fn into_pull_up_input(&mut self) {
        self.mode = PinMode::PullUpInput;
    }

    fn into_pull_down_input(&mut self) {
        self.mode = PinMode::PullDownInput;
    }

    fn into_open_drain_output(&mut self) {
        self.mode = PinMode::OpenDrainOutput;
    }

    fn set_interrupt(&mut self, _mode: InterruptMode) {
        // Interrupt configuration would be implemented here
    }

    fn get_mode(&self) -> PinMode {
        self.mode
    }
}

// ============================================================================
// UART/USART Trait and Implementation
// ============================================================================

/// UART/USART trait for serial communication
pub trait Uart {
    /// Write a single byte
    fn write_byte(&mut self, byte: u8);
    
    /// Read a single byte
    fn read_byte(&mut self) -> u8;
    
    /// Write a buffer of bytes
    fn write_buffer(&mut self, data: &[u8]);
    
    /// Read into a buffer
    fn read_buffer(&mut self, buffer: &mut [u8]);
    
    /// Set baud rate
    fn set_baudrate(&mut self, baud: u32);
    
    /// Enable receive interrupt
    fn enable_rx_interrupt(&mut self);
    
    /// Enable transmit interrupt
    fn enable_tx_interrupt(&mut self);
    
    /// Check if data is available to read
    fn is_data_available(&self) -> bool;
    
    /// Check if transmit register is empty
    fn is_tx_empty(&self) -> bool;
    
    /// Enable the UART
    fn enable(&mut self);
    
    /// Disable the UART
    fn disable(&mut self);
}

/// UART configuration
#[derive(Debug, Clone, Copy)]
pub struct UartConfig {
    /// Baud rate
    pub baudrate: u32,
    /// Data bits (7, 8, or 9)
    pub data_bits: u8,
    /// Stop bits (1 or 2)
    pub stop_bits: u8,
    /// Parity mode
    pub parity: Parity,
    /// Enable hardware flow control
    pub hardware_flow_control: bool,
    /// Enable transmitter
    pub transmitter_enabled: bool,
    /// Enable receiver
    pub receiver_enabled: bool,
}

impl Default for UartConfig {
    fn default() -> Self {
        Self {
            baudrate: 115200,
            data_bits: 8,
            stop_bits: 1,
            parity: Parity::None,
            hardware_flow_control: false,
            transmitter_enabled: true,
            receiver_enabled: true,
        }
    }
}

/// Parity configuration
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parity {
    /// No parity
    None,
    /// Even parity
    Even,
    /// Odd parity
    Odd,
    /// Mark parity (always 1)
    Mark,
    /// Space parity (always 0)
    Space,
}

/// Simple UART implementation for testing
pub struct SimpleUart {
    /// Transmit buffer
    tx_buffer: [u8; 256],
    /// Receive buffer
    rx_buffer: [u8; 256],
    /// TX write position
    tx_head: usize,
    /// TX read position
    tx_tail: usize,
    /// RX write position
    rx_head: usize,
    /// RX read position
    rx_tail: usize,
    /// Configuration
    config: UartConfig,
}

impl SimpleUart {
    /// Create a new UART
    pub const fn new() -> Self {
        Self {
            tx_buffer: [0u8; 256],
            rx_buffer: [0u8; 256],
            tx_head: 0,
            tx_tail: 0,
            rx_head: 0,
            rx_tail: 0,
            config: UartConfig::default(),
        }
    }

    /// Configure the UART
    pub fn configure(&mut self, config: UartConfig) {
        self.config = config;
    }

    /// Calculate baud rate divisor
    pub fn calculate_baud_div(system_clock: u32, baudrate: u32) -> u32 {
        system_clock / (16 * baudrate)
    }

    fn tx_count(&self) -> usize {
        if self.tx_head >= self.tx_tail {
            self.tx_head - self.tx_tail
        } else {
            256 - self.tx_tail + self.tx_head
        }
    }

    fn rx_count(&self) -> usize {
        if self.rx_head >= self.rx_tail {
            self.rx_head - self.rx_tail
        } else {
            256 - self.rx_tail + self.rx_head
        }
    }
}

impl Default for SimpleUart {
    fn default() -> Self {
        Self::new()
    }
}

impl Uart for SimpleUart {
    fn write_byte(&mut self, byte: u8) {
        let next = (self.tx_head + 1) % 256;
        if next != self.tx_tail {
            self.tx_buffer[self.tx_head] = byte;
            self.tx_head = next;
        }
    }

    fn read_byte(&mut self) -> u8 {
        if self.rx_tail != self.rx_head {
            let byte = self.rx_buffer[self.rx_tail];
            self.rx_tail = (self.rx_tail + 1) % 256;
            byte
        } else {
            0
        }
    }

    fn write_buffer(&mut self, data: &[u8]) {
        for &byte in data {
            self.write_byte(byte);
        }
    }

    fn read_buffer(&mut self, buffer: &mut [u8]) {
        for byte in buffer.iter_mut() {
            *byte = self.read_byte();
        }
    }

    fn set_baudrate(&mut self, baud: u32) {
        self.config.baudrate = baud;
    }

    fn enable_rx_interrupt(&mut self) {
        // Would enable interrupt in real hardware
    }

    fn enable_tx_interrupt(&mut self) {
        // Would enable interrupt in real hardware
    }

    fn is_data_available(&self) -> bool {
        self.rx_tail != self.rx_head
    }

    fn is_tx_empty(&self) -> bool {
        self.tx_tail == self.tx_head
    }

    fn enable(&mut self) {
        self.config.transmitter_enabled = true;
        self.config.receiver_enabled = true;
    }

    fn disable(&mut self) {
        self.config.transmitter_enabled = false;
        self.config.receiver_enabled = false;
    }
}

// ============================================================================
// I2C Trait and Implementation
// ============================================================================

/// I2C trait for inter-integrated circuit communication
pub trait I2c {
    /// Write data to device
    fn write(&mut self, addr: u8, data: &[u8]) -> Result<(), Error>;
    
    /// Read data from device
    fn read(&mut self, addr: u8, buffer: &mut [u8]) -> Result<(), Error>;
    
    /// Write then read data
    fn write_read(&mut self, addr: u8, write: &[u8], read: &mut [u8]) -> Result<(), Error>;
    
    /// Scan for devices on the bus
    fn scan(&mut self) -> Vec<u8>;
    
    /// Write to memory address
    fn mem_write(&mut self, addr: u8, mem_addr: u16, data: &[u8]) -> Result<(), Error>;
    
    /// Read from memory address
    fn mem_read(&mut self, addr: u8, mem_addr: u16, buffer: &mut [u8]) -> Result<(), Error>;
    
    /// Enable the I2C peripheral
    fn enable(&mut self);
    
    /// Disable the I2C peripheral
    fn disable(&mut self);
}

/// I2C configuration
#[derive(Debug, Clone, Copy)]
pub struct I2cConfig {
    /// Clock frequency in Hz
    pub frequency: u32,
    /// Enable 10-bit addressing
    pub ten_bit_addressing: bool,
    /// Enable automatic ACK
    pub auto_ack: bool,
    /// Enable general call recognition
    pub general_call_enabled: bool,
    /// Clock stretching enabled
    pub clock_stretching: bool,
}

impl Default for I2cConfig {
    fn default() -> Self {
        Self {
            frequency: 100_000, // 100kHz standard mode
            ten_bit_addressing: false,
            auto_ack: true,
            general_call_enabled: false,
            clock_stretching: true,
        }
    }
}

/// I2C address format
#[derive(Debug, Clone, Copy)]
pub enum I2cAddress {
    /// 7-bit address
    SevenBit(u8),
    /// 10-bit address
    TenBit(u16),
}

impl I2cAddress {
    /// Convert to 8-bit address with R/W bit
    pub fn to_8bit(self, read: bool) -> u8 {
        match self {
            I2cAddress::SevenBit(addr) => (addr << 1) | (if read { 1 } else { 0 }),
            I2cAddress::TenBit(_) => unimplemented!("10-bit addressing not implemented"),
        }
    }
}

/// Simple I2C implementation for testing
pub struct SimpleI2c {
    /// Configuration
    config: I2cConfig,
    /// Connected devices (for simulation)
    devices: [bool; 128],
}

impl SimpleI2c {
    /// Create a new I2C peripheral
    pub const fn new() -> Self {
        Self {
            config: I2cConfig::default(),
            devices: [false; 128],
        }
    }

    /// Create with configuration
    pub fn with_config(config: I2cConfig) -> Self {
        Self {
            config,
            devices: [false; 128],
        }
    }

    /// Add a simulated device
    pub fn add_device(&mut self, addr: u8) {
        if (addr as usize) < self.devices.len() {
            self.devices[addr as usize] = true;
        }
    }

    /// Remove a simulated device
    pub fn remove_device(&mut self, addr: u8) {
        if (addr as usize) < self.devices.len() {
            self.devices[addr as usize] = false;
        }
    }

    /// Calculate SCL low period (in clock cycles)
    pub fn calculate_low_period(&self, system_clock: u32) -> u16 {
        (system_clock / (2 * self.config.frequency)) as u16
    }

    /// Calculate SCL high period (in clock cycles)
    pub fn calculate_high_period(&self, system_clock: u32) -> u16 {
        (system_clock / (2 * self.config.frequency)) as u16
    }
}

impl Default for SimpleI2c {
    fn default() -> Self {
        Self::new()
    }
}

impl I2c for SimpleI2c {
    fn write(&mut self, addr: u8, data: &[u8]) -> Result<(), Error> {
        if !self.devices[(addr as usize) & 0x7F] {
            return Err(Error::NotFound);
        }
        // Simulate successful write
        let _ = data;
        Ok(())
    }

    fn read(&mut self, addr: u8, buffer: &mut [u8]) -> Result<(), Error> {
        if !self.devices[(addr as usize) & 0x7F] {
            return Err(Error::NotFound);
        }
        // Simulate read with zeros
        for byte in buffer.iter_mut() {
            *byte = 0;
        }
        Ok(())
    }

    fn write_read(&mut self, addr: u8, write: &[u8], read: &mut [u8]) -> Result<(), Error> {
        if !self.devices[(addr as usize) & 0x7F] {
            return Err(Error::NotFound);
        }
        // Simulate write-read transaction
        let _ = write;
        for byte in read.iter_mut() {
            *byte = 0;
        }
        Ok(())
    }

    fn scan(&mut self) -> Vec<u8> {
        self.devices
            .iter()
            .enumerate()
            .filter(|(_, &present)| present)
            .map(|(i, _)| i as u8)
            .collect()
    }

    fn mem_write(&mut self, addr: u8, _mem_addr: u16, data: &[u8]) -> Result<(), Error> {
        self.write(addr, data)
    }

    fn mem_read(&mut self, addr: u8, _mem_addr: u16, buffer: &mut [u8]) -> Result<(), Error> {
        self.read(addr, buffer)
    }

    fn enable(&mut self) {
        // Would enable hardware in real implementation
    }

    fn disable(&mut self) {
        // Would disable hardware in real implementation
    }
}

// ============================================================================
// SPI Trait and Implementation
// ============================================================================

/// SPI mode (clock polarity and phase)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiMode {
    /// CPOL = 0, CPHA = 0
    Mode0,
    /// CPOL = 0, CPHA = 1
    Mode1,
    /// CPOL = 1, CPHA = 0
    Mode2,
    /// CPOL = 1, CPHA = 1
    Mode3,
}

/// SPI data order
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpiBitOrder {
    /// Most significant bit first
    MsbFirst,
    /// Least significant bit first
    LsbFirst,
}

/// SPI trait for serial peripheral communication
pub trait Spi {
    /// Transfer data (full duplex)
    fn transfer(&mut self, data: &[u8]) -> Vec<u8>;
    
    /// Transfer data in place (overwrites buffer)
    fn transfer_in_place(&mut self, data: &mut [u8]);
    
    /// Send data without receiving
    fn send(&mut self, data: &[u8]);
    
    /// Receive data without sending
    fn receive(&mut self, buffer: &mut [u8]);
    
    /// Set baud rate
    fn set_baudrate(&mut self, baud: u32);
    
    /// Configure SPI mode
    fn set_mode(&mut self, mode: SpiMode);
    
    /// Enable the SPI peripheral
    fn enable(&mut self);
    
    /// Disable the SPI peripheral
    fn disable(&mut self);
}

/// SPI configuration
#[derive(Debug, Clone, Copy)]
pub struct SpiConfig {
    /// Clock frequency in Hz
    pub frequency: u32,
    /// SPI mode
    pub mode: SpiMode,
    /// Bit order
    pub bit_order: SpiBitOrder,
    /// Data frame format (8 or 16 bits)
    pub data_width: u8,
    /// Software slave management
    pub software_slave_management: bool,
    /// Slave select output enabled
    pub slave_select_output: bool,
}

impl Default for SpiConfig {
    fn default() -> Self {
        Self {
            frequency: 1_000_000, // 1 MHz
            mode: SpiMode::Mode0,
            bit_order: SpiBitOrder::MsbFirst,
            data_width: 8,
            software_slave_management: true,
            slave_select_output: true,
        }
    }
}

/// Simple SPI implementation for testing
pub struct SimpleSpi {
    /// Configuration
    config: SpiConfig,
}

impl SimpleSpi {
    /// Create a new SPI peripheral
    pub const fn new() -> Self {
        Self {
            config: SpiConfig::default(),
        }
    }

    /// Create with configuration
    pub fn with_config(config: SpiConfig) -> Self {
        Self { config }
    }

    /// Calculate baud rate divisor
    pub fn calculate_baudrate(system_clock: u32, desired_baud: u32) -> u8 {
        let divisor = system_clock / desired_baud;
        // Find smallest power of 2 that gives at most the desired baud
        let mut baud_prescaler: u8 = 2;
        while baud_prescaler < 256 && (system_clock / (baud_prescaler as u32)) > desired_baud {
            baud_prescaler *= 2;
        }
        baud_prescaler.min(255)
    }
}

impl Default for SimpleSpi {
    fn default() -> Self {
        Self::new()
    }
}

impl Spi for SimpleSpi {
    fn transfer(&mut self, data: &[u8]) -> Vec<u8> {
        // Simple simulation: echo data
        data.iter().copied().collect()
    }

    fn transfer_in_place(&mut self, data: &mut [u8]) {
        // In real hardware, this would send and receive simultaneously
        // For simulation, data remains unchanged
    }

    fn send(&mut self, data: &[u8]) {
        // In real hardware, this would send data
        let _ = data;
    }

    fn receive(&mut self, buffer: &mut [u8]) {
        // In real hardware, this would receive data
        for byte in buffer.iter_mut() {
            *byte = 0;
        }
    }

    fn set_baudrate(&mut self, baud: u32) {
        self.config.frequency = baud;
    }

    fn set_mode(&mut self, mode: SpiMode) {
        self.config.mode = mode;
    }

    fn enable(&mut self) {
        // Would enable hardware
    }

    fn disable(&mut self) {
        // Would disable hardware
    }
}

// ============================================================================
// ADC Trait and Implementation
// ============================================================================

/// ADC trait for analog-to-digital conversion
pub trait Adc {
    /// Read raw ADC value
    fn read(&mut self, channel: u8) -> u16;
    
    /// Read voltage in millivolts
    fn read_voltage(&mut self, channel: u8) -> f32;
    
    /// Set ADC resolution
    fn set_resolution(&mut self, bits: u8);
    
    /// Set sample time in microseconds
    fn set_sample_time(&mut self, us: u32);
    
    /// Enable the ADC
    fn enable(&mut self);
    
    /// Disable the ADC
    fn disable(&mut self);
}

/// ADC configuration
#[derive(Debug, Clone, Copy)]
pub struct AdcConfig {
    /// Resolution in bits
    pub resolution: u8,
    /// Reference voltage in millivolts
    pub vref_mv: u32,
    /// Sample time in microseconds
    pub sample_time_us: u32,
    /// Enable continuous conversion
    pub continuous: bool,
    /// Enable scan mode
    pub scan_mode: bool,
    /// Enable DMA
    pub dma_enabled: bool,
}

impl Default for AdcConfig {
    fn default() -> Self {
        Self {
            resolution: 12,
            vref_mv: 3300, // 3.3V
            sample_time_us: 1,
            continuous: false,
            scan_mode: false,
            dma_enabled: false,
        }
    }
}

/// Simple ADC implementation for testing
pub struct SimpleAdc {
    /// Configuration
    config: AdcConfig,
    /// Simulated readings
    readings: [u16; 16],
}

impl SimpleAdc {
    /// Create a new ADC
    pub const fn new() -> Self {
        Self {
            config: AdcConfig::default(),
            readings: [2048; 16], // Middle value for 12-bit ADC
        }
    }

    /// Set simulated reading for a channel
    pub fn set_reading(&mut self, channel: u8, value: u16) {
        if (channel as usize) < self.readings.len() {
            self.readings[channel as usize] = value;
        }
    }

    /// Get maximum ADC value for current resolution
    pub fn max_value(&self) -> u16 {
        (1u16 << self.config.resolution) - 1
    }
}

impl Default for SimpleAdc {
    fn default() -> Self {
        Self::new()
    }
}

impl Adc for SimpleAdc {
    fn read(&mut self, channel: u8) -> u16 {
        if (channel as usize) < self.readings.len() {
            self.readings[channel as usize]
        } else {
            0
        }
    }

    fn read_voltage(&mut self, channel: u8) -> f32 {
        let raw = self.read(channel);
        let max = self.max_value() as f32;
        let vref = self.config.vref_mv as f32;
        (raw as f32 / max) * vref
    }

    fn set_resolution(&mut self, bits: u8) {
        self.config.resolution = bits.clamp(6, 16);
    }

    fn set_sample_time(&mut self, us: u32) {
        self.config.sample_time_us = us;
    }

    fn enable(&mut self) {
        // Would enable hardware
    }

    fn disable(&mut self) {
        // Would disable hardware
    }
}

// ============================================================================
// PWM Trait and Implementation
// ============================================================================

/// PWM trait for pulse width modulation
pub trait Pwm {
    /// Set duty cycle (0.0 to 1.0)
    fn set_duty_cycle(&mut self, duty: f32);
    
    /// Get current duty cycle
    fn get_duty_cycle(&self) -> f32;
    
    /// Set frequency in Hz
    fn set_frequency(&mut self, freq: u32);
    
    /// Get current frequency
    fn get_frequency(&self) -> u32;
    
    /// Enable PWM output
    fn enable(&mut self);
    
    /// Disable PWM output
    fn disable(&mut self);
}

/// PWM configuration
#[derive(Debug, Clone, Copy)]
pub struct PwmConfig {
    /// Frequency in Hz
    pub frequency: u32,
    /// Duty cycle (0.0 to 1.0)
    pub duty_cycle: f32,
    /// Counter period
    pub period: u32,
    /// Enable complementary output
    pub complementary: bool,
    /// Dead time in nanoseconds
    pub dead_time_ns: u32,
}

impl Default for PwmConfig {
    fn default() -> Self {
        Self {
            frequency: 1000, // 1 kHz
            duty_cycle: 0.5,
            period: 1000,
            complementary: false,
            dead_time_ns: 0,
        }
    }
}

/// Simple PWM implementation for testing
pub struct SimplePwm {
    /// Configuration
    config: PwmConfig,
    /// Counter value
    counter: u32,
    /// Enabled state
    enabled: bool,
}

impl SimplePwm {
    /// Create a new PWM
    pub const fn new() -> Self {
        Self {
            config: PwmConfig::default(),
            counter: 0,
            enabled: false,
        }
    }

    /// Calculate pulse width from duty cycle
    pub fn calculate_pulse_width(&self) -> u32 {
        ((self.config.period as f32) * self.config.duty_cycle) as u32
    }
}

impl Default for SimplePwm {
    fn default() -> Self {
        Self::new()
    }
}

impl Pwm for SimplePwm {
    fn set_duty_cycle(&mut self, duty: f32) {
        self.config.duty_cycle = duty.clamp(0.0, 1.0);
    }

    fn get_duty_cycle(&self) -> f32 {
        self.config.duty_cycle
    }

    fn set_frequency(&mut self, freq: u32) {
        self.config.frequency = freq;
        // Adjust period based on frequency
        // Assuming 1 MHz timer clock
        self.config.period = 1_000_000 / freq;
    }

    fn get_frequency(&self) -> u32 {
        self.config.frequency
    }

    fn enable(&mut self) {
        self.enabled = true;
    }

    fn disable(&mut self) {
        self.enabled = false;
    }
}

// ============================================================================
// Timer Trait and Implementation
// ============================================================================

/// Timer trait for timing operations
pub trait Timer {
    /// Start timer with period in microseconds
    fn start(&mut self, period_us: u32);
    
    /// Stop the timer
    fn stop(&mut self);
    
    /// Reset the counter
    fn reset(&mut self);
    
    /// Get current counter value
    fn get_counter(&self) -> u32;
    
    /// Clear interrupt flag
    fn clear_interrupt_flag(&mut self);
    
    /// Check if interrupt flag is set
    fn is_interrupt_pending(&self) -> bool;
    
    /// Enable the timer
    fn enable(&mut self);
    
    /// Disable the timer
    fn disable(&mut self);
}

/// Timer configuration
#[derive(Debug, Clone, Copy)]
pub struct TimerConfig {
    /// Counter mode
    pub mode: TimerMode,
    /// Counter direction
    pub direction: TimerDirection,
    /// Enable one-pulse mode
    pub one_pulse: bool,
    /// Enable auto-reload preload
    pub auto_reload_preload: bool,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            mode: TimerMode::UpCounter,
            direction: TimerDirection::Up,
            one_pulse: false,
            auto_reload_preload: true,
        }
    }
}

/// Timer mode
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerMode {
    /// Up counter
    UpCounter,
    /// Down counter
    DownCounter,
    /// Center-aligned mode 1
    CenterAligned1,
    /// Center-aligned mode 2
    CenterAligned2,
    /// Center-aligned mode 3
    CenterAligned3,
}

/// Timer direction
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerDirection {
    /// Count up
    Up,
    /// Count down
    Down,
}

/// Simple timer implementation for testing
pub struct SimpleTimer {
    /// Configuration
    config: TimerConfig,
    /// Current counter value
    counter: u32,
    /// Period (auto-reload value)
    period: u32,
    /// Interrupt flag
    interrupt_flag: bool,
    /// Enabled state
    enabled: bool,
}

impl SimpleTimer {
    /// Create a new timer
    pub const fn new() -> Self {
        Self {
            config: TimerConfig::default(),
            counter: 0,
            period: 0xFFFF_FFFF,
            interrupt_flag: false,
            enabled: false,
        }
    }

    /// Tick the timer (call from interrupt or periodic task)
    pub fn tick(&mut self) {
        if !self.enabled {
            return;
        }

        match self.config.mode {
            TimerMode::UpCounter => {
                self.counter += 1;
                if self.counter >= self.period {
                    self.counter = 0;
                    self.interrupt_flag = true;
                    if !self.config.auto_reload_preload {
                        self.period = self.period; // Auto-reload handled by hardware
                    }
                    if self.config.one_pulse {
                        self.enabled = false;
                    }
                }
            }
            TimerMode::DownCounter => {
                if self.counter == 0 {
                    self.counter = self.period;
                    self.interrupt_flag = true;
                    if self.config.one_pulse {
                        self.enabled = false;
                    }
                } else {
                    self.counter -= 1;
                }
            }
            _ => {}
        }
    }

    /// Calculate prescaler for desired frequency
    pub fn calculate_prescaler(system_clock: u32, desired_hz: u32) -> u16 {
        (system_clock / desired_hz).max(1) as u16
    }
}

impl Default for SimpleTimer {
    fn default() -> Self {
        Self::new()
    }
}

impl Timer for SimpleTimer {
    fn start(&mut self, period_us: u32) {
        // Assuming 1 MHz clock
        self.period = period_us;
        self.counter = 0;
        self.enabled = true;
    }

    fn stop(&mut self) {
        self.enabled = false;
    }

    fn reset(&mut self) {
        self.counter = 0;
        self.interrupt_flag = false;
    }

    fn get_counter(&self) -> u32 {
        self.counter
    }

    fn clear_interrupt_flag(&mut self) {
        self.interrupt_flag = false;
    }

    fn is_interrupt_pending(&self) -> bool {
        self.interrupt_flag
    }

    fn enable(&mut self) {
        self.enabled = true;
    }

    fn disable(&mut self) {
        self.enabled = false;
    }
}

// ============================================================================
// RTC Trait and Implementation
// ============================================================================

/// RTC trait for real-time clock operations
pub trait Rtc {
    /// Set date and time
    fn set_datetime(&mut self, dt: DateTime);
    
    /// Get current date and time
    fn get_datetime(&self) -> DateTime;
    
    /// Set alarm
    fn set_alarm(&mut self, alarm: Alarm);
    
    /// Enable alarm interrupt
    fn enable_alarm_interrupt(&mut self);
    
    /// Disable alarm interrupt
    fn disable_alarm_interrupt(&mut self);
    
    /// Check if alarm is triggered
    fn is_alarm_triggered(&self) -> bool;
    
    /// Clear alarm flag
    fn clear_alarm_flag(&mut self);
}

/// RTC configuration
#[derive(Debug, Clone, Copy)]
pub struct RtcConfig {
    /// Hour format (24h or 12h)
    pub hour_format: HourFormat,
    /// Enable output pin
    pub output_enabled: bool,
    /// Output frequency (for calibration)
    pub output_frequency: RtcOutputFrequency,
    /// Sub-second clock divider
    pub subsecond_divider: u16,
}

impl Default for RtcConfig {
    fn default() -> Self {
        Self {
            hour_format: HourFormat::TwentyFourHour,
            output_enabled: false,
            output_frequency: RtcOutputFrequency::Hz1,
            subsecond_divider: 256,
        }
    }
}

/// Hour format
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HourFormat {
    /// 24-hour format
    TwentyFourHour,
    /// 12-hour format
    TwelveHour,
}

/// RTC output frequency
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RtcOutputFrequency {
    /// 1 Hz
    Hz1,
    /// 2 Hz
    Hz2,
    /// 4 Hz
    Hz4,
    /// 8 Hz
    Hz8,
    /// 16 Hz
    Hz16,
}

/// Simple RTC implementation for testing
pub struct SimpleRtc {
    /// Current date and time
    datetime: DateTime,
    /// Alarm configuration
    alarm: Option<Alarm>,
    /// Alarm triggered flag
    alarm_triggered: bool,
    /// Configuration
    config: RtcConfig,
}

impl SimpleRtc {
    /// Create a new RTC
    pub const fn new() -> Self {
        Self {
            datetime: DateTime::new(2000, 1, 1, 0, 0, 0),
            alarm: None,
            alarm_triggered: false,
            config: RtcConfig::default(),
        }
    }

    /// Set alarm configuration
    pub fn set_alarm_config(&mut self, alarm: Alarm) {
        self.alarm = Some(alarm);
    }

    /// Tick the RTC (call once per second)
    pub fn tick(&mut self) {
        let mut dt = self.datetime;
        dt.second += 1;
        
        if dt.second >= 60 {
            dt.second = 0;
            dt.minute += 1;
            
            if dt.minute >= 60 {
                dt.minute = 0;
                dt.hour += 1;
                
                if dt.hour >= 24 {
                    dt.hour = 0;
                    dt.day += 1;
                    dt.day_of_week = (dt.day_of_week + 1) % 7;
                    
                    // Simple month/day handling
                    let days_in_month: [u8; 12] = if DateTime::is_leap_year(dt.year) {
                        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
                    } else {
                        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
                    };
                    
                    if dt.day > days_in_month[(dt.month - 1) as usize] {
                        dt.day = 1;
                        dt.month += 1;
                        
                        if dt.month > 12 {
                            dt.month = 1;
                            dt.year += 1;
                        }
                    }
                    
                    dt.day_of_year += 1;
                    if dt.day_of_year > 365 {
                        dt.day_of_year = 1;
                    }
                }
            }
        }
        
        self.datetime = dt;
        
        // Check alarm
        if let Some(ref alarm) = self.alarm {
            if alarm.interrupt_enabled {
                if self.datetime.year == alarm.datetime.year
                    && self.datetime.month == alarm.datetime.month
                    && self.datetime.day == alarm.datetime.day
                    && self.datetime.hour == alarm.datetime.hour
                    && self.datetime.minute == alarm.datetime.minute
                    && self.datetime.second == alarm.datetime.second
                {
                    self.alarm_triggered = true;
                }
            }
        }
    }
}

impl Default for SimpleRtc {
    fn default() -> Self {
        Self::new()
    }
}

impl Rtc for SimpleRtc {
    fn set_datetime(&mut self, dt: DateTime) {
        self.datetime = dt;
    }

    fn get_datetime(&self) -> DateTime {
        self.datetime
    }

    fn set_alarm(&mut self, alarm: Alarm) {
        self.alarm = Some(alarm);
    }

    fn enable_alarm_interrupt(&mut self) {
        if let Some(ref mut alarm) = self.alarm {
            alarm.interrupt_enabled = true;
        }
    }

    fn disable_alarm_interrupt(&mut self) {
        if let Some(ref mut alarm) = self.alarm {
            alarm.interrupt_enabled = false;
        }
    }

    fn is_alarm_triggered(&self) -> bool {
        self.alarm_triggered
    }

    fn clear_alarm_flag(&mut self) {
        self.alarm_triggered = false;
    }
}

// ============================================================================
// DMA Trait and Implementation
// ============================================================================

/// DMA trait for direct memory access
pub trait Dma {
    /// Start a transfer with configuration
    fn start_transfer(&mut self, config: DmaConfig);
    
    /// Check if transfer is complete
    fn is_transfer_complete(&self) -> bool;
    
    /// Clear transfer complete flag
    fn clear_transfer_complete(&mut self);
    
    /// Get remaining transfer count
    fn get_remaining_count(&self) -> u32;
    
    /// Abort current transfer
    fn abort(&mut self);
    
    /// Enable the DMA channel
    fn enable(&mut self);
    
    /// Disable the DMA channel
    fn disable(&mut self);
}

/// DMA channel state
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DmaState {
    /// Channel is idle
    Idle,
    /// Channel is enabled and ready
    Ready,
    /// Transfer in progress
    Transferring,
    /// Transfer complete
    Complete,
    /// Transfer error
    Error,
}

/// Simple DMA implementation for testing
pub struct SimpleDma {
    /// Current state
    state: DmaState,
    /// Current configuration
    config: Option<DmaConfig>,
    /// Remaining bytes
    remaining: u32,
    /// Transfer complete flag
    complete: bool,
}

impl SimpleDma {
    /// Create a new DMA
    pub const fn new() -> Self {
        Self {
            state: DmaState::Idle,
            config: None,
            remaining: 0,
            complete: false,
        }
    }

    /// Perform a simulated transfer step
    pub fn step(&mut self) {
        if self.state != DmaState::Transferring {
            return;
        }

        if self.remaining > 0 {
            self.remaining -= 1;
        }

        if self.remaining == 0 {
            self.state = DmaState::Complete;
            self.complete = true;
        }
    }
}

impl Default for SimpleDma {
    fn default() -> Self {
        Self::new()
    }
}

impl Dma for SimpleDma {
    fn start_transfer(&mut self, config: DmaConfig) {
        self.config = Some(config);
        self.remaining = config.transfer_size;
        self.complete = false;
        self.state = DmaState::Transferring;
    }

    fn is_transfer_complete(&self) -> bool {
        self.complete
    }

    fn clear_transfer_complete(&mut self) {
        self.complete = false;
        self.state = DmaState::Ready;
    }

    fn get_remaining_count(&self) -> u32 {
        self.remaining
    }

    fn abort(&mut self) {
        self.state = DmaState::Idle;
        self.config = None;
        self.remaining = 0;
        self.complete = false;
    }

    fn enable(&mut self) {
        if self.config.is_some() {
            self.state = DmaState::Ready;
        }
    }

    fn disable(&mut self) {
        self.state = DmaState::Idle;
    }
}

// ============================================================================
// Watchdog Trait and Implementation
// ============================================================================

/// Watchdog trait for system recovery
pub trait Watchdog {
    /// Start the watchdog with timeout in milliseconds
    fn start(&mut self, timeout_ms: u32);
    
    /// Feed (reset) the watchdog
    fn feed(&mut self);
    
    /// Stop the watchdog
    fn stop(&mut self);
    
    /// Check if watchdog has triggered
    fn is_triggered(&self) -> bool;
    
    /// Clear triggered flag
    fn clear_triggered(&mut self);
}

/// Watchdog window
#[derive(Debug, Clone, Copy)]
pub struct WatchdogWindow {
    /// Open window start (as percentage of timeout)
    pub open_percent: f32,
    /// Close window end (as percentage of timeout)
    pub close_percent: f32,
}

impl Default for WatchdogWindow {
    fn default() -> Self {
        Self {
            open_percent: 0.0,
            close_percent: 100.0,
        }
    }
}

/// Simple watchdog implementation for testing
pub struct SimpleWatchdog {
    /// Timeout in milliseconds
    timeout_ms: u32,
    /// Current counter (decrements over time)
    counter_ms: u32,
    /// Running state
    running: bool,
    /// Triggered flag
    triggered: bool,
}

impl SimpleWatchdog {
    /// Create a new watchdog
    pub const fn new() -> Self {
        Self {
            timeout_ms: 0,
            counter_ms: 0,
            running: false,
            triggered: false,
        }
    }

    /// Tick the watchdog (call periodically)
    pub fn tick(&mut self, elapsed_ms: u32) {
        if !self.running {
            return;
        }

        if self.counter_ms > elapsed_ms {
            self.counter_ms -= elapsed_ms;
        } else {
            self.counter_ms = 0;
            self.triggered = true;
        }
    }
}

impl Default for SimpleWatchdog {
    fn default() -> Self {
        Self::new()
    }
}

impl Watchdog for SimpleWatchdog {
    fn start(&mut self, timeout_ms: u32) {
        self.timeout_ms = timeout_ms;
        self.counter_ms = timeout_ms;
        self.running = true;
        self.triggered = false;
    }

    fn feed(&mut self) {
        if self.running {
            self.counter_ms = self.timeout_ms;
        }
    }

    fn stop(&mut self) {
        self.running = false;
    }

    fn is_triggered(&self) -> bool {
        self.triggered
    }

    fn clear_triggered(&mut self) {
        self.triggered = false;
    }
}

// ============================================================================
// System Clock Functions
// ============================================================================

/// System clock frequency in Hz (would be set by platform initialization)
static mut SYSTEM_CLOCK_HZ: u32 = 8_000_000; // Default 8 MHz

/// AHB bus clock frequency in Hz
static mut AHB_CLOCK_HZ: u32 = 8_000_000;

/// APB bus clock frequency in Hz
static mut APB_CLOCK_HZ: u32 = 8_000_000;

/// Set system clock frequency
pub fn set_system_clock(hz: u32) {
    unsafe {
        SYSTEM_CLOCK_HZ = hz;
        AHB_CLOCK_HZ = hz; // In most MCUs, AHB is the system clock
        APB_CLOCK_HZ = hz / 2; // APB usually runs at half AHB speed
    }
}

/// Get system clock frequency in Hz
pub fn system_clock() -> u32 {
    unsafe { SYSTEM_CLOCK_HZ }
}

/// Get AHB bus clock frequency in Hz
pub fn ahb_clock() -> u32 {
    unsafe { AHB_CLOCK_HZ }
}

/// Get APB bus clock frequency in Hz
pub fn apb_clock() -> u32 {
    unsafe { APB_CLOCK_HZ }
}

/// Clock configuration
#[derive(Debug, Clone, Copy)]
pub struct ClockConfig {
    /// System clock source
    pub source: ClockSource,
    /// PLL multiplier
    pub pll_mult: u8,
    /// PLL divider
    pub pll_div: u8,
    /// AHB prescaler
    pub ahb_prescaler: Prescaler,
    /// APB1 prescaler
    pub apb1_prescaler: Prescaler,
    /// APB2 prescaler
    pub apb2_prescaler: Prescaler,
}

impl Default for ClockConfig {
    fn default() -> Self {
        Self {
            source: ClockSource::Hsi,
            pll_mult: 8,
            pll_div: 2,
            ahb_prescaler: Prescaler::Div1,
            apb1_prescaler: Prescaler::Div2,
            apb2_prescaler: Prescaler::Div1,
        }
    }
}

/// Clock source
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSource {
    /// Internal RC oscillator
    Hsi,
    /// External crystal oscillator
    Hse,
    /// Phase-locked loop
    Pll,
    /// Low-power internal RC
    Lsi,
    /// Low-power external crystal
    Lse,
}

/// Clock prescaler
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prescaler {
    /// Divide by 1
    Div1,
    /// Divide by 2
    Div2,
    /// Divide by 4
    Div4,
    /// Divide by 8
    Div8,
    /// Divide by 16
    Div16,
    /// Divide by 64
    Div64,
    /// Divide by 128
    Div128,
    /// Divide by 256
    Div256,
}

impl Prescaler {
    /// Get the divisor value
    pub fn divisor(&self) -> u32 {
        match self {
            Prescaler::Div1 => 1,
            Prescaler::Div2 => 2,
            Prescaler::Div4 => 4,
            Prescaler::Div8 => 8,
            Prescaler::Div16 => 16,
            Prescaler::Div64 => 64,
            Prescaler::Div128 => 128,
            Prescaler::Div256 => 256,
        }
    }
}

// ============================================================================
// Utility Functions
// ============================================================================

/// Calculate CRC32 (MPEG-2 polynomial)
pub fn crc32_mpeg2(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFFFFFF;
    for &byte in data {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            if crc & 0x8000_0000 != 0 {
                crc = (crc << 1) ^ 0x04C11DB7;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Calculate CRC16-CCITT
pub fn crc16_ccitt(data: &[u8]) -> u16 {
    let mut crc: u16 = 0xFFFF;
    for &byte in data {
        crc ^= (byte as u16) << 8;
        for _ in 0..8 {
            if crc & 0x8000 != 0 {
                crc = (crc << 1) ^ 0x1021;
            } else {
                crc <<= 1;
            }
        }
    }
    crc
}

/// Byte order conversion utilities
pub mod byteorder {
    /// Convert 16-bit value from little-endian to host byte order
    pub fn le16_to_cpu(data: u16) -> u16 {
        #[cfg(target_endian = "little")]
        {
            data
        }
        #[cfg(target_endian = "big")]
        {
            data.swap_bytes()
        }
    }

    /// Convert 16-bit value from big-endian to host byte order
    pub fn be16_to_cpu(data: u16) -> u16 {
        #[cfg(target_endian = "big")]
        {
            data
        }
        #[cfg(target_endian = "little")]
        {
            data.swap_bytes()
        }
    }

    /// Convert 32-bit value from little-endian to host byte order
    pub fn le32_to_cpu(data: u32) -> u32 {
        #[cfg(target_endian = "little")]
        {
            data
        }
        #[cfg(target_endian = "big")]
        {
            data.swap_bytes()
        }
    }

    /// Convert 32-bit value from big-endian to host byte order
    pub fn be32_to_cpu(data: u32) -> u32 {
        #[cfg(target_endian = "big")]
        {
            data
        }
        #[cfg(target_endian = "little")]
        {
            data.swap_bytes()
        }
    }

    /// Convert 64-bit value from little-endian to host byte order
    pub fn le64_to_cpu(data: u64) -> u64 {
        #[cfg(target_endian = "little")]
        {
            data
        }
        #[cfg(target_endian = "big")]
        {
            data.swap_bytes()
        }
    }

    /// Convert 64-bit value from big-endian to host byte order
    pub fn be64_to_cpu(data: u64) -> u64 {
        #[cfg(target_endian = "big")]
        {
            data
        }
        #[cfg(target_endian = "little")]
        {
            data.swap_bytes()
        }
    }

    /// Convert 16-bit value to little-endian
    pub fn cpu_to_le16(data: u16) -> u16 {
        le16_to_cpu(data)
    }

    /// Convert 16-bit value to big-endian
    pub fn cpu_to_be16(data: u16) -> u16 {
        be16_to_cpu(data)
    }

    /// Convert 32-bit value to little-endian
    pub fn cpu_to_le32(data: u32) -> u32 {
        le32_to_cpu(data)
    }

    /// Convert 32-bit value to big-endian
    pub fn cpu_to_be32(data: u32) -> u32 {
        be32_to_cpu(data)
    }

    /// Convert 64-bit value to little-endian
    pub fn cpu_to_le64(data: u64) -> u64 {
        le64_to_cpu(data)
    }

    /// Convert 64-bit value to big-endian
    pub fn cpu_to_be64(data: u64) -> u64 {
        be64_to_cpu(data)
    }
}

// ============================================================================
// Delay Functions
// ============================================================================

/// Busy-wait delay (blocking)
pub fn delay_us(us: u32) {
    // Assuming 1 MHz clock (1 us per iteration)
    // This is a simple implementation; real code would use proper timing
    for _ in 0..us {
        // Empty loop - each iteration takes ~1 us at 1 MHz
        core::hint::spin_loop();
    }
}

/// Millisecond delay
pub fn delay_ms(ms: u32) {
    delay_us(ms * 1000);
}

/// Microsecond delay using system clock
pub fn delay_us_clock(us: u32, clock_hz: u32) {
    let cycles = (clock_hz / 1_000_000) * us;
    for _ in 0..cycles {
        core::hint::spin_loop();
    }
}

// ============================================================================
// Voltage Reference
// ============================================================================

/// Voltage reference types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoltageReference {
    /// Internal 1.2V reference
    Internal1V2,
    /// Internal 2.5V reference
    Internal2V5,
    /// Internal 4.096V reference
    Internal4V096,
    /// External reference
    External,
}

/// Get voltage reference in millivolts
pub const fn vref_millivolts(vref: VoltageReference) -> u32 {
    match vref {
        VoltageReference::Internal1V2 => 1200,
        VoltageReference::Internal2V5 => 2500,
        VoltageReference::Internal4V096 => 4096,
        VoltageReference::External => 0, // Unknown, must be provided
    }
}

// ============================================================================
// Bit Operations
// ============================================================================

/// Atomic bit operations for embedded systems
pub mod atomic {
    use core::sync::atomic::{AtomicU32, AtomicU8, Ordering};
    
    /// Set a bit atomically
    #[inline]
    pub fn set_bit(target: &AtomicU32, bit: u32) {
        target.fetch_or(1 << bit, Ordering::SeqCst);
    }
    
    /// Clear a bit atomically
    #[inline]
    pub fn clear_bit(target: &AtomicU32, bit: u32) {
        target.fetch_and(!(1 << bit), Ordering::SeqCst);
    }
    
    /// Toggle a bit atomically
    #[inline]
    pub fn toggle_bit(target: &AtomicU32, bit: u32) {
        target.fetch_xor(1 << bit, Ordering::SeqCst);
    }
    
    /// Check if a bit is set
    #[inline]
    pub fn is_bit_set(target: &AtomicU32, bit: u32) -> bool {
        target.load(Ordering::SeqCst) & (1 << bit) != 0
    }
    
    /// Wait for a bit to be set
    #[inline]
    pub fn wait_for_bit(target: &AtomicU32, bit: u32) {
        while !is_bit_set(target, bit) {
            core::hint::spin_loop();
        }
    }
    
    /// Wait for a bit to be cleared
    #[inline]
    pub fn wait_for_bit_clear(target: &AtomicU32, bit: u32) {
        while is_bit_set(target, bit) {
            core::hint::spin_loop();
        }
    }
}

// ============================================================================
// Memory-Mapped I/O Helpers
// ============================================================================

/// Volatile read from memory-mapped register
#[inline]
pub fn mmio_read(addr: u32) -> u32 {
    unsafe { core::ptr::read_volatile(addr as *const u32) }
}

/// Volatile write to memory-mapped register
#[inline]
pub fn mmio_write(addr: u32, value: u32) {
    unsafe { core::ptr::write_volatile(addr as *mut u32, value) }
}

/// Volatile read 16-bit value
#[inline]
pub fn mmio_read16(addr: u32) -> u16 {
    unsafe { core::ptr::read_volatile(addr as *const u16) }
}

/// Volatile write 16-bit value
#[inline]
pub fn mmio_write16(addr: u32, value: u16) {
    unsafe { core::ptr::write_volatile(addr as *mut u16, value) }
}

/// Volatile read 8-bit value
#[inline]
pub fn mmio_read8(addr: u32) -> u8 {
    unsafe { core::ptr::read_volatile(addr as *const u8) }
}

/// Volatile write 8-bit value
#[inline]
pub fn mmio_write8(addr: u32, value: u8) {
    unsafe { core::ptr::write_volatile(addr as *mut u8, value) }
}

/// Modify bits in a memory-mapped register
#[inline]
pub fn mmio_modify(addr: u32, clear_mask: u32, set_mask: u32) {
    let current = mmio_read(addr);
    mmio_write(addr, (current & !clear_mask) | set_mask);
}

/// Set bits in a memory-mapped register
#[inline]
pub fn mmio_set_bits(addr: u32, bits: u32) {
    mmio_modify(addr, 0, bits);
}

/// Clear bits in a memory-mapped register
#[inline]
pub fn mmio_clear_bits(addr: u32, bits: u32) {
    mmio_modify(addr, bits, 0);
}

// ============================================================================
// Interrupt Management
// ============================================================================

/// Interrupt priority type
pub type IrqPriority = u8;

/// Enable interrupts globally
#[inline]
pub fn interrupts_enable() {
    unsafe {
        core::arch::asm!("cpsie i", options(nomem, nostack));
    }
}

/// Disable interrupts globally
#[inline]
pub fn interrupts_disable() {
    unsafe {
        core::arch::asm!("cpsid i", options(nomem, nostack));
    }
}

/// Check if interrupts are enabled
#[inline]
pub fn interrupts_enabled() -> bool {
    let primask: u32;
    unsafe {
        core::arch::asm!("mrs {0}, primask", out(reg) primask, options(nostack));
    }
    primask == 0
}

/// Wait for interrupt (enter low-power mode)
#[inline]
pub fn wait_for_interrupt() {
    unsafe {
        core::arch::asm!("wfi", options(nomem, nostack));
    }
}

/// Wait for event (alternative low-power)
#[inline]
pub fn wait_for_event() {
    unsafe {
        core::arch::asm!("wfe", options(nomem, nostack));
    }
}

/// Send event to wake up another core
#[inline]
pub fn send_event() {
    unsafe {
        core::arch::asm!("sev", options(nomem, nostack));
    }
}

// ============================================================================
// Reset and Control
// ============================================================================

/// Reset reasons
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetReason {
    /// Power-on reset
    PowerOn,
    /// External reset pin
    External,
    /// Software reset
    Software,
    /// Watchdog reset
    Watchdog,
    /// Low-power reset
    LowPower,
    /// Unknown reset source
    Unknown,
}

/// Perform software reset
#[inline]
pub fn software_reset() {
    unsafe {
        core::arch::asm!(
            "dsb sy",
            "isb sy",
            options(nomem, nostack)
        );
    }
    // In real hardware, this would set the AIRCR register
    loop {
        // Wait for reset
        core::hint::spin_loop();
    }
}

/// Get reset reason
pub fn get_reset_reason() -> ResetReason {
    // In real hardware, this would read the RCC CSR register
    ResetReason::Unknown
}

// ============================================================================
// Flash Memory Operations
// ============================================================================

/// Flash sector information
#[derive(Debug, Clone, Copy)]
pub struct FlashSector {
    /// Start address
    pub start: u32,
    /// Size in bytes
    pub size: u32,
    /// Sector number
    pub sector: u8,
}

/// Get flash sector information
pub fn flash_sectors(size_kb: u32) -> &'static [FlashSector] {
    // Simplified flash layout
    static SECTORS: [FlashSector; 12] = [
        FlashSector { start: 0x0800_0000, size: 16 * 1024, sector: 0 },
        FlashSector { start: 0x0800_4000, size: 16 * 1024, sector: 1 },
        FlashSector { start: 0x0800_8000, size: 16 * 1024, sector: 2 },
        FlashSector { start: 0x0800_C000, size: 16 * 1024, sector: 3 },
        FlashSector { start: 0x0801_0000, size: 64 * 1024, sector: 4 },
        FlashSector { start: 0x0802_0000, size: 128 * 1024, sector: 5 },
        FlashSector { start: 0x0804_0000, size: 128 * 1024, sector: 6 },
        FlashSector { start: 0x0806_0000, size: 128 * 1024, sector: 7 },
        FlashSector { start: 0x0808_0000, size: 128 * 1024, sector: 8 },
        FlashSector { start: 0x080A_0000, size: 128 * 1024, sector: 9 },
        FlashSector { start: 0x080C_0000, size: 128 * 1024, sector: 10 },
        FlashSector { start: 0x080E_0000, size: 128 * 1024, sector: 11 },
    ];
    &SECTORS[..((size_kb / 128) as usize + 4).min(12)]
}

// ============================================================================
// Battery and Power Management
// ============================================================================

/// Low-power mode types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LowPowerMode {
    /// Sleep mode (CPU stopped, peripherals running)
    Sleep,
    /// Stop mode (all clocks stopped)
    Stop,
    /// Standby mode (power removed from most hardware)
    Standby,
}

/// Enter low-power mode
pub fn enter_low_power(mode: LowPowerMode) {
    match mode {
        LowPowerMode::Sleep => {
            // Sleep mode: WFI (Wait For Interrupt) or WFE (Wait For Event)
            wait_for_interrupt();
        }
        LowPowerMode::Stop => {
            // Stop mode: Enter with PWR controls
            wait_for_interrupt();
        }
        LowPowerMode::Standby => {
            // Standby: Deep sleep with RAM retention optional
            loop {
                wait_for_interrupt();
            }
        }
    }
}

/// Battery voltage levels
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatteryLevel {
    /// Full charge (>75%)
    Full,
    /// Good charge (50-75%)
    Good,
    /// Low charge (25-50%)
    Low,
    /// Critical (<25%)
    Critical,
    /// Empty (needs immediate charging)
    Empty,
}

/// Get battery level from voltage
pub fn battery_level(voltage_mv: u32) -> BatteryLevel {
    if voltage_mv > 4000 {
        BatteryLevel::Full
    } else if voltage_mv > 3700 {
        BatteryLevel::Good
    } else if voltage_mv > 3400 {
        BatteryLevel::Low
    } else if voltage_mv > 3000 {
        BatteryLevel::Critical
    } else {
        BatteryLevel::Empty
    }
}

// ============================================================================
// Unit Conversions for Sensors
// ============================================================================

/// Temperature unit conversions
pub mod temperature {
    /// Convert Celsius to Fahrenheit
    #[inline]
    pub fn celsius_to_fahrenheit(c: f32) -> f32 {
        c * 9.0 / 5.0 + 32.0
    }

    /// Convert Fahrenheit to Celsius
    #[inline]
    pub fn fahrenheit_to_celsius(f: f32) -> f32 {
        (f - 32.0) * 5.0 / 9.0
    }

    /// Convert Celsius to Kelvin
    #[inline]
    pub fn celsius_to_kelvin(c: f32) -> f32 {
        c + 273.15
    }

    /// Convert Kelvin to Celsius
    #[inline]
    pub fn kelvin_to_celsius(k: f32) -> f32 {
        k - 273.15
    }
}

/// Distance unit conversions
pub mod distance {
    /// Meters to centimeters
    #[inline]
    pub fn m_to_cm(m: f32) -> f32 {
        m * 100.0
    }

    /// Centimeters to meters
    #[inline]
    pub fn cm_to_m(cm: f32) -> f32 {
        cm / 100.0
    }

    /// Meters to inches
    #[inline]
    pub fn m_to_inches(m: f32) -> f32 {
        m * 39.3701
    }

    /// Inches to meters
    #[inline]
    pub fn inches_to_m(inches: f32) -> f32 {
        inches / 39.3701
    }
}

/// Pressure unit conversions
pub mod pressure {
    /// Pascals to hectopascals
    #[inline]
    pub fn pa_to_hpa(pa: f32) -> f32 {
        pa / 100.0
    }

    /// Hectopascals to Pascals
    #[inline]
    pub fn hpa_to_pa(hpa: f32) -> f32 {
        hpa * 100.0
    }

    /// Pascals to PSI
    #[inline]
    pub fn pa_to_psi(pa: f32) -> f32 {
        pa * 0.000145038
    }

    /// PSI to Pascals
    #[inline]
    pub fn psi_to_pa(psi: f32) -> f32 {
        psi / 0.000145038
    }
}
