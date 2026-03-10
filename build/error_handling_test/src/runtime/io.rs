// WCLANG Standard Library - I/O Module
// Zero-copy streams and filesystem abstractions.

use std::io::{self, Write, Read};
use std::fs::File;
use std::path::Path;

pub struct InputStream {
    inner: Box<dyn Read + Send + Sync>,
}

pub struct OutputStream {
    inner: Box<dyn Write + Send + Sync>,
}

impl InputStream {
    pub fn new<R: Read + Send + Sync + 'static>(reader: R) -> Self {
        Self { inner: Box::new(reader) }
    }

    pub fn read_bytes(&mut self, size: usize) -> io::Result<Vec<u8>> {
        let mut buf = vec![0u8; size];
        let n = self.inner.read(&mut buf)?;
        buf.truncate(n);
        Ok(buf)
    }
}

pub fn print(s: &str) {
    println!("{}", s);
}

