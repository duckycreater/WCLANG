// src/backend/clr/assembly.rs
//! .NET Assembly Generation
//! 
//! Generates .NET assemblies (DLL/EXE) from compiled CIL bytecode.
//! Supports writing ILASM-compatible text format and raw CIL bytes.

use super::cil_emitter::{
    CilEmitter, CilMethodBody, CilType, CilLocalVar, CilInstruction, CilOpcode,
    CilOperand, MethodRef, FieldRef, LabelRef,
};

/// Assembly visibility
#[derive(Debug, Clone)]
pub enum AssemblyVisibility {
    Public,
    Private,
}

/// Assembly reference
#[derive(Debug, Clone)]
pub struct AssemblyRef {
    pub name: String,
    pub version: (u16, u16, u16, u16),
    pub culture: String,
    pub public_key_token: Option<Vec<u8>>,
}

/// Custom attribute
#[derive(Debug, Clone)]
pub struct CustomAttribute {
    pub name: String,
    pub constructor: MethodRef,
    pub data: Vec<u8>,
}

/// Type reference
#[derive(Debug, Clone)]
pub struct TypeRef {
    pub name: String,
    pub namespace: String,
    pub visibility: AssemblyVisibility,
    pub enclosing_type: Option<Box<TypeRef>>,
}

/// Field definition
#[derive(Debug, Clone)]
pub struct FieldDef {
    pub name: String,
    pub field_type: CilType,
    pub visibility: AssemblyVisibility,
    pub is_static: bool,
    pub is_literal: bool,
    pub constant_value: Option<CilOperand>,
}

/// Method definition
#[derive(Debug, Clone)]
pub struct MethodDef {
    pub name: String,
    pub signature: MethodSignature,
    pub body: Option<CilMethodBody>,
    pub visibility: AssemblyVisibility,
    pub is_static: bool,
    pub is_virtual: bool,
    pub is_final: bool,
    pub is_abstract: bool,
    pub is_special_name: bool,
    pub impl_attributes: ImplAttributes,
}

impl MethodDef {
    pub fn new(name: &str) -> Self {
        MethodDef {
            name: name.to_string(),
            signature: MethodSignature::default(),
            body: None,
            visibility: AssemblyVisibility::Private,
            is_static: false,
            is_virtual: false,
            is_final: false,
            is_abstract: false,
            is_special_name: false,
            impl_attributes: ImplAttributes::IL,
        }
    }
    
    pub fn with_signature(mut self, sig: MethodSignature) -> Self {
        self.signature = sig;
        self
    }
    
    pub fn with_body(mut self, body: CilMethodBody) -> Self {
        self.body = Some(body);
        self
    }
    
    pub fn with_visibility(mut self, vis: AssemblyVisibility) -> Self {
        self.visibility = vis;
        self
    }
}

/// Method signature
#[derive(Debug, Clone, Default)]
pub struct MethodSignature {
    pub calling_convention: CallingConvention,
    pub params: Vec<(String, CilType)>,
    pub return_type: CilType,
    pub generic_params: usize,
}

impl MethodSignature {
    pub fn new(ret_type: CilType) -> Self {
        MethodSignature {
            calling_convention: CallingConvention::Default,
            params: Vec::new(),
            return_type: ret_type,
            generic_params: 0,
        }
    }
    
    pub fn with_params(mut self, params: Vec<(String, CilType)>) -> Self {
        self.params = params;
        self
    }
}

/// Calling convention
#[derive(Debug, Clone, Default)]
pub enum CallingConvention {
    #[default]
    Default,
    Cdecl,
    Stdcall,
    Thiscall,
    Fastcall,
    Vararg,
    Generic,
}

impl CallingConvention {
    pub fn to_ilasm(&self) -> &str {
        match self {
            CallingConvention::Default => "",
            CallingConvention::Cdecl => "unmanaged cdecl",
            CallingConvention::Stdcall => "unmanaged stdcall",
            CallingConvention::Thiscall => "unmanaged thiscall",
            CallingConvention::Fastcall => "unmanaged fastcall",
            CallingConvention::Vararg => "vararg",
            CallingConvention::Generic => "generic",
        }
    }
}

/// Implementation attributes
#[derive(Debug, Clone, Default)]
pub struct ImplAttributes {
    pub kind: ImplKind,
}

#[derive(Debug, Clone, Default)]
pub enum ImplKind {
    #[default]
    IL,
    Managed,
    Native,
    OptIL,
    Runtime,
}

impl ImplAttributes {
    pub fn to_ilasm(&self) -> &str {
        match self.kind {
            ImplKind::IL => "cil managed",
            ImplKind::Managed => "managed",
            ImplKind::Native => "native unmanaged",
            ImplKind::OptIL => "cil managed opt",
            ImplKind::Runtime => "runtime",
        }
    }
}

/// Property definition
#[derive(Debug, Clone)]
pub struct PropertyDef {
    pub name: String,
    pub prop_type: CilType,
    pub getter: Option<Box<MethodDef>>,
    pub setter: Option<Box<MethodDef>>,
}

/// Event definition
#[derive(Debug, Clone)]
pub struct EventDef {
    pub name: String,
    pub event_type: CilType,
    pub add_method: Option<Box<MethodDef>>,
    pub remove_method: Option<Box<MethodDef>>,
}

/// Type definition
#[derive(Debug, Clone)]
pub struct TypeDef {
    pub name: String,
    pub namespace: Option<String>,
    pub visibility: AssemblyVisibility,
    pub extends: Option<CilType>,
    pub implements: Vec<CilType>,
    pub fields: Vec<FieldDef>,
    pub methods: Vec<MethodDef>,
    pub properties: Vec<PropertyDef>,
    pub events: Vec<EventDef>,
    pub nested_types: Vec<TypeDef>,
    pub is_abstract: bool,
    pub is_sealed: bool,
    pub is_interface: bool,
    pub is_value_type: bool,
    pub is_sequential_layout: bool,
}

impl TypeDef {
    pub fn new(name: &str) -> Self {
        TypeDef {
            name: name.to_string(),
            namespace: None,
            visibility: AssemblyVisibility::Public,
            extends: None,
            implements: Vec::new(),
            fields: Vec::new(),
            methods: Vec::new(),
            properties: Vec::new(),
            events: Vec::new(),
            nested_types: Vec::new(),
            is_abstract: false,
            is_sealed: false,
            is_interface: false,
            is_value_type: false,
            is_sequential_layout: false,
        }
    }
    
    pub fn with_namespace(mut self, ns: &str) -> Self {
        self.namespace = Some(ns.to_string());
        self
    }
    
    pub fn with_visibility(mut self, vis: AssemblyVisibility) -> Self {
        self.visibility = vis;
        self
    }
    
    pub fn add_field(&mut self, field: FieldDef) {
        self.fields.push(field);
    }
    
    pub fn add_method(&mut self, method: MethodDef) {
        self.methods.push(method);
    }
    
    /// Get full name
    pub fn full_name(&self) -> String {
        if let Some(ns) = &self.namespace {
            format!("{}.{}", ns, self.name)
        } else {
            self.name.clone()
        }
    }
    
    /// Generate ILASM text
    pub fn to_ilasm(&self) -> String {
        let mut lines = Vec::new();
        
        // Visibility
        let vis_str = match self.visibility {
            AssemblyVisibility::Public => ".public",
            AssemblyVisibility::Private => ".private",
        };
        
        // Type flags
        let mut flags = Vec::new();
        if self.is_abstract { flags.push("abstract"); }
        if self.is_sealed { flags.push("sealed"); }
        if self.is_interface { flags.push("interface"); }
        if self.is_value_type { flags.push("valuetype"); }
        if self.is_sequential_layout { flags.push("sequential"); }
        
        let flags_str = if flags.is_empty() {
            String::new()
        } else {
            format!(" [{}]", flags.join(" "))
        };
        
        // Extends
        let extends_str = if let Some(base) = &self.extends {
            format!(" extends {}", base.to_ilasm())
        } else {
            String::new()
        };
        
        // Implements
        let implements_str = if self.implements.is_empty() {
            String::new()
        } else {
            let impls: Vec<String> = self.implements.iter().map(|t| t.to_ilasm()).collect();
            format!(" implements {}", impls.join(", "))
        };
        
        lines.push(format!("{} {} {}{}{}{", vis_str, self.full_name(), flags_str, extends_str, implements_str,
            if self.is_interface { "" } else { " {" }
        ));
        
        // Nested types
        for nested in &self.nested_types {
            let nested_str = nested.to_ilasm();
            for line in nested_str.lines() {
                lines.push(format!("  {}", line));
            }
        }
        
        // Fields
        for field in &self.fields {
            let field_vis = match field.visibility {
                AssemblyVisibility::Public => ".public",
                AssemblyVisibility::Private => ".private",
            };
            let static_str = if field.is_static { " static" } else { "" };
            let field_type_str = field.field_type.to_ilasm();
            
            let mut field_line = format!("  {} field{} {} {}", field_vis, static_str, field_type_str, field.name);
            
            if field.is_literal {
                if let Some(val) = &field.constant_value {
                    field_line.push_str(&format!(" = {}", operand_to_string(val)));
                }
            }
            
            lines.push(field_line);
        }
        
        // Methods
        for method in &self.methods {
            lines.push(String::new());
            lines.push(format!("  .method {}", method.to_ilasm_header()));
            
            if let Some(body) = &method.body {
                lines.push("  {".to_string());
                for line in body.to_ilasm().lines() {
                    lines.push(format!("    {}", line));
                }
                lines.push("  }".to_string());
            } else if method.is_abstract {
                lines.push("  { }".to_string());
            }
            
            lines.push("  .end method".to_string());
        }
        
        // Properties
        for prop in &self.properties {
            lines.push(String::new());
            lines.push(format!("  .property {} {}()", prop.prop_type.to_ilasm(), prop.name));
            lines.push("  {".to_string());
            if let Some(getter) = &prop.getter {
                lines.push(format!("    .get {}()", getter.name));
            }
            if let Some(setter) = &prop.setter {
                lines.push(format!("    .set {}()", setter.name));
            }
            lines.push("  }".to_string());
            lines.push("  .end property".to_string());
        }
        
        // End type
        if !self.is_interface {
            lines.push("}".to_string());
        }
        
        lines.join("\n")
    }
}

impl MethodDef {
    fn to_ilasm_header(&self) -> String {
        let mut parts = Vec::new();
        
        // Visibility
        let vis_str = match self.visibility {
            AssemblyVisibility::Public => "public",
            AssemblyVisibility::Private => "private",
        };
        parts.push(vis_str.to_string());
        
        // Modifiers
        if self.is_static { parts.push("static".to_string()); }
        if self.is_virtual {
            if self.is_final {
                parts.push("final".to_string());
            }
            parts.push("virtual".to_string());
        }
        if self.is_abstract { parts.push("abstract".to_string()); }
        if self.is_special_name { parts.push("specialname".to_string()); }
        
        // Calling convention
        let conv_str = self.signature.calling_convention.to_ilasm();
        if !conv_str.is_empty() {
            parts.push(conv_str.to_string());
        }
        
        // Return type
        parts.push(self.signature.return_type.to_ilasm());
        
        // Name
        parts.push(format!("{}()", self.name));
        
        // Parameters
        if !self.signature.params.is_empty() {
            let params_str: Vec<String> = self.signature.params.iter()
                .map(|(name, ty)| format!("{} {}", ty.to_ilasm(), name))
                .collect();
            parts.push(format!("({})", params_str.join(", ")));
        } else {
            parts.push("()".to_string());
        }
        
        // Impl attributes
        parts.push(format!("{}{{", self.impl_attributes.to_ilasm()));
        
        parts.join(" ")
    }
}

/// Assembly manifest
#[derive(Debug, Clone)]
pub struct AssemblyManifest {
    pub name: String,
    pub version: (u16, u16, u16, u16),
    pub culture: String,
    pub public_key: Option<Vec<u8>>,
    pub hash_algorithm: HashAlgorithm,
    pub flags: AssemblyFlags,
    pub custom_attributes: Vec<CustomAttribute>,
}

impl Default for AssemblyManifest {
    fn default() -> Self {
        AssemblyManifest {
            name: String::new(),
            version: (1, 0, 0, 0),
            culture: "neutral".to_string(),
            public_key: None,
            hash_algorithm: HashAlgorithm::SHA1,
            flags: AssemblyFlags::None,
            custom_attributes: Vec::new(),
        }
    }
}

impl AssemblyManifest {
    pub fn new(name: &str) -> Self {
        let mut manifest = Self::default();
        manifest.name = name.to_string();
        manifest
    }
    
    pub fn with_version(mut self, major: u16, minor: u16, build: u16, revision: u16) -> Self {
        self.version = (major, minor, build, revision);
        self
    }
    
    pub fn with_public_key(mut self, key: Vec<u8>) -> Self {
        self.public_key = Some(key);
        self
    }
}

/// Hash algorithm
#[derive(Debug, Clone, Default)]
pub enum HashAlgorithm {
    #[default]
    SHA1,
    SHA256,
    SHA384,
    SHA512,
    MD5,
}

impl HashAlgorithm {
    pub fn to_ilasm(&self) -> &str {
        match self {
            HashAlgorithm::SHA1 => "SHA1",
            HashAlgorithm::SHA256 => "SHA256",
            HashAlgorithm::SHA384 => "SHA384",
            HashAlgorithm::SHA512 => "SHA512",
            HashAlgorithm::MD5 => "MD5",
        }
    }
}

/// Assembly flags
#[derive(Debug, Clone, Default)]
pub enum AssemblyFlags {
    #[default]
    None,
    PublicKey,
    Retargetable,
    WindowsRuntime,
}

impl AssemblyFlags {
    pub fn to_u32(&self) -> u32 {
        match self {
            AssemblyFlags::None => 0,
            AssemblyFlags::PublicKey => 0x0001,
            AssemblyFlags::Retargetable => 0x0100,
            AssemblyFlags::WindowsRuntime => 0x0200,
        }
    }
}

/// Module definition
#[derive(Debug, Clone)]
pub struct ModuleDef {
    pub name: String,
    pub guid: Option<String>,
    pub mvid: Option<String>,
    pub assembly_ref: Option<String>,
}

/// .NET Assembly Builder
pub struct AssemblyBuilder {
    pub manifest: AssemblyManifest,
    pub module: ModuleDef,
    pub types: Vec<TypeDef>,
    pub assembly_refs: Vec<AssemblyRef>,
    pub extern_types: Vec<TypeRef>,
    pub resources: Vec<ResourceDef>,
}

impl AssemblyBuilder {
    pub fn new(name: &str) -> Self {
        AssemblyBuilder {
            manifest: AssemblyManifest::new(name),
            module: ModuleDef {
                name: format!("{}.dll", name),
                guid: None,
                mvid: None,
                assembly_ref: None,
            },
            types: Vec::new(),
            assembly_refs: Vec::new(),
            extern_types: Vec::new(),
            resources: Vec::new(),
        }
    }
    
    pub fn with_version(mut self, major: u16, minor: u16, build: u16, revision: u16) -> Self {
        self.manifest = self.manifest.with_version(major, minor, build, revision);
        self
    }
    
    pub fn with_culture(mut self, culture: &str) -> Self {
        self.manifest.culture = culture.to_string();
        self
    }
    
    pub fn add_type(&mut self, type_def: TypeDef) {
        self.types.push(type_def);
    }
    
    pub fn add_assembly_ref(&mut self, reference: AssemblyRef) {
        self.assembly_refs.push(reference);
    }
    
    /// Add a function as a static method
    pub fn add_function(&mut self, name: &str, params: Vec<(String, CilType)>, 
                        return_type: CilType, body: Option<CilMethodBody>) {
        let mut type_def = TypeDef::new("WClang");
        type_def.namespace = Some("WClang".to_string());
        
        let mut method = MethodDef::new(name);
        method.signature = MethodSignature::new(return_type)
            .with_params(params);
        method.is_static = true;
        method.with_body(body.unwrap_or_else(|| CilMethodBody::new()));
        
        type_def.add_method(method);
        self.add_type(type_def);
    }
    
    /// Compile WClang function declarations to methods
    pub fn compile_functions(&mut self, funcs: &[crate::backend::ast_nodes::FuncDecl]) {
        let mut emitter = CilEmitter::new();
        
        for func in funcs {
            let mut local_emitter = CilEmitter::new();
            let body = local_emitter.compile_func_decl(func);
            
            let params: Vec<(String, CilType)> = func.params.iter()
                .map(|p| (p.name.clone(), CilType::from_wctype(&p.typ)))
                .collect();
            
            let ret_type = func.return_type
                .as_ref()
                .map(CilType::from_wctype)
                .unwrap_or(CilType::Void);
            
            self.add_function(&func.name, params, ret_type, Some(body));
        }
    }
    
    /// Generate ILASM text format
    pub fn to_ilasm(&self) -> String {
        let mut lines = Vec::new();
        
        // Assembly header
        lines.push(format!("// Generated by WClang Compiler v1.0"));
        lines.push(format!("// Assembly: {}", self.manifest.name));
        lines.push(String::new());
        
        // Assembly declaration
        let version_str = format!("{}.{}.{}.{}", 
            self.manifest.version.0,
            self.manifest.version.1,
            self.manifest.version.2,
            self.manifest.version.3
        );
        
        let hash_str = self.manifest.hash_algorithm.to_ilasm();
        
        let mut assembly_directives = vec![
            format!(".assembly {}", self.manifest.name),
            format!("{{"),
            format!("  .hash algorithm {}", hash_str),
            format!("  .ver {}:{}:{}:{}", version_str.0, version_str.1, version_str.2, version_str.3),
        ];
        
        if let Some(pk) = &self.manifest.public_key {
            let pk_hex: Vec<String> = pk.iter().map(|b| format!("{:02X}", b)).collect();
            assembly_directives.push(format!("  .publickeytoken = ({})", pk_hex.join(" ")));
        }
        
        assembly_directives.push(String::from("}"));
        lines.extend(assembly_directives);
        
        lines.push(String::new());
        
        // Assembly references
        for aref in &self.assembly_refs {
            let version_str = format!("{}.{}.{}.{}", 
                aref.version.0, aref.version.1, aref.version.2, aref.version.3);
            let mut ref_line = format!(".assembly extern {}", aref.name);
            ref_line.push_str(&format!(" {{ .ver {}:{}:{}:{}", 
                version_str.0, version_str.1, version_str.2, version_str.3));
            
            if let Some(token) = &aref.public_key_token {
                let token_hex: Vec<String> = token.iter().map(|b| format!("{:02X}", b)).collect();
                ref_line.push_str(&format!(" .publickeytoken = ({})", token_hex.join(" ")));
            }
            
            ref_line.push_str(" }");
            lines.push(ref_line);
        }
        
        lines.push(String::new());
        
        // Module declaration
        lines.push(format!(".module {}", self.module.name));
        
        // Module MVID (if present)
        if let Some(mvid) = &self.module.mvid {
            lines.push(format!(".module guid = {{{}}}", mvid));
        }
        
        lines.push(String::new());
        
        // Extern types
        for ext in &self.extern_types {
            lines.push(format!(".class extern {}", ext.full_name()));
        }
        
        lines.push(String::new());
        
        // Types
        for typ in &self.types {
            for line in typ.to_ilasm().lines() {
                lines.push(line.to_string());
            }
            lines.push(String::new());
        }
        
        lines.join("\n")
    }
    
    /// Write ILASM format to file
    pub fn write_il_file(&self, path: &str) -> std::io::Result<()> {
        let content = self.to_ilasm();
        std::fs::write(path, content)
    }
    
    /// Generate standalone executable entry point
    pub fn add_main_method(&mut self, body: CilMethodBody) {
        // Find or create the main type
        let main_type = self.types.iter_mut()
            .find(|t| t.name == "Program" || t.full_name().ends_with(".Program"))
            .or_else(|| {
                let mut t = TypeDef::new("Program");
                t.namespace = Some(self.manifest.name.clone());
                self.types.push(t);
                self.types.last_mut()
            });
        
        if let Some(t) = main_type {
            let mut main_method = MethodDef::new("Main");
            main_method.signature = MethodSignature::new(CilType::Void);
            main_method.is_static = true;
            main_method.is_special_name = true;
            main_method.with_body(body);
            t.add_method(main_method);
        }
    }
}

/// Resource definition
#[derive(Debug, Clone)]
pub struct ResourceDef {
    pub name: String,
    pub file: Option<String>,
    pub data: Option<Vec<u8>>,
    pub attributes: ResourceAttributes,
}

/// Resource attributes
#[derive(Debug, Clone, Default)]
pub enum ResourceAttributes {
    #[default]
    None,
    Public,
    Private,
}

/// Helper function to convert operand to string
fn operand_to_string(op: &CilOperand) -> String {
    match op {
        CilOperand::Int32(v) => v.to_string(),
        CilOperand::Int64(v) => format!("{}L", v),
        CilOperand::Float32(v) => format!("{}F", v),
        CilOperand::Float64(v) => format!("{}R", v),
        CilOperand::String(s) => format!("\"{}\"", s),
        CilOperand::Type(t) => t.to_ilasm(),
        CilOperand::Method(m) => m.full_name.clone(),
        CilOperand::Field(f) => format!("{}::{}", f.owner_type, f.field_name),
        CilOperand::Label(l) => l.clone(),
    }
}

/// Type reference helper
impl TypeRef {
    fn full_name(&self) -> String {
        let base = if let Some(enclosing) = &self.enclosing_type {
            format!("{}/", enclosing.full_name())
        } else {
            String::new()
        };
        
        if self.namespace.is_empty() {
            format!("{}{}", base, self.name)
        } else {
            format!("{}[{}]{}", base, self.namespace, self.name)
        }
    }
}

/// Helper to create common .NET type references
pub mod net_types {
    use super::*;
    
    pub fn system_object() -> CilType {
        CilType::Custom("System.Object".to_string())
    }
    
    pub fn system_string() -> CilType {
        CilType::Custom("System.String".to_string())
    }
    
    pub fn system_int32() -> CilType {
        CilType::I4
    }
    
    pub fn system_int64() -> CilType {
        CilType::I8
    }
    
    pub fn system_boolean() -> CilType {
        CilType::Bool
    }
    
    pub fn system_void() -> CilType {
        CilType::Void
    }
    
    pub fn system_array(element_type: CilType) -> CilType {
        CilType::Array(Box::new(element_type))
    }
    
    pub fn console_write_line() -> MethodRef {
        MethodRef::new("System.Console", "WriteLine", 
            vec![CilType::String], CilType::Void)
    }
    
    pub fn object_ctor() -> MethodRef {
        MethodRef::new("System.Object", ".ctor", vec![], CilType::Void)
    }
}

/// Build configuration
#[derive(Debug, Clone)]
pub struct BuildConfig {
    pub output_path: String,
    pub output_format: OutputFormat,
    pub optimize: bool,
    pub debug_info: bool,
    pub include_runtime: bool,
}

impl Default for BuildConfig {
    fn default() -> Self {
        BuildConfig {
            output_path: "output.dll".to_string(),
            output_format: OutputFormat::Dll,
            optimize: true,
            debug_info: false,
            include_runtime: false,
        }
    }
}

impl BuildConfig {
    pub fn new(output: &str) -> Self {
        let format = if output.ends_with(".exe") {
            OutputFormat::Exe
        } else {
            OutputFormat::Dll
        };
        
        BuildConfig {
            output_path: output.to_string(),
            output_format: format,
            ..Default::default()
        }
    }
    
    pub fn with_format(mut self, format: OutputFormat) -> Self {
        self.output_format = format;
        self
    }
    
    pub fn with_optimization(mut self, enabled: bool) -> Self {
        self.optimize = enabled;
        self
    }
    
    pub fn with_debug_info(mut self, enabled: bool) -> Self {
        self.debug_info = enabled;
        self
    }
}

/// Output format
#[derive(Debug, Clone, Default)]
pub enum OutputFormat {
    #[default]
    Dll,
    Exe,
    NetModule,
    Obj,
}

impl OutputFormat {
    pub fn extension(&self) -> &str {
        match self {
            OutputFormat::Dll => "dll",
            OutputFormat::Exe => "exe",
            OutputFormat::NetModule => "netmodule",
            OutputFormat::Obj => "obj",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_assembly_builder() {
        let mut assembly = AssemblyBuilder::new("TestAssembly");
        
        let mut type_def = TypeDef::new("TestClass");
        type_def.namespace = Some("Test".to_string());
        
        let mut method = MethodDef::new("TestMethod");
        method.signature = MethodSignature::new(CilType::I4);
        method.is_static = true;
        
        let mut body = CilMethodBody::new();
        body.add_instruction(CilOpcode::Ldc_I4(42));
        body.add_instruction(CilOpcode::Ret);
        method.body = Some(body);
        
        type_def.add_method(method);
        assembly.add_type(type_def);
        
        let il = assembly.to_ilasm();
        assert!(il.contains(".assembly TestAssembly"));
        assert!(il.contains(".class Test.TestClass"));
        assert!(il.contains("method static"));
    }
    
    #[test]
    fn test_method_signature() {
        let sig = MethodSignature::new(CilType::I4)
            .with_params(vec![
                ("x".to_string(), CilType::I4),
                ("y".to_string(), CilType::I4),
            ]);
        
        assert_eq!(sig.return_type, CilType::I4);
        assert_eq!(sig.params.len(), 2);
    }
    
    #[test]
    fn test_type_mapping() {
        use crate::backend::ast_nodes::WCType;
        
        assert_eq!(CilType::from_wctype(&WCType::Int), CilType::I4);
        assert_eq!(CilType::from_wctype(&WCType::Float), CilType::R8);
        assert_eq!(CilType::from_wctype(&WCType::Bool), CilType::Boolean);
        assert_eq!(CilType::from_wctype(&WCType::String), CilType::String);
        assert_eq!(CilType::from_wctype(&WCType::Void), CilType::Void);
    }
}
