//! Platform targets - ARM Cortex-M, RISC-V, and other embedded architectures
//! Phase 9: Embedded & Mobile
//!
//! This module provides comprehensive support for various embedded processor
//! architectures including ARM Cortex-M0/M0+/M3/M4/M4F/M7, ARM Cortex-A,
//! RISC-V (RV32I, RV64I), and target-specific peripherals for popular
//! microcontrollers.

#![no_std]

// ============================================================================
// Architecture Types
// ============================================================================

/// Supported processor architectures
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Architecture {
    /// ARM Cortex-M series
    ArmCortexM,
    /// ARM Cortex-A series
    ArmCortexA,
    /// RISC-V
    RiscV,
    /// Xtensa (ESP32)
    Xtensa,
    /// MIPS
    Mips,
    /// Custom/Other
    Other,
}

/// ARM Cortex-M series variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CortexM {
    /// Cortex-M0 (ARMv6-M, minimal)
    M0,
    /// Cortex-M0+ (ARMv6-M, enhanced)
    M0Plus,
    /// Cortex-M1 (ARMv6-M, FPGA-optimized)
    M1,
    /// Cortex-M3 (ARMv7-M, mainline)
    M3,
    /// Cortex-M4 (ARMv7-M, FPU optional)
    M4,
    /// Cortex-M4F (ARMv7-M, FPU required)
    M4F,
    /// Cortex-M7 (ARMv7E-M, high performance)
    M7,
    /// Cortex-M33 (ARMv8-M, security)
    M33,
    /// Cortex-M35P (ARMv8-M, physical security)
    M35P,
    /// Cortex-M55 (ARMv8.1-M, Helium)
    M55,
    /// Cortex-M85 (ARMv8.1-M, highest performance)
    M85,
}

impl CortexM {
    /// Check if this variant has an FPU
    pub const fn has_fpu(&self) -> bool {
        matches!(self, CortexM::M4F | CortexM::M7 | CortexM::M33 | CortexM::M35P | CortexM::M55 | CortexM::M85)
    }

    /// Check if this variant supports DSP
    pub const fn has_dsp(&self) -> bool {
        matches!(self, CortexM::M4 | CortexM::M4F | CortexM::M7 | CortexM::M33 | CortexM::M35P | CortexM::M55 | CortexM::M85)
    }

    /// Check if this variant supports ARMv8-M security
    pub const fn has_armv8m_security(&self) -> bool {
        matches!(self, CortexM::M33 | CortexM::M35P | CortexM::M55 | CortexM::M85)
    }

    /// Get ARM architecture version string
    pub const fn arch_version(&self) -> &'static str {
        match self {
            CortexM::M0 | CortexM::M0Plus | CortexM::M1 => "ARMv6-M",
            CortexM::M3 => "ARMv7-M",
            CortexM::M4 | CortexM::M4F => "ARMv7E-M",
            CortexM::M7 => "ARMv7E-M",
            CortexM::M33 | CortexM::M35P => "ARMv8-M",
            CortexM::M55 | CortexM::M85 => "ARMv8.1-M",
        }
    }

    /// Get maximum interrupt number
    pub const fn max_irq(&self) -> u32 {
        match self {
            CortexM::M0 | CortexM::M0Plus => 31,
            CortexM::M1 => 31,
            CortexM::M3 => 255,
            CortexM::M4 | CortexM::M4F => 255,
            CortexM::M7 => 255,
            CortexM::M33 | CortexM::M35P => 480,
            CortexM::M55 | CortexM::M85 => 480,
        }
    }
}

/// ARM Cortex-A series variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CortexA {
    /// Cortex-A5 (ARMv7-A, low power)
    A5,
    /// Cortex-A7 (ARMv7-A, power efficient)
    A7,
    /// Cortex-A8 (ARMv7-A, single core)
    A8,
    /// Cortex-A9 (ARMv7-A, out-of-order)
    A9,
    /// Cortex-A12 (ARMv7-A, mid-range)
    A12,
    /// Cortex-A15 (ARMv7-A, high performance)
    A15,
    /// Cortex-A17 (ARMv7-A, enhanced A12)
    A17,
    /// Cortex-A32 (ARMv8-A, 32-bit)
    A32,
    /// Cortex-A35 (ARMv8-A, efficient)
    A35,
    /// Cortex-A53 (ARMv8-A, balanced)
    A53,
    /// Cortex-A55 (ARMv8-A, efficiency)
    A55,
    /// Cortex-A57 (ARMv8-A, high performance)
    A57,
    /// Cortex-A72 (ARMv8-A, mobile flagship)
    A72,
    /// Cortex-A73 (ARMv8-A, efficiency)
    A73,
    /// Cortex-A75 (ARMv8-A, DynamIQ)
    A75,
    /// Cortex-A76 (ARMv8-A, performance)
    A76,
    /// Cortex-A77 (ARMv8-A, mobile)
    A77,
    /// Cortex-A78 (ARMv8-A, efficiency)
    A78,
    /// Cortex-A710 (ARMv9-A, mid-range)
    A710,
    /// Cortex-A715 (ARMv9-A, efficiency)
    A715,
    /// Cortex-A720 (ARMv9-A, performance)
    A720,
    /// Cortex-A520 (ARMv9-A, efficiency)
    A520,
    /// Cortex-A720 (ARMv9-A, performance)
    A720_,
    /// Cortex-X1 (ARMv8-A, flagship)
    X1,
    /// Cortex-X2 (ARMv9-A, flagship)
    X2,
    /// Cortex-X3 (ARMv9-A, flagship)
    X3,
    /// Cortex-X4 (ARMv9-A, flagship)
    X4,
}

impl CortexA {
    /// Check if this is 64-bit capable
    pub const fn is_64bit(&self) -> bool {
        matches!(self,
            CortexA::A32 | CortexA::A35 | CortexA::A53 | CortexA::A55 |
            CortexA::A57 | CortexA::A72 | CortexA::A73 | CortexA::A75 | CortexA::A76 |
            CortexA::A77 | CortexA::A78 | CortexA::A710 | CortexA::A715 | CortexA::A720 |
            CortexA::A520 | CortexA::A720_ | CortexA::X1 | CortexA::X2 | CortexA::X3 | CortexA::X4
        )
    }

    /// Get architecture version
    pub const fn arch_version(&self) -> &'static str {
        if self.is_64bit() {
            if matches!(self, CortexA::A710 | CortexA::A715 | CortexA::A720 | CortexA::A520 | CortexA::A720_ |
                             CortexA::X2 | CortexA::X3 | CortexA::X4) {
                "ARMv9-A"
            } else {
                "ARMv8-A"
            }
        } else {
            "ARMv7-A"
        }
    }
}

/// RISC-V variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiscV {
    /// RV32I - Base integer instruction set (32-bit)
    RV32I,
    /// RV32E - Base integer instruction set (32-bit, embedded)
    RV32E,
    /// RV64I - Base integer instruction set (64-bit)
    RV64I,
    /// RV128I - Base integer instruction set (128-bit)
    RV128I,
}

/// RISC-V extensions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiscVExtension {
    /// M - Integer multiplication/division
    M,
    /// A - Atomic instructions
    A,
    /// F - Single-precision floating point
    F,
    /// D - Double-precision floating point
    D,
    /// C - Compressed instructions
    C,
    /// Zicsr - Control and status register instructions
    Zicsr,
    /// Zifencei - Instruction fence
    Zifencei,
    /// V - Vector operations
    V,
    /// Zfinx - Integer floating-point (separate register file)
    Zfinx,
    /// Zhinx - Half-precision floating-point
    Zhinx,
    /// B - Bit manipulation
    B,
    /// K - Cryptography
    K,
    /// J - Dynamic languages
    J,
    /// N - User-level interrupts
    N,
}

/// Xtensa variants (ESP32 family)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Xtensa {
    /// ESP8266
    LX106,
    /// ESP32
    LX6,
    /// ESP32-S2
    LX7,
    /// ESP32-S3
    RISCV,
    /// ESP32-C3 (RISC-V based)
    RISCV32,
    /// ESP32-C6 (RISC-V based)
    RISCV32C6,
}

// ============================================================================
// Target Configuration
// ============================================================================

/// Target configuration
#[derive(Debug, Clone)]
pub struct TargetConfig {
    /// Target name
    pub name: &'static str,
    /// Architecture
    pub arch: Architecture,
    /// CPU variant
    pub cpu: CpuVariant,
    /// Flash memory size in KB
    pub flash_size_kb: u32,
    /// RAM size in KB
    pub ram_size_kb: u32,
    /// CPU frequency in Hz
    pub cpu_freq_hz: u32,
    /// Has external oscillator
    pub has_hse: bool,
    /// HSE frequency (if present)
    pub hse_freq_hz: Option<u32>,
}

/// CPU variant enumeration
#[derive(Debug, Clone)]
pub enum CpuVariant {
    /// ARM Cortex-M variant
    CortexM(CortexM),
    /// ARM Cortex-A variant
    CortexA(CortexA),
    /// RISC-V variant
    RiscV(RiscV),
    /// Xtensa variant
    Xtensa(Xtensa),
    /// Generic/Other
    Generic,
}

impl Default for TargetConfig {
    fn default() -> Self {
        Self {
            name: "unknown",
            arch: Architecture::Other,
            cpu: CpuVariant::Generic,
            flash_size_kb: 64,
            ram_size_kb: 8,
            cpu_freq_hz: 8_000_000,
            has_hse: false,
            hse_freq_hz: None,
        }
    }
}

impl TargetConfig {
    /// Create a new target configuration
    pub const fn new(name: &'static str) -> Self {
        Self {
            name,
            ..Default::default()
        }
    }

    /// Set architecture
    pub const fn with_arch(mut self, arch: Architecture, cpu: CpuVariant) -> Self {
        self.arch = arch;
        self.cpu = cpu;
        self
    }

    /// Set memory sizes
    pub const fn with_memory(mut self, flash_kb: u32, ram_kb: u32) -> Self {
        self.flash_size_kb = flash_kb;
        self.ram_size_kb = ram_kb;
        self
    }

    /// Set CPU frequency
    pub const fn with_freq(mut self, freq_hz: u32) -> Self {
        self.cpu_freq_hz = freq_hz;
        self
    }

    /// Set HSE configuration
    pub const fn with_hse(mut self, freq_hz: u32) -> Self {
        self.has_hse = true;
        self.hse_freq_hz = Some(freq_hz);
        self
    }
}

// ============================================================================
// Target Definitions
// ============================================================================

/// STM32F4 series targets
pub mod stm32f4 {
    use super::*;

    /// STM32F405RG
    pub const STM32F405RG: TargetConfig = TargetConfig::new("STM32F405RG")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(1024, 192)
        .with_freq(168_000_000)
        .with_hse(8_000_000);

    /// STM32F407VG
    pub const STM32F407VG: TargetConfig = TargetConfig::new("STM32F407VG")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(1024, 192)
        .with_freq(168_000_000)
        .with_hse(8_000_000);

    /// STM32F411RE
    pub const STM32F411RE: TargetConfig = TargetConfig::new("STM32F411RE")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(512, 128)
        .with_freq(100_000_000)
        .with_hse(8_000_000);

    /// STM32F446RE
    pub const STM32F446RE: TargetConfig = TargetConfig::new("STM32F446RE")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(512, 128)
        .with_freq(180_000_000)
        .with_hse(8_000_000);

    /// Get all STM32F4 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[
            STM32F405RG,
            STM32F407VG,
            STM32F411RE,
            STM32F446RE,
        ]
    }
}

/// STM32F1 series targets
pub mod stm32f1 {
    use super::*;

    /// STM32F103C8T6 (Blue Pill)
    pub const STM32F103C8T6: TargetConfig = TargetConfig::new("STM32F103C8T6")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M3))
        .with_memory(64, 20)
        .with_freq(72_000_000)
        .with_hse(8_000_000);

    /// STM32F103RCT6
    pub const STM32F103RCT6: TargetConfig = TargetConfig::new("STM32F103RCT6")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M3))
        .with_memory(256, 48)
        .with_freq(72_000_000)
        .with_hse(8_000_000);

    /// Get all STM32F1 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[
            STM32F103C8T6,
            STM32F103RCT6,
        ]
    }
}

/// nRF52 series targets
pub mod nrf52 {
    use super::*;

    /// nRF52832
    pub const NRF52832: TargetConfig = TargetConfig::new("nRF52832")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(512, 64)
        .with_freq(64_000_000);

    /// nRF52840
    pub const NRF52840: TargetConfig = TargetConfig::new("nRF52840")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(1024, 256)
        .with_freq(64_000_000);

    /// Get all nRF52 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[
            NRF52832,
            NRF52840,
        ]
    }
}

/// ESP32 targets
pub mod esp32 {
    use super::*;

    /// ESP32 (Xtensa LX6)
    pub const ESP32: TargetConfig = TargetConfig::new("ESP32")
        .with_arch(Architecture::Xtensa, CpuVariant::Xtensa(Xtensa::LX6))
        .with_memory(4096, 320)
        .with_freq(240_000_000);

    /// ESP32-S2
    pub const ESP32S2: TargetConfig = TargetConfig::new("ESP32-S2")
        .with_arch(Architecture::Xtensa, CpuVariant::Xtensa(Xtensa::LX7))
        .with_memory(4096, 320)
        .with_freq(240_000_000);

    /// ESP32-S3
    pub const ESP32S3: TargetConfig = TargetConfig::new("ESP32-S3")
        .with_arch(Architecture::Xtensa, CpuVariant::Xtensa(Xtensa::RISCV))
        .with_memory(8192, 512)
        .with_freq(240_000_000);

    /// ESP32-C3 (RISC-V)
    pub const ESP32C3: TargetConfig = TargetConfig::new("ESP32-C3")
        .with_arch(Architecture::RiscV, CpuVariant::RiscV(RiscV::RV32I))
        .with_memory(4096, 400)
        .with_freq(160_000_000);

    /// Get all ESP32 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[
            ESP32,
            ESP32S2,
            ESP32S3,
            ESP32C3,
        ]
    }
}

/// Raspberry Pi Pico (RP2040)
pub mod rp2040 {
    use super::*;

    /// RP2040
    pub const RP2040: TargetConfig = TargetConfig::new("RP2040")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M0Plus))
        .with_memory(2048, 256)
        .with_freq(125_000_000);

    /// Get all RP2040 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[RP2040]
    }
}

/// GD32VF103 (RISC-V)
pub mod gd32vf103 {
    use super::*;

    /// GD32VF103C8T6
    pub const GD32VF103C8T6: TargetConfig = TargetConfig::new("GD32VF103C8T6")
        .with_arch(Architecture::RiscV, CpuVariant::RiscV(RiscV::RV32I))
        .with_memory(64, 20)
        .with_freq(108_000_000)
        .with_hse(8_000_000);

    /// Get all GD32VF103 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[GD32VF103C8T6]
    }
}

/// HiFive1 (RISC-V)
pub mod hifive1 {
    use super::*;

    /// HiFive1
    pub const HIFIVE1: TargetConfig = TargetConfig::new("HiFive1")
        .with_arch(Architecture::RiscV, CpuVariant::RiscV(RiscV::RV32I))
        .with_memory(16, 16)
        .with_freq(320_000_000);

    /// Get all HiFive1 targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[HIFIVE1]
    }
}

/// Generic RISC-V targets
pub mod riscv {
    use super::*;

    /// Generic RV32I target
    pub const RV32I: TargetConfig = TargetConfig::new("RV32I")
        .with_arch(Architecture::RiscV, CpuVariant::RiscV(RiscV::RV32I))
        .with_memory(128, 16)
        .with_freq(10_000_000);

    /// Generic RV64I target
    pub const RV64I: TargetConfig = TargetConfig::new("RV64I")
        .with_arch(Architecture::RiscV, CpuVariant::RiscV(RiscV::RV64I))
        .with_memory(256, 64)
        .with_freq(50_000_000);

    /// Get all generic RISC-V targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[RV32I, RV64I]
    }
}

/// Generic ARM Cortex-M targets
pub mod cortex_m {
    use super::*;

    /// Cortex-M0+
    pub const CORTEX_M0PLUS: TargetConfig = TargetConfig::new("Cortex-M0+")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M0Plus))
        .with_memory(64, 8)
        .with_freq(48_000_000);

    /// Cortex-M3
    pub const CORTEX_M3: TargetConfig = TargetConfig::new("Cortex-M3")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M3))
        .with_memory(512, 128)
        .with_freq(100_000_000);

    /// Cortex-M4F
    pub const CORTEX_M4F: TargetConfig = TargetConfig::new("Cortex-M4F")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M4F))
        .with_memory(512, 128)
        .with_freq(168_000_000);

    /// Cortex-M7
    pub const CORTEX_M7: TargetConfig = TargetConfig::new("Cortex-M7")
        .with_arch(Architecture::ArmCortexM, CpuVariant::CortexM(CortexM::M7))
        .with_memory(2048, 512)
        .with_freq(480_000_000);

    /// Get all generic Cortex-M targets
    pub fn all_targets() -> &'static [TargetConfig] {
        &[
            CORTEX_M0PLUS,
            CORTEX_M3,
            CORTEX_M4F,
            CORTEX_M7,
        ]
    }
}

// ============================================================================
// Target Registry
// ============================================================================

/// Target registry for looking up targets by name
pub struct TargetRegistry;

impl TargetRegistry {
    /// Get all registered targets
    pub fn all() -> Vec<&'static TargetConfig> {
        let mut targets = Vec::new();
        
        targets.extend(stm32f4::all_targets().iter());
        targets.extend(stm32f1::all_targets().iter());
        targets.extend(nrf52::all_targets().iter());
        targets.extend(esp32::all_targets().iter());
        targets.extend(rp2040::all_targets().iter());
        targets.extend(gd32vf103::all_targets().iter());
        targets.extend(hifive1::all_targets().iter());
        targets.extend(riscv::all_targets().iter());
        targets.extend(cortex_m::all_targets().iter());
        
        targets
    }

    /// Find a target by name
    pub fn find(name: &str) -> Option<&'static TargetConfig> {
        Self::all().into_iter().find(|t| t.name == name)
    }

    /// Get targets by architecture
    pub fn by_arch(arch: Architecture) -> Vec<&'static TargetConfig> {
        Self::all().into_iter().filter(|t| t.arch == arch).collect()
    }
}

// ============================================================================
// Target Feature Detection
// ============================================================================

/// Target feature detection
pub mod features {
    /// Check if FPU is available
    pub fn has_fpu() -> bool {
        #[cfg(target_arch = "arm")]
        {
            // Check CPACR register for FPU access
            // This is a simplified check
            #[cfg(feature = "fp_arm")]
            return true;
        }
        false
    }

    /// Check if DSP extensions are available
    pub fn has_dsp() -> bool {
        #[cfg(target_arch = "arm")]
        {
            #[cfg(feature = "dsp_arm")]
            return true;
        }
        false
    }

    /// Check if SIMD/Neon is available
    pub fn has_neon() -> bool {
        #[cfg(target_arch = "aarch64")]
        {
            return true;
        }
        #[cfg(target_arch = "arm")]
        {
            #[cfg(feature = "neon_arm")]
            return true;
        }
        false
    }

    /// Check if atomic operations are supported
    pub fn has_atomics() -> bool {
        #[cfg(target_arch = "riscv")]
        {
            // Check if A extension is present
            return true;
        }
        #[cfg(target_arch = "arm")]
        {
            return true;
        }
        #[cfg(target_arch = "aarch64")]
        {
            return true;
        }
        false
    }

    /// Get the number of hardware breakpoints
    pub fn hw_breakpoints() -> u8 {
        #[cfg(target_arch = "arm")]
        {
            // Would read from DBGIDR register
            6
        }
        #[cfg(target_arch = "riscv")]
        {
            // Would read from dcsr.ebp
            2
        }
        0
    }

    /// Get the number of hardware watchpoints
    pub fn hw_watchpoints() -> u8 {
        #[cfg(target_arch = "arm")]
        {
            4
        }
        #[cfg(target_arch = "riscv")]
        {
            2
        }
        0
    }
}

// ============================================================================
// Cross-Compilation Configuration
// ============================================================================

/// Cross-compilation target triple helpers
pub mod triple {
    /// Parse a target triple into components
    #[derive(Debug, Clone)]
    pub struct TargetTriple {
        /// Architecture
        pub arch: &'static str,
        /// Vendor
        pub vendor: &'static str,
        /// Operating system
        pub os: &'static str,
        /// Environment
        pub env: &'static str,
        /// ABI
        pub abi: &'static str,
    }

    impl TargetTriple {
        /// Parse a target triple string
        pub fn parse(triple: &str) -> Option<Self> {
            let parts: Vec<&str> = triple.split('-').collect();
            if parts.len() < 3 {
                return None;
            }

            Some(Self {
                arch: parts[0],
                vendor: parts.get(1).unwrap_or(&""),
                os: parts.get(2).unwrap_or(&""),
                env: parts.get(3).unwrap_or(&""),
                abi: parts.get(4).unwrap_or(&""),
            })
        }

        /// Create triple for Cortex-M4F
        pub const fn cortex_m4f() -> Self {
            Self {
                arch: "thumbv7em-none-eabihf",
                vendor: "",
                os: "none",
                env: "eabihf",
                abi: "",
            }
        }

        /// Create triple for RISC-V 32-bit
        pub const fn riscv32gc() -> Self {
            Self {
                arch: "riscv32gc-unknown-none-elf",
                vendor: "unknown",
                os: "none",
                env: "elf",
                abi: "",
            }
        }

        /// Create triple for RISC-V 64-bit
        pub const fn riscv64gc() -> Self {
            Self {
                arch: "riscv64gc-unknown-none-elf",
                vendor: "unknown",
                os: "none",
                env: "elf",
                abi: "",
            }
        }
    }

    /// Common target triples
    pub mod triples {
        /// Thumb Cortex-M4F (STM32F4, etc.)
        pub const THUMBV7EM_NONE_EABIHF: &str = "thumbv7em-none-eabihf";
        /// Thumb Cortex-M3 (STM32F1, etc.)
        pub const THUMBV7EM_NONE_EABI: &str = "thumbv7em-none-eabi";
        /// Thumb Cortex-M0+
        pub const THUMBV6M_NONE_EABI: &str = "thumbv6m-none-eabi";
        /// RISC-V 32-bit with G (IMAFDC)
        pub const RISCV32GC_UNKNOWN_NONE_ELF: &str = "riscv32gc-unknown-none-elf";
        /// RISC-V 64-bit with G (IMAFDC)
        pub const RISCV64GC_UNKNOWN_NONE_ELF: &str = "riscv64gc-unknown-none-elf";
        /// Xtensa ESP32
        pub const XTENSA_ESP32_ELF: &str = "xtensa-esp32-elf";
        /// WASM32
        pub const WASM32_UNKNOWN_UNKNOWN: &str = "wasm32-unknown-unknown";
        /// WASM32 with WASI
        pub const WASM32_WASI: &str = "wasm32-wasi";
    }
}

// ============================================================================
// Peripheral Register Addresses
// ============================================================================

/// Common peripheral base addresses
pub mod registers {
    /// ARM Cortex-M peripheral base addresses
    pub mod arm {
        /// System tick timer
        pub const SYSTICK_BASE: u32 = 0xE000_E010;
        /// Nested vectored interrupt controller
        pub const NVIC_BASE: u32 = 0xE000_E100;
        /// System control block
        pub const SCB_BASE: u32 = 0xE000_ED00;
        /// Debug control block
        pub const DCB_BASE: u32 = 0xE000_EDF0;
        /// DWT (Data Watchpoint and Trace)
        pub const DWT_BASE: u32 = 0xE000_1000;
        /// FPB (Flash Patch and Breakpoint)
        pub const FPB_BASE: u32 = 0xE000_2000;
        /// ITM (Instrumentation Trace Macrocell)
        pub const ITM_BASE: u32 = 0xE000_0000;
        /// TPIU (Trace Port Interface Unit)
        pub const TPIU_BASE: u32 = 0xE004_0000;
    }

    /// STM32F4 peripheral base addresses
    pub mod stm32f4 {
        /// GPIO Port A
        pub const GPIOA_BASE: u32 = 0x4002_0000;
        /// GPIO Port B
        pub const GPIOB_BASE: u32 = 0x4002_0400;
        /// GPIO Port C
        pub const GPIOC_BASE: u32 = 0x4002_0800;
        /// Reset and clock control
        pub const RCC_BASE: u32 = 0x4002_3800;
        /// Flash memory
        pub const FLASH_BASE: u32 = 0x4002_3C00;
        /// USART1
        pub const USART1_BASE: u32 = 0x4001_1000;
        /// SPI1
        pub const SPI1_BASE: u32 = 0x4001_3000;
        /// I2C1
        pub const I2C1_BASE: u32 = 0x4000_5400;
        /// ADC1
        pub const ADC1_BASE: u32 = 0x4001_2000;
        /// Timer 1
        pub const TIM1_BASE: u32 = 0x4001_2C00;
        /// Timer 2
        pub const TIM2_BASE: u32 = 0x4000_0000;
        /// Timer 5
        pub const TIM5_BASE: u32 = 0x4000_0C00;
        /// DMA1
        pub const DMA1_BASE: u32 = 0x4002_6000;
        /// DMA2
        pub const DMA2_BASE: u32 = 0x4002_6400;
        /// PWR
        pub const PWR_BASE: u32 = 0x4000_7000;
    }

    /// nRF52 peripheral base addresses
    pub mod nrf52 {
        /// GPIO Port 0
        pub const P0_BASE: u32 = 0x5000_0000;
        /// GPIO Port 1
        pub const P1_BASE: u32 = 0x5000_0300;
        /// UART0
        pub const UART0_BASE: u32 = 0x4000_2000;
        /// SPI0 (TWI0)
        pub const SPI0_BASE: u32 = 0x4000_3000;
        /// TWI0
        pub const TWI0_BASE: u32 = 0x4000_3000;
        /// SPI1 (TWI1)
        pub const SPI1_BASE: u32 = 0x4000_3800;
        /// TWI1
        pub const TWI1_BASE: u32 = 0x4000_3800;
        /// SPIM2
        pub const SPIM2_BASE: u32 = 0x4000_5000;
        /// SAADC
        pub const SAADC_BASE: u32 = 0x4000_7000;
        /// Timer 0
        pub const TIMER0_BASE: u32 = 0x4000_8000;
        /// Timer 1
        pub const TIMER1_BASE: u32 = 0x4000_9000;
        /// RTC0
        pub const RTC0_BASE: u32 = 0x4000_B000;
        /// NVIC
        pub const NVIC_BASE: u32 = 0xE000_E100;
        /// EGU0
        pub const EGU0_BASE: u32 = 0x4000_E000;
        /// CLOCK
        pub const CLOCK_BASE: u32 = 0x4000_0000;
        /// POWER
        pub const POWER_BASE: u32 = 0x4000_0000;
    }

    /// RP2040 peripheral base addresses
    pub mod rp2040 {
        /// IO bank 0
        pub const IO_BANK0_BASE: u32 = 0x4001_4000;
        /// IO bank 1
        pub const IO_BANK1_BASE: u32 = 0x4001_5000;
        /// Pads bank 0
        pub const PADS_BANK0_BASE: u32 = 0x4001_C000;
        /// Pads bank 1
        pub const PADS_BANK1_BASE: u32 = 0x4001_D000;
        /// UART0
        pub const UART0_BASE: u32 = 0x4003_4000;
        /// UART1
        pub const UART1_BASE: u32 = 0x4003_8000;
        /// SPI0
        pub const SPI0_BASE: u32 = 0x4003_0000;
        /// SPI1
        pub const SPI1_BASE: u32 = 0x4003_4000;
        /// I2C0
        pub const I2C0_BASE: u32 = 0x4004_0000;
        /// I2C1
        pub const I2C1_BASE: u32 = 0x4004_8000;
        /// ADC
        pub const ADC_BASE: u32 = 0x4004_C000;
        /// PWM
        pub const PWM_BASE: u32 = 0x4005_0000;
        /// Timer
        pub const TIMER_BASE: u32 = 0x4005_A000;
        /// Watchdog
        pub const WATCHDOG_BASE: u32 = 0x4005_8000;
        /// DMA
        pub const DMA_BASE: u32 = 0x5000_0000;
        /// RTC
        pub const RTC_BASE: u32 = 0x4005_4000;
    }
}

// ============================================================================
// Interrupt Numbers
// ============================================================================

/// ARM Cortex-M interrupt numbers
pub mod irqs {
    /// ARM Cortex-M exception numbers
    pub mod cortex_m {
        /// Reset
        pub const RESET: u8 = 1;
        /// Non-maskable interrupt
        pub const NMI: u8 = 2;
        /// Hard fault
        pub const HARD_FAULT: u8 = 3;
        /// Memory management fault
        pub const MEM_MANAGE: u8 = 4;
        /// Bus fault
        pub const BUS_FAULT: u8 = 5;
        /// Usage fault
        pub const USAGE_FAULT: u8 = 6;
        /// SVCall
        pub const SVCALL: u8 = 11;
        /// Debug monitor
        pub const DEBUG_MON: u8 = 12;
        /// PendSV
        pub const PENDSV: u8 = 14;
        /// SysTick
        pub const SYSTICK: u8 = 15;
    }

    /// STM32F4 interrupt numbers (offset from Cortex-M)
    pub mod stm32f4 {
        /// Window watchdog
        pub const WWDG: u8 = 0;
        /// PVD
        pub const PVD: u8 = 1;
        /// Tamper and timestamp
        pub const TAMP_STAMP: u8 = 2;
        /// RTC wakeup
        pub const RTC_WKUP: u8 = 3;
        /// EXTI line 0
        pub const EXTI0: u8 = 6;
        /// EXTI line 1
        pub const EXTI1: u8 = 7;
        /// EXTI line 2
        pub const EXTI2: u8 = 8;
        /// EXTI line 3
        pub const EXTI3: u8 = 9;
        /// EXTI line 4
        pub const EXTI4: u8 = 10;
        /// DMA1 stream 0
        pub const DMA1_STREAM0: u8 = 11;
        /// DMA1 stream 1
        pub const DMA1_STREAM1: u8 = 12;
        /// DMA1 stream 2
        pub const DMA1_STREAM2: u8 = 13;
        /// DMA1 stream 3
        pub const DMA1_STREAM3: u8 = 14;
        /// DMA1 stream 4
        pub const DMA1_STREAM4: u8 = 15;
        /// DMA1 stream 5
        pub const DMA1_STREAM5: u8 = 16;
        /// DMA1 stream 6
        pub const DMA1_STREAM6: u8 = 17;
        /// ADC
        pub const ADC: u8 = 18;
        /// CAN1 TX
        pub const CAN1_TX: u8 = 19;
        /// CAN1 RX0
        pub const CAN1_RX0: u8 = 20;
        /// CAN1 RX1
        pub const CAN1_RX1: u8 = 21;
        /// CAN1 SCE
        pub const CAN1_SCE: u8 = 22;
        /// EXTI9_5
        pub const EXTI9_5: u8 = 23;
        /// TIM1 break and TIM9
        pub const TIM1_BRK_TIM9: u8 = 24;
        /// TIM1 update and TIM10
        pub const TIM1_UP_TIM10: u8 = 25;
        /// TIM1 trigger and TIM11
        pub const TIM1_TRG_COM_TIM11: u8 = 26;
        /// TIM1 capture compare
        pub const TIM1_CC: u8 = 27;
        /// TIM2
        pub const TIM2: u8 = 28;
        /// TIM3
        pub const TIM3: u8 = 29;
        /// TIM4
        pub const TIM4: u8 = 30;
        /// I2C1 event
        pub const I2C1_EV: u8 = 31;
        /// I2C1 error
        pub const I2C1_ER: u8 = 32;
        /// I2C2 event
        pub const I2C2_EV: u8 = 33;
        /// I2C2 error
        pub const I2C2_ER: u8 = 34;
        /// SPI1
        pub const SPI1: u8 = 35;
        /// SPI2
        pub const SPI2: u8 = 36;
        /// USART1
        pub const USART1: u8 = 37;
        /// USART2
        pub const USART2: u8 = 38;
        /// USART3
        pub const USART3: u8 = 39;
        /// EXTI15_10
        pub const EXTI15_10: u8 = 40;
        /// RTC alarm
        pub const RTC_ALARM: u8 = 41;
        /// OTG FS wakeup
        pub const OTG_FS_WKUP: u8 = 42;
    }

    /// nRF52 interrupt numbers
    pub mod nrf52 {
        /// FPU
        pub const FPU: u8 = 0;
        /// Cached and PPU
        pub const CACHED_PPU: u8 = 1;
        /// SPIM0 SPIS0 SPI0
        pub const SPIM0_SPIS0_SPI0: u8 = 2;
        /// SPIM1 SPIS1 SPI1
        pub const SPIM1_SPIS1_SPI1: u8 = 3;
        /// SPIM2 SPIS2 SPI2
        pub const SPIM2_SPIS2_SPI2: u8 = 4;
        /// SPIM3 SPIS3 SPI3
        pub const SPIM3_SPIS3_SPI3: u8 = 5;
        /// TWI0
        pub const TWI0: u8 = 6;
        /// TWI1
        pub const TWI1: u8 = 7;
        /// UART0
        pub const UART0: u8 = 8;
        /// UART1
        pub const UART1: u8 = 9;
        /// SPI0/TWI0
        pub const SPI0_TWI0: u8 = 18;
        /// SPI1/TWI1
        pub const SPI1_TWI1: u8 = 19;
        /// GPIOTE
        pub const GPIOTE: u8 = 16;
        /// ADC
        pub const ADC: u8 = 21;
        /// TIMER0
        pub const TIMER0: u8 = 23;
        /// TIMER1
        pub const TIMER1: u8 = 24;
        /// TIMER2
        pub const TIMER2: u8 = 25;
        /// RTC0
        pub const RTC0: u8 = 27;
        /// TEMP
        pub const TEMP: u8 = 28;
        /// RNG
        pub const RNG: u8 = 29;
        /// RTC1
        pub const RTC1: u8 = 30;
        /// WDT
        pub const WDT: u8 = 31;
    }

    /// RP2040 interrupt numbers
    pub mod rp2040 {
        /// TIMER_IRQ_0
        pub const TIMER_IRQ_0: u8 = 0;
        /// TIMER_IRQ_1
        pub const TIMER_IRQ_1: u8 = 1;
        /// TIMER_IRQ_2
        pub const TIMER_IRQ_2: u8 = 2;
        /// TIMER_IRQ_3
        pub const TIMER_IRQ_3: u8 = 3;
        /// PWM_IRQ_WRAP
        pub const PWM_IRQ_WRAP: u8 = 4;
        /// DMA_IRQ_0
        pub const DMA_IRQ_0: u8 = 5;
        /// DMA_IRQ_1
        pub const DMA_IRQ_1: u8 = 6;
        /// USBCTRL_IRQ
        pub const USBCTRL_IRQ: u8 = 7;
        /// PIO0_IRQ_0
        pub const PIO0_IRQ_0: u8 = 8;
        /// PIO0_IRQ_1
        pub const PIO0_IRQ_1: u8 = 9;
        /// PIO1_IRQ_0
        pub const PIO1_IRQ_0: u8 = 10;
        /// PIO1_IRQ_1
        pub const PIO1_IRQ_1: u8 = 11;
        /// DMA_IRQ_0 (shared)
        pub const DMA_IRQ_0_SHARED: u8 = 12;
        /// DMA_IRQ_1 (shared)
        pub const DMA_IRQ_1_SHARED: u8 = 13;
        /// SPI0
        pub const SPI0: u8 = 14;
        /// SPI1
        pub const SPI1: u8 = 15;
        /// UART0
        pub const UART0: u8 = 16;
        /// UART1
        pub const UART1: u8 = 17;
        /// ADC FIFO IRQ
        pub const ADC_FIFO: u8 = 18;
        /// I2C0
        pub const I2C0: u8 = 19;
        /// I2C1
        pub const I2C1: u8 = 20;
    }
}

// ============================================================================
// Startup and Linker Script Helpers
// ============================================================================

/// Memory regions
#[derive(Debug, Clone, Copy)]
pub struct MemoryRegion {
    /// Region name
    pub name: &'static str,
    /// Base address
    pub base: u32,
    /// Size in bytes
    pub size: u32,
}

impl MemoryRegion {
    /// Create a new memory region
    pub const fn new(name: &'static str, base: u32, size: u32) -> Self {
        Self { name, base, size }
    }

    /// Check if an address is within this region
    pub const fn contains(&self, addr: u32) -> bool {
        addr >= self.base && addr < self.base + self.size
    }

    /// Check if this region overlaps with another
    pub const fn overlaps(&self, other: &MemoryRegion) -> bool {
        self.contains(other.base) 
            || self.contains(other.base + other.size - 1)
            || other.contains(self.base)
    }

    /// Get the end address
    pub const fn end(&self) -> u32 {
        self.base + self.size
    }
}

/// Flash memory region
pub const FLASH: MemoryRegion = MemoryRegion::new("FLASH", 0x0800_0000, 0x0010_0000);

/// RAM region
pub const RAM: MemoryRegion = MemoryRegion::new("RAM", 0x2000_0000, 0x0003_0000);

/// CCM (Core Coupled Memory) region
pub const CCM: MemoryRegion = MemoryRegion::new("CCM", 0x1000_0000, 0x0001_0000);

/// Backup RAM region
pub const BACKUP_RAM: MemoryRegion = MemoryRegion::new("BACKUP_RAM", 0x4002_4000, 0x0000_1000);
