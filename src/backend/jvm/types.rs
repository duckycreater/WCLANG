//! Type mapping between WClang types and JVM types.
//!
//! This module provides functions to convert WClang types to their JVM equivalents,
//! supporting primitive types, reference types, arrays, and objects.

/// JVM type descriptors
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JvmType {
    /// JVM int (32-bit signed integer)
    Int,
    /// JVM long (64-bit signed integer)
    Long,
    /// JVM float (32-bit floating point)
    Float,
    /// JVM double (64-bit floating point)
    Double,
    /// JVM boolean
    Boolean,
    /// JVM byte (8-bit signed integer)
    Byte,
    /// JVM char (16-bit unsigned integer)
    Char,
    /// JVM short (16-bit signed integer)
    Short,
    /// JVM void
    Void,
    /// JVM reference type (objects, arrays)
    Reference(String),
}

impl JvmType {
    /// Get the JVM type descriptor string
    pub fn descriptor(&self) -> String {
        match self {
            JvmType::Int => "I".to_string(),
            JvmType::Long => "J".to_string(),
            JvmType::Float => "F".to_string(),
            JvmType::Double => "D".to_string(),
            JvmType::Boolean => "Z".to_string(),
            JvmType::Byte => "B".to_string(),
            JvmType::Char => "C".to_string(),
            JvmType::Short => "S".to_string(),
            JvmType::Void => "V".to_string(),
            JvmType::Reference(name) => format!("L{};", name),
        }
    }

    /// Get the stack size required for this type
    pub fn stack_size(&self) -> u8 {
        match self {
            JvmType::Long | JvmType::Double => 2,
            _ => 1,
        }
    }

    /// Check if this is a primitive type
    pub fn is_primitive(&self) -> bool {
        matches!(
            self,
            JvmType::Int
                | JvmType::Long
                | JvmType::Float
                | JvmType::Double
                | JvmType::Boolean
                | JvmType::Byte
                | JvmType::Char
                | JvmType::Short
        )
    }

    /// Check if this is an integral type
    pub fn is_integral(&self) -> bool {
        matches!(
            self,
            JvmType::Int | JvmType::Long | JvmType::Boolean | JvmType::Byte | JvmType::Char | JvmType::Short
        )
    }

    /// Check if this is a floating point type
    pub fn is_floating(&self) -> bool {
        matches!(self, JvmType::Float | JvmType::Double)
    }
}

/// Convert WClang type name to JVM type
pub fn wclang_to_jvm(wclang_type: &str) -> String {
    match wclang_type {
        // Integer types
        "i8" => "B".to_string(),
        "i16" => "S".to_string(),
        "i32" | "int" | "Int" | "Integer" => "I".to_string(),
        "i64" | "long" | "Long" => "J".to_string(),
        "isize" => "J".to_string(),

        // Unsigned integer types
        "u8" => "B".to_string(),
        "u16" => "C".to_string(),
        "u32" => "I".to_string(),
        "u64" => "J".to_string(),
        "usize" => "J".to_string(),

        // Floating point types
        "f32" | "float" | "Float" => "F".to_string(),
        "f64" | "double" | "Double" => "D".to_string(),

        // Boolean type
        "bool" | "Bool" | "boolean" | "Boolean" => "Z".to_string(),

        // Character type
        "char" | "Char" | "character" => "C".to_string(),

        // String type - maps to java.lang.String
        "String" | "string" | "str" | "Str" => "Ljava/lang/String;".to_string(),

        // Array types
        t if t.ends_with("[]") => {
            let inner = &t[..t.len() - 2];
            format!("[{}", wclang_to_jvm(inner))
        }
        t if t.contains('[') => {
            // Handle multi-dimensional arrays
            let dims = t.matches('[').count();
            let base = t.replace(['[', ']'], "");
            format!("{}{}", "[".repeat(dims), wclang_to_jvm(&base))
        }

        // Optional types
        t if t.ends_with('?') => {
            // Optional types are reference types (boxed)
            let inner = &t[..t.len() - 1];
            wclang_to_jvm(inner)
        }

        // Void type
        "void" | "Void" | "()" => "V".to_string(),

        // Objects - use fully qualified name with slashes
        _ => {
            let class_name = wclang_to_jvm_class_name(wclang_type);
            format!("L{};", class_name)
        }
    }
}

/// Convert WClang type to JVM class name (with slashes)
pub fn wclang_to_jvm_class_name(wclang_type: &str) -> String {
    // Handle generic types like Option<i32>
    let base_type = if let Some(idx) = wclang_type.find('<') {
        &wclang_type[..idx]
    } else {
        wclang_type
    };

    match base_type {
        // Built-in types
        "i32" | "int" | "Int" => "java/lang/Integer".to_string(),
        "i64" | "long" | "Long" => "java/lang/Long".to_string(),
        "f32" | "float" | "Float" => "java/lang/Float".to_string(),
        "f64" | "double" | "Double" => "java/lang/Double".to_string(),
        "bool" | "Bool" => "java/lang/Boolean".to_string(),
        "char" | "Char" => "java/lang/Character".to_string(),
        "String" | "string" | "str" => "java/lang/String".to_string(),

        // Collection types
        "Vec" | "Array" | "List" => "java/util/ArrayList".to_string(),
        "HashMap" | "Map" => "java/util/HashMap".to_string(),
        "HashSet" | "Set" => "java/util/HashSet".to_string(),
        "Stack" => "java/util/Stack".to_string(),
        "Queue" => "java/util/LinkedList".to_string(),
        "Deque" => "java/util/ArrayDeque".to_string(),

        // Optional/Result types
        "Option" => "java/util/Optional".to_string(),
        "Result" => "java/util/Optional".to_string(),

        // IO types
        "File" => "java/io/File".to_string(),
        "Reader" => "java/io/Reader".to_string(),
        "Writer" => "java/io/Writer".to_string(),
        "InputStream" => "java/io/InputStream".to_string(),
        "OutputStream" => "java/io/OutputStream".to_string(),

        // WClang-specific types
        "Tensor" | "tensor" => "ml/Tensor".to_string(),
        "DataFrame" | "dataframe" => "data/DataFrame".to_string(),

        // Default: use WClang type name as-is, converting dots to slashes
        _ => base_type.replace('.', "/"),
    }
}

/// Parse JVM type descriptor to JvmType
pub fn jvm_to_wclang(descriptor: &str) -> JvmType {
    match descriptor.chars().next().unwrap_or('V') {
        'I' => JvmType::Int,
        'J' => JvmType::Long,
        'F' => JvmType::Float,
        'D' => JvmType::Double,
        'Z' => JvmType::Boolean,
        'B' => JvmType::Byte,
        'C' => JvmType::Char,
        'S' => JvmType::Short,
        'V' => JvmType::Void,
        'L' => {
            let class_name = descriptor.trim_start_matches('L').trim_end_matches(';');
            JvmType::Reference(class_name.to_string())
        }
        '[' => JvmType::Reference(descriptor.to_string()),
        _ => JvmType::Reference(descriptor.to_string()),
    }
}

/// Get the WClang equivalent for a JVM type
pub fn jvm_to_wclang_str(descriptor: &str) -> String {
    match descriptor.chars().next().unwrap_or('V') {
        'I' => "i32".to_string(),
        'J' => "i64".to_string(),
        'F' => "f32".to_string(),
        'D' => "f64".to_string(),
        'Z' => "bool".to_string(),
        'B' => "i8".to_string(),
        'C' => "char".to_string(),
        'S' => "i16".to_string(),
        'V' => "void".to_string(),
        'L' => {
            let class_name = descriptor.trim_start_matches('L').trim_end_matches(';');
            jvm_class_to_wclang(class_name)
        }
        '[' => format!("{}[]", jvm_to_wclang_str(&descriptor[1..])),
        _ => descriptor.to_string(),
    }
}

/// Convert JVM class name to WClang type
pub fn jvm_class_to_wclang(class_name: &str) -> String {
    match class_name {
        "java/lang/Integer" => "i32".to_string(),
        "java/lang/Long" => "i64".to_string(),
        "java/lang/Float" => "f32".to_string(),
        "java/lang/Double" => "f64".to_string(),
        "java/lang/Boolean" => "bool".to_string(),
        "java/lang/Character" => "char".to_string(),
        "java/lang/String" => "String".to_string(),
        "java/util/ArrayList" => "Vec".to_string(),
        "java/util/HashMap" => "HashMap".to_string(),
        "java/util/HashSet" => "HashSet".to_string(),
        "java/util/Optional" => "Option".to_string(),
        "java/io/File" => "File".to_string(),
        _ => {
            let parts: Vec<&str> = class_name.split('/').collect();
            parts.last().unwrap_or(&class_name).to_string()
        }
    }
}

/// Parse a method descriptor into parameter and return types
pub fn parse_method_descriptor(descriptor: &str) -> (Vec<JvmType>, JvmType) {
    let descriptor = descriptor.trim_start_matches('(').trim_end_matches(')');
    
    let mut params = Vec::new();
    let mut remaining = descriptor;
    
    while !remaining.is_empty() {
        let (t, rest) = parse_single_type(remaining);
        params.push(t);
        remaining = rest;
    }
    
    let return_type = if remaining.is_empty() {
        JvmType::Void
    } else {
        jvm_to_wclang(remaining)
    };
    
    (params, return_type)
}

fn parse_single_type(s: &str) -> (JvmType, &str) {
    match s.chars().next().unwrap_or('V') {
        'I' => (JvmType::Int, &s[1..]),
        'J' => (JvmType::Long, &s[1..]),
        'F' => (JvmType::Float, &s[1..]),
        'D' => (JvmType::Double, &s[1..]),
        'Z' => (JvmType::Boolean, &s[1..]),
        'B' => (JvmType::Byte, &s[1..]),
        'C' => (JvmType::Char, &s[1..]),
        'S' => (JvmType::Short, &s[1..]),
        'V' => (JvmType::Void, &s[1..]),
        'L' => {
            if let Some(end) = s.find(';') {
                (JvmType::Reference(s[1..end].to_string()), &s[end + 1..])
            } else {
                (JvmType::Reference(s[1..].to_string()), "")
            }
        }
        '[' => {
            let (t, rest) = parse_single_type(&s[1..]);
            (JvmType::Reference(format!("[{}", t.descriptor())), rest)
        }
        _ => (JvmType::Void, ""),
    }
}

/// Build a method descriptor from WClang types
pub fn build_method_descriptor(param_types: &[&str], return_type: &str) -> String {
    let params: String = param_types.iter()
        .map(|t| wclang_to_jvm(t))
        .collect();
    format!("({}){}", params, wclang_to_jvm(return_type))
}

/// Check if two types are assignment compatible
pub fn is_assignable(from: &str, to: &str) -> bool {
    let from_jvm = wclang_to_jvm(from);
    let to_jvm = wclang_to_jvm(to);
    
    // Same type
    if from_jvm == to_jvm {
        return true;
    }
    
    // Primitive widening conversions
    let widening_pairs = [
        ("B", "I"), ("B", "J"), ("B", "F"), ("B", "D"),
        ("S", "I"), ("S", "J"), ("S", "F"), ("S", "D"),
        ("C", "I"), ("C", "J"), ("C", "F"), ("C", "D"),
        ("I", "J"), ("I", "F"), ("I", "D"),
        ("J", "F"), ("J", "D"),
        ("F", "D"),
    ];
    
    for (from, to) in widening_pairs {
        if from_jvm == from && to_jvm == to {
            return true;
        }
    }
    
    // Boxing conversions
    let boxing_pairs = [
        ("I", "Ljava/lang/Integer;"),
        ("J", "Ljava/lang/Long;"),
        ("F", "Ljava/lang/Float;"),
        ("D", "Ljava/lang/Double;"),
        ("Z", "Ljava/lang/Boolean;"),
        ("C", "Ljava/lang/Character;"),
        ("B", "Ljava/lang/Byte;"),
        ("S", "Ljava/lang/Short;"),
    ];
    
    for (prim, boxed) in boxing_pairs {
        if from_jvm == prim && to_jvm == boxed {
            return true;
        }
    }
    
    // Object reference conversions
    if to_jvm.starts_with("Ljava/lang/Object;") {
        return true;
    }
    
    false
}

/// Get the internal form of a class name (slashes instead of dots)
pub fn internal_name(class_name: &str) -> String {
    class_name.replace('.', "/")
}

/// Get the fully qualified name from an internal name
pub fn external_name(internal: &str) -> String {
    internal.replace('/', ".")
}

/// Get the array type code for newarray instruction
pub fn array_type_code(element_type: &str) -> Option<u8> {
    match element_type {
        "Z" => Some(4),   // T_BOOLEAN
        "C" => Some(5),   // T_CHAR
        "F" => Some(6),   // T_FLOAT
        "D" => Some(7),   // T_DOUBLE
        "B" => Some(8),   // T_BYTE
        "S" => Some(9),   // T_SHORT
        "I" => Some(10),  // T_INT
        "J" => Some(11),  // T_LONG
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_primitive_types() {
        assert_eq!(wclang_to_jvm("i32"), "I");
        assert_eq!(wclang_to_jvm("f64"), "D");
        assert_eq!(wclang_to_jvm("bool"), "Z");
        assert_eq!(wclang_to_jvm("String"), "Ljava/lang/String;");
    }

    #[test]
    fn test_array_types() {
        assert_eq!(wclang_to_jvm("i32[]"), "[I");
        assert_eq!(wclang_to_jvm("String[]"), "[Ljava/lang/String;");
        assert_eq!(wclang_to_jvm("i32[][]"), "[[I");
    }

    #[test]
    fn test_optional_types() {
        assert_eq!(wclang_to_jvm("i32?"), "I");
        assert_eq!(wclang_to_jvm("String?"), "Ljava/lang/String;");
    }

    #[test]
    fn test_method_descriptor() {
        assert_eq!(build_method_descriptor(&["i32", "String"], "bool"), "(ILjava/lang/String;)Z");
        assert_eq!(build_method_descriptor(&[], "void"), "()V");
        assert_eq!(build_method_descriptor(&["f64[]"], "String"), "([DLjava/lang/String;)Ljava/lang/String;");
    }

    #[test]
    fn test_jvm_to_wclang() {
        assert_eq!(jvm_to_wclang_str("I"), "i32");
        assert_eq!(jvm_to_wclang_str("D"), "f64");
        assert_eq!(jvm_to_wclang_str("Z"), "bool");
        assert_eq!(jvm_to_wclang_str("[I"), "i32[]");
    }

    #[test]
    fn test_assignment_compatibility() {
        assert!(is_assignable("i32", "i32"));
        assert!(is_assignable("i32", "f64"));
        assert!(is_assignable("bool", "Ljava/lang/Boolean;"));
    }
}
