// Mobile platform targets
// Phase 9: Mobile

use std::collections::HashMap;
use std::path::PathBuf;

// ============================================================================
// Core Types
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum MobileTarget {
    IOS {
        arch: ArmArch,
        deployment_target: String,
        enable_bitcode: bool,
    },
    Android {
        abi: AndroidAbi,
        min_sdk: u32,
        target_sdk: u32,
    },
}

impl MobileTarget {
    pub fn target_triple(&self) -> String {
        match self {
            MobileTarget::IOS { arch, .. } => arch.to_triple(),
            MobileTarget::Android { abi, .. } => abi.to_triple(),
        }
    }

    pub fn platform_name(&self) -> &'static str {
        match self {
            MobileTarget::IOS { .. } => "iOS",
            MobileTarget::Android { .. } => "Android",
        }
    }

    pub fn is_ios(&self) -> bool {
        matches!(self, MobileTarget::IOS { .. })
    }

    pub fn is_android(&self) -> bool {
        matches!(self, MobileTarget::Android { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ArmArch {
    Arm64,
    Armv7,
    Thumb,
}

impl ArmArch {
    pub fn to_triple(&self) -> String {
        match self {
            ArmArch::Arm64 => "aarch64-apple-ios".to_string(),
            ArmArch::Armv7 => "arm-apple-ios".to_string(),
            ArmArch::Thumb => "thumbv7-apple-ios".to_string(),
        }
    }

    pub fn to_c_arch(&self) -> &'static str {
        match self {
            ArmArch::Arm64 => "arm64",
            ArmArch::Armv7 => "arm",
            ArmArch::Thumb => "thumb",
        }
    }

    pub fn supports_neon(&self) -> bool {
        matches!(self, ArmArch::Arm64 | ArmArch::Armv7)
    }

    pub fn simd_width(&self) -> u32 {
        match self {
            ArmArch::Arm64 => 128,
            ArmArch::Armv7 => 128,
            ArmArch::Thumb => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AndroidAbi {
    Arm64V8a,
    ArmV7a,
    X86_64,
    X86,
    Riscv64,
}

impl AndroidAbi {
    pub fn to_triple(&self) -> String {
        match self {
            AndroidAbi::Arm64V8a => "aarch64-linux-android".to_string(),
            AndroidAbi::ArmV7a => "arm-linux-androideabi".to_string(),
            AndroidAbi::X86_64 => "x86_64-linux-android".to_string(),
            AndroidAbi::X86 => "i686-linux-android".to_string(),
            AndroidAbi::Riscv64 => "riscv64-linux-android".to_string(),
        }
    }

    pub fn to_android_name(&self) -> &'static str {
        match self {
            AndroidAbi::Arm64V8a => "arm64-v8a",
            AndroidAbi::ArmV7a => "armeabi-v7a",
            AndroidAbi::X86_64 => "x86_64",
            AndroidAbi::X86 => "x86",
            AndroidAbi::Riscv64 => "riscv64",
        }
    }

    pub fn supports_simd(&self) -> bool {
        matches!(self, AndroidAbi::Arm64V8a | AndroidAbi::ArmV7a | AndroidAbi::X86_64 | AndroidAbi::X86)
    }

    pub fn all() -> Vec<AndroidAbi> {
        vec![
            AndroidAbi::Arm64V8a,
            AndroidAbi::ArmV7a,
            AndroidAbi::X86_64,
            AndroidAbi::X86,
            AndroidAbi::Riscv64,
        }
    }

    pub fn recommended() -> Vec<AndroidAbi> {
        vec![
            AndroidAbi::Arm64V8a,
            AndroidAbi::ArmV7a,
            AndroidAbi::X86_64,
        ]
    }
}

// ============================================================================
// iOS Target Configuration
// ============================================================================

#[derive(Debug, Clone)]
pub struct IosTargetConfig {
    pub arch: ArmArch,
    pub deployment_target: String,
    pub enable_bitcode: bool,
    pub enable_arc: bool,
    pub swift_version: SwiftVersion,
    pub frameworks: Vec<String>,
    pub entitlements: HashMap<String, String>,
}

impl IosTargetConfig {
    pub fn new(arch: ArmArch) -> Self {
        Self {
            arch,
            deployment_target: "15.0".to_string(),
            enable_bitcode: false,
            enable_arc: true,
            swift_version: SwiftVersion::V5,
            frameworks: vec![
                "Foundation".to_string(),
                "UIKit".to_string(),
                "AVFoundation".to_string(),
                "CoreMotion".to_string(),
                "CoreLocation".to_string(),
            ],
            entitlements: HashMap::new(),
        }
    }

    pub fn simulator() -> Self {
        Self::new(ArmArch::Arm64)
            .with_deployment_target("15.0")
            .with_frameworks(vec![
                "Foundation".to_string(),
                "SwiftUI".to_string(),
                "AVFoundation".to_string(),
            ])
    }

    pub fn with_deployment_target(mut self, version: &str) -> Self {
        self.deployment_target = version.to_string();
        self
    }

    pub fn with_bitcode(mut self, enable: bool) -> Self {
        self.enable_bitcode = enable;
        self
    }

    pub fn with_swift_version(mut self, version: SwiftVersion) -> Self {
        self.swift_version = version;
        self
    }

    pub fn with_frameworks(mut self, frameworks: Vec<String>) -> Self {
        self.frameworks = frameworks;
        self
    }

    pub fn add_framework(&mut self, framework: &str) {
        if !self.frameworks.contains(&framework.to_string()) {
            self.frameworks.push(framework.to_string());
        }
    }

    pub fn add_entitlement(&mut self, key: &str, value: &str) {
        self.entitlements.insert(key.to_string(), value.to_string());
    }

    pub fn to_target(&self) -> MobileTarget {
        MobileTarget::IOS {
            arch: self.arch,
            deployment_target: self.deployment_target.clone(),
            enable_bitcode: self.enable_bitcode,
        }
    }

    pub fn min_deployment_target(&self) -> (u32, u32) {
        let parts: Vec<&str> = self.deployment_target.split('.').collect();
        let major: u32 = parts.first().and_then(|s| s.parse().ok()).unwrap_or(15);
        let minor: u32 = parts.get(1).and_then(|s| s.parse().ok()).unwrap_or(0);
        (major, minor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SwiftVersion {
    V4,
    V4_2,
    V5,
    V5_5,
    V5_7,
}

impl SwiftVersion {
    pub fn to_string(&self) -> String {
        match self {
            SwiftVersion::V4 => "4.0".to_string(),
            SwiftVersion::V4_2 => "4.2".to_string(),
            SwiftVersion::V5 => "5.0".to_string(),
            SwiftVersion::V5_5 => "5.5".to_string(),
            SwiftVersion::V5_7 => "5.7".to_string(),
        }
    }
}

// ============================================================================
// Android Target Configuration
// ============================================================================

#[derive(Debug, Clone)]
pub struct AndroidTargetConfig {
    pub abi: AndroidAbi,
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub compile_sdk: u32,
    pub ndk_version: String,
    pub cmake_version: String,
    pub enable_unsigned: bool,
    pub enable_standalone: bool,
}

impl AndroidTargetConfig {
    pub fn new(abi: AndroidAbi) -> Self {
        Self {
            abi,
            min_sdk: 24,
            target_sdk: 34,
            compile_sdk: 34,
            ndk_version: "26.1.10909125".to_string(),
            cmake_version: "3.22.1".to_string(),
            enable_unsigned: false,
            enable_standalone: true,
        }
    }

    pub fn with_min_sdk(mut self, min_sdk: u32) -> Self {
        self.min_sdk = min_sdk;
        self
    }

    pub fn with_target_sdk(mut self, target_sdk: u32) -> Self {
        self.target_sdk = target_sdk;
        self
    }

    pub fn with_ndk_version(mut self, version: &str) -> Self {
        self.ndk_version = version.to_string();
        self
    }

    pub fn enable_debug_builds(mut self) -> Self {
        self.enable_unsigned = true;
        self
    }

    pub fn to_target(&self) -> MobileTarget {
        MobileTarget::Android {
            abi: self.abi,
            min_sdk: self.min_sdk,
            target_sdk: self.target_sdk,
        }
    }

    pub fn ndk_path(&self) -> String {
        format!("$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/{}/", self.ndk_host())
    }

    pub fn ndk_host(&self) -> &'static str {
        #[cfg(target_os = "windows")]
        return "windows-x86_64";
        #[cfg(target_os = "macos")]
        return "darwin-x86_64";
        #[cfg(target_os = "linux")]
        return "linux-x86_64";
    }

    pub fn sysroot(&self) -> String {
        format!("{}/sysroot", self.ndk_path())
    }
}

// ============================================================================
// Cross-Compilation Setup
// ============================================================================

#[derive(Debug, Clone)]
pub struct CrossCompileConfig {
    pub target: MobileTarget,
    pub sysroot: Option<PathBuf>,
    pub toolchain_path: Option<PathBuf>,
    pub linker: Option<String>,
    pub ar: Option<String>,
    pub cc: Option<String>,
    pub cxx: Option<String>,
    pub cflags: Vec<String>,
    pub cxxflags: Vec<String>,
    pub ldflags: Vec<String>,
}

impl CrossCompileConfig {
    pub fn for_ios(arch: ArmArch) -> Self {
        Self {
            target: MobileTarget::IOS {
                arch,
                deployment_target: "15.0".to_string(),
                enable_bitcode: false,
            },
            sysroot: None,
            toolchain_path: None,
            linker: None,
            ar: None,
            cc: None,
            cxx: None,
            cflags: vec![
                "-target".to_string(),
                arch.to_triple(),
                "-isysroot".to_string(),
                "$(xcrun --sdk iphoneos --show-sdk-path)".to_string(),
                "-miphoneos-version-min=15.0".to_string(),
            ],
            cxxflags: vec![],
            ldflags: vec![],
        }
    }

    pub fn for_android(abi: AndroidAbi, ndk_home: &str) -> Self {
        Self {
            target: MobileTarget::Android {
                abi: abi.clone(),
                min_sdk: 24,
                target_sdk: 34,
            },
            sysroot: Some(PathBuf::from(format!("{}/toolchains/llvm/prebuilt/linux-x86_64/sysroot", ndk_home))),
            toolchain_path: Some(PathBuf::from(format!("{}/toolchains/llvm/prebuilt/linux-x86_64/bin", ndk_home))),
            linker: Some(format!("{}-{}", abi.to_triple(), "clang")),
            ar: Some(format!("{}-{}", abi.to_triple(), "ar")),
            cc: Some(format!("{}-clang", abi.to_triple())),
            cxx: Some(format!("{}-clang++", abi.to_triple())),
            cflags: vec![
                "-target".to_string(),
                format!("{}21", abi.to_triple()),
                "-fPIC".to_string(),
            ],
            cxxflags: vec![],
            ldflags: vec![],
        }
    }

    pub fn with_sysroot(mut self, path: PathBuf) -> Self {
        self.sysroot = Some(path);
        self
    }

    pub fn with_toolchain_path(mut self, path: PathBuf) -> Self {
        self.toolchain_path = Some(path);
        self
    }

    pub fn with_cflags(mut self, flags: Vec<String>) -> Self {
        self.cflags.extend(flags);
        self
    }

    pub fn with_ldflags(mut self, flags: Vec<String>) -> Self {
        self.ldflags.extend(flags);
        self
    }
}

// ============================================================================
// NDK / JNI Integration
// ============================================================================

#[derive(Debug, Clone)]
pub struct JniConfig {
    pub package_name: String,
    pub class_name: String,
    pub methods: Vec<JniMethod>,
    pub native_libraries: Vec<String>,
}

impl JniConfig {
    pub fn new(package_name: &str, class_name: &str) -> Self {
        Self {
            package_name: package_name.to_string(),
            class_name: class_name.to_string(),
            methods: Vec::new(),
            native_libraries: Vec::new(),
        }
    }

    pub fn add_method(&mut self, method: JniMethod) {
        self.methods.push(method);
    }

    pub fn add_native_library(&mut self, lib_name: &str) {
        self.native_libraries.push(lib_name.to_string());
    }

    pub fn full_class_name(&self) -> String {
        format!("{}/{}", self.package_name.replace('.', "/"), self.class_name)
    }

    pub fn jni_signature(&self) -> String {
        format!("L{};", self.full_class_name())
    }
}

#[derive(Debug, Clone)]
pub struct JniMethod {
    pub name: String,
    pub signature: JniSignature,
    pub return_type: JniType,
    pub parameters: Vec<JniType>,
}

impl JniMethod {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            signature: JniSignature::Method,
            return_type: JniType::Void,
            parameters: Vec::new(),
        }
    }

    pub fn with_return_type(mut self, return_type: JniType) -> Self {
        self.return_type = return_type;
        self
    }

    pub fn with_param(mut self, param_type: JniType) -> Self {
        self.parameters.push(param_type);
        self
    }

    pub fn to_jni_name(&self) -> String {
        format!("Java_{}_{}", self.signature, self.name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JniSignature {
    Method,
    Constructor,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JniType {
    Void,
    Boolean,
    Byte,
    Char,
    Short,
    Int,
    Long,
    Float,
    Double,
    String,
    Object,
    Array,
}

impl JniType {
    pub fn to_jni_char(&self) -> &'static str {
        match self {
            JniType::Void => "V",
            JniType::Boolean => "Z",
            JniType::Byte => "B",
            JniType::Char => "C",
            JniType::Short => "S",
            JniType::Int => "I",
            JniType::Long => "J",
            JniType::Float => "F",
            JniType::Double => "D",
            JniType::String => "Ljava/lang/String;",
            JniType::Object => "Ljava/lang/Object;",
            JniType::Array => "[",
        }
    }
}

// ============================================================================
// Platform SDK Detection
// ============================================================================

pub struct SdkDetector;

impl SdkDetector {
    pub fn find_xcode_path() -> Option<PathBuf> {
        #[cfg(target_os = "macos")]
        {
            let path = PathBuf::from("/Applications/Xcode.app/Contents/Developer");
            if path.exists() {
                return Some(path);
            }
        }
        None
    }

    pub fn find_ios_sdk_path() -> Option<PathBuf> {
        Self::find_xcode_path().map(|p| p.join("Platforms/iPhoneOS.platform/Developer/SDKs"))
    }

    pub fn find_simulator_sdk_path() -> Option<PathBuf> {
        Self::find_xcode_path().map(|p| p.join("Platforms/iPhoneSimulator.platform/Developer/SDKs"))
    }

    pub fn find_android_ndk_home() -> Option<PathBuf> {
        std::env::var("ANDROID_NDK_HOME")
            .or_else(|_| std::env::var("ANDROID_NDK_ROOT"))
            .ok()
            .map(PathBuf::from)
            .filter(|p| p.exists())
    }

    pub fn find_android_sdk_home() -> Option<PathBuf> {
        std::env::var("ANDROID_HOME")
            .or_else(|_| std::env::var("ANDROID_SDK_ROOT"))
            .ok()
            .map(PathBuf::from)
            .filter(|p| p.exists())
    }

    pub fn detect_available_abis() -> Vec<AndroidAbi> {
        Self::find_android_ndk_home()
            .map(|ndk| {
                let abi_dir = ndk.join("toolchains/llvm/prebuilt");
                if abi_dir.exists() {
                    AndroidAbi::all()
                        .into_iter()
                        .filter(|abi| {
                            let toolchain = format!("{}-{}", abi.to_triple(), "clang");
                            abi_dir.join("bin").join(&toolchain).exists() ||
                            abi_dir.join("bin").join(format!("{}.exe", toolchain)).exists()
                        })
                        .collect()
                } else {
                    vec![]
                }
            })
            .unwrap_or_default()
    }
}

// ============================================================================
// Mobile-Specific Intrinsics
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SimdArchitecture {
    Neon,
    Sse,
    Avx,
    Avx512,
    WasmSimd,
    RiscvVector,
}

impl SimdArchitecture {
    pub fn for_target(target: &MobileTarget) -> Option<Self> {
        match target {
            MobileTarget::IOS { arch, .. } => {
                if arch.supports_neon() {
                    Some(SimdArchitecture::Neon)
                } else {
                    None
                }
            }
            MobileTarget::Android { abi, .. } => {
                match abi {
                    AndroidAbi::Arm64V8a | AndroidAbi::ArmV7a => Some(SimdArchitecture::Neon),
                    AndroidAbi::X86_64 => Some(SimdArchitecture::Avx),
                    AndroidAbi::X86 => Some(SimdArchitecture::Sse),
                    AndroidAbi::Riscv64 => Some(SimdArchitecture::RiscvVector),
                }
            }
        }
    }

    pub fn intrinsic_prefix(&self) -> &'static str {
        match self {
            SimdArchitecture::Neon => "__builtin_neon_",
            SimdArchitecture::Sse => "_mm_",
            SimdArchitecture::Avx => "_mm256_",
            SimdArchitecture::Avx512 => "_mm512_",
            SimdArchitecture::WasmSimd => "wasm_",
            SimdArchitecture::RiscvVector => "riscv_v_",
        }
    }

    pub fn lane_count(&self) -> u32 {
        match self {
            SimdArchitecture::Neon => 128,
            SimdArchitecture::Sse => 128,
            SimdArchitecture::Avx => 256,
            SimdArchitecture::Avx512 => 512,
            SimdArchitecture::WasmSimd => 128,
            SimdArchitecture::RiscvVector => 128,
        }
    }
}

// ============================================================================
// Target Builder
// ============================================================================

pub struct TargetBuilder {
    targets: Vec<MobileTarget>,
    default_target: Option<MobileTarget>,
}

impl TargetBuilder {
    pub fn new() -> Self {
        Self {
            targets: Vec::new(),
            default_target: None,
        }
    }

    pub fn add_target(mut self, target: MobileTarget) -> Self {
        self.targets.push(target);
        self
    }

    pub fn add_ios_all(self) -> Self {
        self.add_target(MobileTarget::IOS {
            arch: ArmArch::Arm64,
            deployment_target: "15.0".to_string(),
            enable_bitcode: false,
        })
    }

    pub fn add_android_all(self) -> Self {
        self.add_target(MobileTarget::Android {
            abi: AndroidAbi::Arm64V8a,
            min_sdk: 24,
            target_sdk: 34,
        })
        .add_target(MobileTarget::Android {
            abi: AndroidAbi::ArmV7a,
            min_sdk: 24,
            target_sdk: 34,
        })
        .add_target(MobileTarget::Android {
            abi: AndroidAbi::X86_64,
            min_sdk: 24,
            target_sdk: 34,
        })
    }

    pub fn set_default(mut self, target: MobileTarget) -> Self {
        self.default_target = Some(target);
        self
    }

    pub fn build(self) -> Vec<MobileTarget> {
        if self.default_target.is_none() && !self.targets.is_empty() {
            let _ = &self.default_target;
        }
        self.targets
    }
}

impl Default for TargetBuilder {
    fn default() -> Self {
        Self::new()
    }
}
