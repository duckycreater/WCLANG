mod runtime;
use std::collections::HashMap;
use ndarray;

fn fails_sometimes(bad: bool) -> Result<i64, Box<dyn std::error::Error>> {
    if bad {
    return Err("Error occurred".to_string().into());
    }

    return Ok(100);
}

fn main() -> () {
    let result = (|| -> Result<_, Box<dyn std::error::Error>> {
    fails_sometimes(true)?;

    Ok(())
    })().unwrap_or_else(|e| {
    0;

    Default::default()
    });
}
