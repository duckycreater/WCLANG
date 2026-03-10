use std::process::Command;

pub struct Git;

impl Git {
    pub fn status(cwd: &str) -> Result<String, String> {
        let out = Command::new("git").arg("status").current_dir(cwd).output().map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn commit(cwd: &str, message: &str) -> Result<String, String> {
        let out = Command::new("git").args(["commit", "-m", message]).current_dir(cwd).output().map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }
}
