// WCLANG Standard Library - File System Module
// Provides filesystem access primitives.

use std::fs;
use std::io::{self, Read, Write};
use std::path::Path;

pub struct File {
    inner: fs::File,
}

impl File {
    pub fn open(path: &str) -> io::Result<Self> {
        let f = fs::File::open(path)?;
        Ok(Self { inner: f })
    }

    pub fn create(path: &str) -> io::Result<Self> {
        let f = fs::File::create(path)?;
        Ok(Self { inner: f })
    }
    
    pub fn read_to_string(&mut self) -> io::Result<String> {
        let mut s = String::new();
        self.inner.read_to_string(&mut s)?;
        Ok(s)
    }
    
    pub fn write_all(&mut self, content: &[u8]) -> io::Result<()> {
        self.inner.write_all(content)
    }
}

// Utility functions (formerly in io.rs)
pub fn read_string(path: &str) -> io::Result<String> {
    fs::read_to_string(path)
}

pub fn write_string(path: &str, content: &str) -> io::Result<()> {
    fs::write(path, content)
}

pub fn exists(path: &str) -> bool {
    Path::new(path).exists()
}
