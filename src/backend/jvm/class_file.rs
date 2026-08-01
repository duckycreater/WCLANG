//! JVM Class File Format Encoder
//!
//! This module implements the encoding of JVM class files according to the
//! Java Virtual Machine Specification. Class files are the binary format
//! used by the JVM for storing compiled Java bytecode.
//!
//! # Class File Structure
//!
//! ```text
//! ClassFile {
//!     u4              magic;                 // 0xCAFEBABE
//!     u2              minor_version;
//!     u2              major_version;
//!     u2              constant_pool_count;
//!     cp_info         constant_pool[constant_pool_count-1];
//!     u2              access_flags;
//!     u2              this_class;
//!     u2              super_class;
//!     u2              interfaces_count;
//!     u2              interfaces[interfaces_count];
//!     u2              fields_count;
//!     field_info      fields[fields_count];
//!     u2              methods_count;
//!     method_info     methods[methods_count];
//!     u2              attributes_count;
//!     attribute_info  attributes[attributes_count];
//! }
//! ```

use std::io::{Result, Write};

use super::{ClassFile, ConstantPoolEntry, FieldInfo, MethodInfo};

/// Magic number for JVM class files
pub const MAGIC_NUMBER: u32 = 0xCAFEBABE;

/// Minimum supported major version (Java 1.0)
pub const MIN_MAJOR_VERSION: u16 = 45;

/// Maximum supported major version (Java 8+)
pub const MAX_MAJOR_VERSION: u16 = 52;

/// Java 8 version
pub const JAVA_8_MAJOR: u16 = 52;

/// Java 7 version
pub const JAVA_7_MAJOR: u16 = 51;

/// Java 6 version
pub const JAVA_6_MAJOR: u16 = 50;

/// Access flag constants
pub mod access_flags {
    /// Class is public
    pub const ACC_PUBLIC: u16 = 0x0001;
    /// Class is final
    pub const ACC_FINAL: u16 = 0x0010;
    /// Class uses ACC_SUPER (required forinvokevirtual)
    pub const ACC_SUPER: u16 = 0x0020;
    /// Class is an interface
    pub const ACC_INTERFACE: u16 = 0x0200;
    /// Class is abstract
    pub const ACC_ABSTRACT: u16 = 0x0400;
    /// Class is synthetic
    pub const ACC_SYNTHETIC: u16 = 0x1000;
    /// Class is an annotation
    pub const ACC_ANNOTATION: u16 = 0x2000;
    /// Class is an enum
    pub const ACC_ENUM: u16 = 0x4000;
}

/// Field access flag constants
pub mod field_access_flags {
    pub const ACC_PUBLIC: u16 = 0x0001;
    pub const ACC_PRIVATE: u16 = 0x0002;
    pub const ACC_PROTECTED: u16 = 0x0004;
    pub const ACC_STATIC: u16 = 0x0008;
    pub const ACC_FINAL: u16 = 0x0010;
    pub const ACC_VOLATILE: u16 = 0x0040;
    pub const ACC_TRANSIENT: u16 = 0x0080;
    pub const ACC_SYNTHETIC: u16 = 0x1000;
    pub const ACC_ENUM: u16 = 0x4000;
}

/// Method access flag constants
pub mod method_access_flags {
    pub const ACC_PUBLIC: u16 = 0x0001;
    pub const ACC_PRIVATE: u16 = 0x0002;
    pub const ACC_PROTECTED: u16 = 0x0004;
    pub const ACC_STATIC: u16 = 0x0008;
    pub const ACC_FINAL: u16 = 0x0010;
    pub const ACC_SYNCHRONIZED: u16 = 0x0020;
    pub const ACC_BRIDGE: u16 = 0x0040;
    pub const ACC_VARARGS: u16 = 0x0080;
    pub const ACC_NATIVE: u16 = 0x0100;
    pub const ACC_ABSTRACT: u16 = 0x0400;
    pub const ACC_STRICT: u16 = 0x0800;
    pub const ACC_SYNTHETIC: u16 = 0x1000;
}

/// Constant pool tag values
pub mod constant_tags {
    pub const CONSTANT_UTF8: u8 = 1;
    pub const CONSTANT_INTEGER: u8 = 3;
    pub const CONSTANT_FLOAT: u8 = 4;
    pub const CONSTANT_LONG: u8 = 5;
    pub const CONSTANT_DOUBLE: u8 = 6;
    pub const CONSTANT_CLASS: u8 = 7;
    pub const CONSTANT_STRING: u8 = 8;
    pub const CONSTANT_FIELDREF: u8 = 9;
    pub const CONSTANT_METHODREF: u8 = 10;
    pub const CONSTANT_INTERFACEMETHODREF: u8 = 11;
    pub const CONSTANT_NAMEANDTYPE: u8 = 12;
    pub const CONSTANT_METHODHANDLE: u8 = 15;
    pub const CONSTANT_METHODTYPE: u8 = 16;
    pub const CONSTANT_INVOKEDYNAMIC: u8 = 18;
}

/// Attribute names
pub mod attribute_names {
    pub const CODE: &str = "Code";
    pub const CONSTANT_VALUE: &str = "ConstantValue";
    pub const DEPRECATED: &str = "Deprecated";
    pub const EXCEPTIONS: &str = "Exceptions";
    pub const INNER_CLASSES: &str = "InnerClasses";
    pub const LINE_NUMBER_TABLE: &str = "LineNumberTable";
    pub const LOCAL_VARIABLE_TABLE: &str = "LocalVariableTable";
    pub const SOURCE_FILE: &str = "SourceFile";
    pub const SYNTHETIC: &str = "Synthetic";
    pub const STACK_MAP_TABLE: &str = "StackMapTable";
    pub const SIGNATURE: &str = "Signature";
    pub const RUNTIME_VISIBLE_ANNOTATIONS: &str = "RuntimeVisibleAnnotations";
    pub const RUNTIME_INVISIBLE_ANNOTATIONS: &str = "RuntimeInvisibleAnnotations";
}

/// Write a complete class file to the given writer
pub fn write_class_file<W: Write>(writer: &mut W, class_file: &ClassFile) -> Result<()> {
    // Magic number
    writer.write_all(&MAGIC_NUMBER.to_be_bytes())?;

    // Version
    writer.write_all(&class_file.minor_version.to_be_bytes())?;
    writer.write_all(&class_file.major_version.to_be_bytes())?;

    // Constant pool count (includes index 0)
    let cp_count = (class_file.constant_pool.len() + 1) as u16;
    writer.write_all(&cp_count.to_be_bytes())?;

    // Write constant pool entries (1-indexed, skipping index 0)
    for entry in &class_file.constant_pool {
        write_constant_pool_entry(writer, entry)?;
    }

    // Access flags
    writer.write_all(&class_file.access_flags.to_be_bytes())?;

    // This class
    writer.write_all(&class_file.this_class.to_be_bytes())?;

    // Super class (0 if none)
    writer.write_all(&class_file.super_class.to_be_bytes())?;

    // Interfaces
    let interfaces_count = class_file.interfaces.len() as u16;
    writer.write_all(&interfaces_count.to_be_bytes())?;
    for interface in &class_file.interfaces {
        writer.write_all(&interface.to_be_bytes())?;
    }

    // Fields
    let fields_count = class_file.fields.len() as u16;
    writer.write_all(&fields_count.to_be_bytes())?;
    for field in &class_file.fields {
        write_field_info(writer, field)?;
    }

    // Methods
    let methods_count = class_file.methods.len() as u16;
    writer.write_all(&methods_count.to_be_bytes())?;
    for method in &class_file.methods {
        write_method_info(writer, method)?;
    }

    // Attributes
    let attributes_count: u16 = 0;
    writer.write_all(&attributes_count.to_be_bytes())?;

    Ok(())
}

/// Write a constant pool entry
fn write_constant_pool_entry<W: Write>(writer: &mut W, entry: &ConstantPoolEntry) -> Result<()> {
    match entry {
        ConstantPoolEntry::Utf8(s) => {
            writer.write_all(&[constant_tags::CONSTANT_UTF8])?;
            let bytes = s.as_bytes();
            writer.write_all(&(bytes.len() as u16).to_be_bytes())?;
            writer.write_all(bytes)?;
        }
        ConstantPoolEntry::Integer(n) => {
            writer.write_all(&[constant_tags::CONSTANT_INTEGER])?;
            writer.write_all(&n.to_be_bytes())?;
        }
        ConstantPoolEntry::Float(f) => {
            writer.write_all(&[constant_tags::CONSTANT_FLOAT])?;
            writer.write_all(&f.to_bits().to_be_bytes())?;
        }
        ConstantPoolEntry::Long(n) => {
            writer.write_all(&[constant_tags::CONSTANT_LONG])?;
            writer.write_all(&n.to_be_bytes())?;
        }
        ConstantPoolEntry::Double(d) => {
            writer.write_all(&[constant_tags::CONSTANT_DOUBLE])?;
            writer.write_all(&d.to_bits().to_be_bytes())?;
        }
        ConstantPoolEntry::Class { name_index } => {
            writer.write_all(&[constant_tags::CONSTANT_CLASS])?;
            writer.write_all(&name_index.to_be_bytes())?;
        }
        ConstantPoolEntry::String { string_index } => {
            writer.write_all(&[constant_tags::CONSTANT_STRING])?;
            writer.write_all(&string_index.to_be_bytes())?;
        }
        ConstantPoolEntry::Fieldref { class_index, name_and_type_index } => {
            writer.write_all(&[constant_tags::CONSTANT_FIELDREF])?;
            writer.write_all(&class_index.to_be_bytes())?;
            writer.write_all(&name_and_type_index.to_be_bytes())?;
        }
        ConstantPoolEntry::Methodref { class_index, name_and_type_index } => {
            writer.write_all(&[constant_tags::CONSTANT_METHODREF])?;
            writer.write_all(&class_index.to_be_bytes())?;
            writer.write_all(&name_and_type_index.to_be_bytes())?;
        }
        ConstantPoolEntry::InterfaceMethodref { class_index, name_and_type_index } => {
            writer.write_all(&[constant_tags::CONSTANT_INTERFACEMETHODREF])?;
            writer.write_all(&class_index.to_be_bytes())?;
            writer.write_all(&name_and_type_index.to_be_bytes())?;
        }
        ConstantPoolEntry::NameAndType { name_index, descriptor_index } => {
            writer.write_all(&[constant_tags::CONSTANT_NAMEANDTYPE])?;
            writer.write_all(&name_index.to_be_bytes())?;
            writer.write_all(&descriptor_index.to_be_bytes())?;
        }
        ConstantPoolEntry::MethodHandle { reference_kind, reference_index } => {
            writer.write_all(&[constant_tags::CONSTANT_METHODHANDLE])?;
            writer.write_all(&[*reference_kind])?;
            writer.write_all(&reference_index.to_be_bytes())?;
        }
        ConstantPoolEntry::MethodType { descriptor_index } => {
            writer.write_all(&[constant_tags::CONSTANT_METHODTYPE])?;
            writer.write_all(&descriptor_index.to_be_bytes())?;
        }
        ConstantPoolEntry::InvokeDynamic { bootstrap_method_attr_index, name_and_type_index } => {
            writer.write_all(&[constant_tags::CONSTANT_INVOKEDYNAMIC])?;
            writer.write_all(&bootstrap_method_attr_index.to_be_bytes())?;
            writer.write_all(&name_and_type_index.to_be_bytes())?;
        }
    }
    Ok(())
}

/// Write field info structure
fn write_field_info<W: Write>(writer: &mut W, field: &FieldInfo) -> Result<()> {
    // Access flags
    writer.write_all(&field.access_flags.to_be_bytes())?;
    
    // Name index (placeholder - would need constant pool lookup)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Descriptor index (placeholder)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Attributes count
    writer.write_all(&0u16.to_be_bytes())?;

    Ok(())
}

/// Write method info structure
fn write_method_info<W: Write>(writer: &mut W, method: &MethodInfo) -> Result<()> {
    // Access flags
    writer.write_all(&method.access_flags.to_be_bytes())?;
    
    // Name index (placeholder)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Descriptor index (placeholder)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Attributes count
    let attributes_count: u16 = if method.code.is_empty() { 0 } else { 1 };
    writer.write_all(&attributes_count.to_be_bytes())?;

    // Write Code attribute if method has code
    if !method.code.is_empty() {
        write_code_attribute(writer, method)?;
    }

    Ok(())
}

/// Write Code attribute
fn write_code_attribute<W: Write>(writer: &mut W, method: &MethodInfo) -> Result<()> {
    // Attribute name index (placeholder)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Attribute length (calculated)
    let code_length = method.code.len() as u32;
    let line_number_table_length = method.line_numbers.len() * 4 + 2; // 2 bytes for count
    let attribute_length = 8 + code_length as u32 + line_number_table_length as u32;
    writer.write_all(&attribute_length.to_be_bytes())?;
    
    // Max stack
    writer.write_all(&method.max_stack.to_be_bytes())?;
    
    // Max locals
    writer.write_all(&method.max_locals.to_be_bytes())?;
    
    // Code length
    writer.write_all(&(method.code.len() as u32).to_be_bytes())?;
    
    // Code
    writer.write_all(&method.code)?;
    
    // Exception table length (0)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Attributes count (LineNumberTable)
    let line_attr_count: u16 = 1;
    writer.write_all(&line_attr_count.to_be_bytes())?;
    
    // LineNumberTable attribute
    write_line_number_table(writer, &method.line_numbers)?;

    Ok(())
}

/// Write LineNumberTable attribute
fn write_line_number_table<W: Write>(writer: &mut W, line_numbers: &[(u16, u16)]) -> Result<()> {
    // Attribute name index (placeholder)
    writer.write_all(&0u16.to_be_bytes())?;
    
    // Attribute length
    let attr_length = 2 + line_numbers.len() * 4;
    writer.write_all(&(attr_length as u32).to_be_bytes())?;
    
    // Line number table length
    writer.write_all(&(line_numbers.len() as u16).to_be_bytes())?;
    
    // Line number entries
    for (start_pc, line_number) in line_numbers {
        writer.write_all(&start_pc.to_be_bytes())?;
        writer.write_all(&line_number.to_be_bytes())?;
    }

    Ok(())
}

/// Read a class file (for verification/testing)
pub fn read_class_file<W: std::io::Read>(reader: &mut W) -> Result<ClassFile> {
    use std::io;

    // Magic number
    let mut magic_bytes = [0u8; 4];
    reader.read_exact(&mut magic_bytes)?;
    let magic = u32::from_be_bytes(magic_bytes);
    if magic != MAGIC_NUMBER {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Invalid magic number: {:08x}", magic),
        ));
    }

    // Version
    let mut minor_bytes = [0u8; 2];
    reader.read_exact(&mut minor_bytes)?;
    let minor_version = u16::from_be_bytes(minor_bytes);

    let mut major_bytes = [0u8; 2];
    reader.read_exact(&mut major_bytes)?;
    let major_version = u16::from_be_bytes(major_bytes);

    // Constant pool count
    let mut cp_count_bytes = [0u8; 2];
    reader.read_exact(&mut cp_count_bytes)?;
    let cp_count = u16::from_be_bytes(cp_count_bytes);

    // Read constant pool (simplified - just skip for now)
    let constant_pool = Vec::new();

    // Access flags
    let mut access_bytes = [0u8; 2];
    reader.read_exact(&mut access_bytes)?;
    let access_flags = u16::from_be_bytes(access_bytes);

    // This class
    let mut this_bytes = [0u8; 2];
    reader.read_exact(&mut this_bytes)?;
    let this_class = u16::from_be_bytes(this_bytes);

    // Super class
    let mut super_bytes = [0u8; 2];
    reader.read_exact(&mut super_bytes)?;
    let super_class = u16::from_be_bytes(super_bytes);

    // Interfaces
    let mut if_count_bytes = [0u8; 2];
    reader.read_exact(&mut if_count_bytes)?;
    let interfaces_count = u16::from_be_bytes(if_count_bytes);
    let mut interfaces = Vec::new();
    for _ in 0..interfaces_count {
        let mut idx_bytes = [0u8; 2];
        reader.read_exact(&mut idx_bytes)?;
        interfaces.push(u16::from_be_bytes(idx_bytes));
    }

    // Fields
    let mut field_count_bytes = [0u8; 2];
    reader.read_exact(&mut field_count_bytes)?;
    let fields_count = u16::from_be_bytes(field_count_bytes);
    let fields = Vec::new(); // Simplified

    // Methods
    let mut method_count_bytes = [0u8; 2];
    reader.read_exact(&mut method_count_bytes)?;
    let methods_count = u16::from_be_bytes(method_count_bytes);
    let methods = Vec::new(); // Simplified

    Ok(ClassFile {
        minor_version,
        major_version,
        constant_pool,
        access_flags,
        this_class,
        super_class,
        interfaces,
        fields,
        methods,
    })
}

/// Verify class file format
pub fn verify_class_file(data: &[u8]) -> bool {
    if data.len() < 10 {
        return false;
    }

    // Check magic number
    let magic = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
    if magic != MAGIC_NUMBER {
        return false;
    }

    // Check version
    let major = u16::from_be_bytes([data[6], data[7]]);
    if major < MIN_MAJOR_VERSION || major > MAX_MAJOR_VERSION {
        return false;
    }

    true
}

/// Get class file version string
pub fn version_string(major: u16, minor: u16) -> String {
    match major {
        45 => "Java 1.1".to_string(),
        46 => "Java 2".to_string(),
        47 => "Java 3".to_string(),
        48 => "Java 4".to_string(),
        49 => "Java 5".to_string(),
        50 => "Java 6".to_string(),
        51 => "Java 7".to_string(),
        52 => "Java 8".to_string(),
        53 => "Java 9".to_string(),
        54 => "Java 10".to_string(),
        55 => "Java 11".to_string(),
        56 => "Java 12".to_string(),
        57 => "Java 13".to_string(),
        58 => "Java 14".to_string(),
        59 => "Java 15".to_string(),
        60 => "Java 16".to_string(),
        61 => "Java 17".to_string(),
        62 => "Java 18".to_string(),
        63 => "Java 19".to_string(),
        64 => "Java 20".to_string(),
        65 => "Java 21".to_string(),
        _ => format!("Java ({}.{})", major - 44, minor),
    }
}

/// Build a class file from source components
pub struct ClassFileBuilder {
    class_file: ClassFile,
}

impl ClassFileBuilder {
    pub fn new(class_name: &str, super_class: Option<&str>) -> Self {
        let mut constant_pool = Vec::new();
        
        // Add class name to constant pool
        let class_name_index = add_utf8_entry(&mut constant_pool, class_name);
        let class_index = constant_pool.len();
        constant_pool.push(ConstantPoolEntry::Class {
            name_index: class_name_index as u16,
        });

        // Add super class
        let super_class_index = super_class
            .map(|s| {
                let utf8_index = add_utf8_entry(&mut constant_pool, s);
                let idx = constant_pool.len();
                constant_pool.push(ConstantPoolEntry::Class {
                    name_index: utf8_index as u16,
                });
                idx as u16
            })
            .unwrap_or(0);

        ClassFileBuilder {
            class_file: ClassFile {
                minor_version: 0,
                major_version: JAVA_8_MAJOR,
                constant_pool,
                access_flags: access_flags::ACC_PUBLIC | access_flags::ACC_SUPER,
                this_class: class_index as u16,
                super_class: super_class_index,
                interfaces: Vec::new(),
                fields: Vec::new(),
                methods: Vec::new(),
            },
        }
    }

    pub fn add_field(&mut self, name: &str, descriptor: &str) {
        let name_index = add_utf8_entry(&mut self.class_file.constant_pool, name);
        let desc_index = add_utf8_entry(&mut self.class_file.constant_pool, descriptor);
        
        self.class_file.fields.push(FieldInfo {
            name: name.to_string(),
            descriptor: descriptor.to_string(),
            access_flags: field_access_flags::ACC_PRIVATE,
            constant_value: None,
        });
    }

    pub fn add_method(&mut self, method: MethodInfo) {
        self.class_file.methods.push(method);
    }

    pub fn add_interface(&mut self, interface_name: &str) {
        let name_index = add_utf8_entry(&mut self.class_file.constant_pool, interface_name);
        let idx = self.class_file.constant_pool.len();
        self.class_file.constant_pool.push(ConstantPoolEntry::Class {
            name_index: name_index as u16,
        });
        self.class_file.interfaces.push(idx as u16);
    }

    pub fn build(self) -> ClassFile {
        self.class_file
    }

    pub fn write<W: Write>(&self, writer: &mut W) -> Result<()> {
        write_class_file(writer, &self.class_file)
    }
}

/// Add a UTF8 entry to the constant pool and return its index
fn add_utf8_entry(pool: &mut Vec<ConstantPoolEntry>, s: &str) -> usize {
    let idx = pool.len() + 1;
    pool.push(ConstantPoolEntry::Utf8(s.to_string()));
    idx
}

/// Calculate the total size of a class file
pub fn calculate_class_file_size(class_file: &ClassFile) -> usize {
    let mut size = 10; // magic + version + constant_pool_count
    size += calculate_constant_pool_size(&class_file.constant_pool);
    size += 2; // access_flags
    size += 2; // this_class
    size += 2; // super_class
    size += 2; // interfaces_count
    size += class_file.interfaces.len() * 2;
    size += 2; // fields_count
    size += class_file.fields.len() * 6; // field_info (simplified)
    size += 2; // methods_count
    size += class_file.methods.len() * 6; // method_info (simplified)
    size += 2; // attributes_count
    size
}

/// Calculate the size of the constant pool
fn calculate_constant_pool_size(pool: &[ConstantPoolEntry]) -> usize {
    let mut size = 0;
    for entry in pool {
        size += 1; // tag
        size += match entry {
            ConstantPoolEntry::Utf8(s) => 2 + s.len(),
            ConstantPoolEntry::Integer(_) | ConstantPoolEntry::Float(_) => 4,
            ConstantPoolEntry::Long(_) | ConstantPoolEntry::Double(_) => 8,
            ConstantPoolEntry::Class { .. } 
            | ConstantPoolEntry::String { .. }
            | ConstantPoolEntry::Fieldref { .. }
            | ConstantPoolEntry::Methodref { .. }
            | ConstantPoolEntry::InterfaceMethodref { .. }
            | ConstantPoolEntry::NameAndType { .. }
            | ConstantPoolEntry::MethodHandle { .. }
            | ConstantPoolEntry::MethodType { .. }
            | ConstantPoolEntry::InvokeDynamic { .. } => 4,
        };
    }
    size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_magic_number() {
        assert_eq!(MAGIC_NUMBER, 0xCAFEBABE);
    }

    #[test]
    fn test_version_string() {
        assert_eq!(version_string(52, 0), "Java 8");
        assert_eq!(version_string(45, 3), "Java 1.1");
    }

    #[test]
    fn test_class_file_builder() {
        let mut builder = ClassFileBuilder::new("TestClass", Some("java/lang/Object"));
        builder.add_field("value", "I");
        
        let class_file = builder.build();
        assert_eq!(class_file.major_version, 52);
        assert_eq!(class_file.this_class, 2);
    }

    #[test]
    fn test_verify_class_file() {
        let mut data = Vec::new();
        data.extend_from_slice(&0xCAFEBABEu32.to_be_bytes());
        data.extend_from_slice(&0u16.to_be_bytes());
        data.extend_from_slice(&52u16.to_be_bytes());
        
        assert!(verify_class_file(&data));
        
        let mut invalid = vec![0, 0, 0, 0];
        assert!(!verify_class_file(&invalid));
    }
}
