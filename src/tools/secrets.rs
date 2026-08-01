//! Centralized secret provider for WClang.
//!
//! Reads values from process environment, optionally pre-populated by
//! [`dotenvy`](https://crates.io/crates/dotenvy) at startup.
//!
//! All callers that need an API key MUST go through this module so that
//! we never store plaintext keys in source code.

use std::env;

/// Errors produced by [`Secrets`].
#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error("Missing required environment variable `{0}`. Check your `.env` file.")]
    Missing(&'static str),
    #[error("Failed to load `.env` file: {0}")]
    DotEnv(String),
}

/// Loader for environment-derived secrets.
///
/// `Secrets::load()` performs a single `dotenvy::dotenv()` call (idempotent)
/// and then provides typed accessors for the variables we know about.
pub struct Secrets;

impl Secrets {
    /// Initialize the environment from the nearest `.env` file.
    ///
    /// Safe to call multiple times. Returns `Ok(())` if no `.env` file is
    /// present — that simply means secrets must come from the OS env.
    pub fn load() -> Result<(), SecretError> {
        match dotenvy::dotenv() {
            Ok(_) => Ok(()),
            Err(e) => {
                let msg = e.to_string();
                let missing = msg.contains("No such file")
                    || msg.contains("not found")
                    || msg.contains("The system cannot find the file specified");
                if missing {
                    Ok(())
                } else {
                    Err(SecretError::DotEnv(msg))
                }
            }
        }
    }

    /// Required Groq API key (used by `wclang ask` and `wclang fix --ai`).
    pub fn groq_api_key() -> Result<String, SecretError> {
        read_required("GROQ_API_KEY")
    }

    /// Groq model, defaults to `llama-3.3-70b-versatile`.
    pub fn groq_model() -> String {
        env::var("GROQ_MODEL").unwrap_or_else(|_| "llama-3.3-70b-versatile".to_string())
    }

    /// Groq base URL, defaults to the public Groq OpenAI-compatible endpoint.
    pub fn groq_base_url() -> String {
        let raw = env::var("GROQ_BASE_URL")
            .unwrap_or_else(|_| "https://api.groq.com/openai/v1".to_string());
        let trimmed = raw.trim_end_matches('/');
        if trimmed.ends_with("/chat/completions") {
            trimmed.to_string()
        } else {
            format!("{}/chat/completions", trimmed)
        }
    }

    /// Optional: explicit override of the cache directory.
    pub fn cache_dir() -> Option<String> {
        env::var("WCLANG_CACHE_DIR").ok()
    }
}

fn read_required(key: &'static str) -> Result<String, SecretError> {
    env::var(key).map_err(|_| SecretError::Missing(key))
}
