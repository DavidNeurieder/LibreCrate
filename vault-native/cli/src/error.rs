//! Errors carrying a stable process exit code.

use std::fmt;

/// Exit codes documented for scripts.
pub mod code {
    pub const GENERAL: i32 = 1;
    pub const USAGE: i32 = 2;
    pub const VAULT_NOT_FOUND: i32 = 3;
    pub const AUTH: i32 = 4;
    pub const DOCUMENT_NOT_FOUND: i32 = 5;
}

#[derive(Debug)]
pub struct CliError {
    pub code: i32,
    pub message: String,
}

impl CliError {
    pub fn with_code(code: i32, message: impl Into<String>) -> anyhow::Error {
        anyhow::Error::new(Self {
            code,
            message: message.into(),
        })
    }

    pub fn usage(message: impl Into<String>) -> anyhow::Error {
        Self::with_code(code::USAGE, message)
    }

    pub fn vault_not_found(message: impl Into<String>) -> anyhow::Error {
        Self::with_code(code::VAULT_NOT_FOUND, message)
    }

    pub fn auth(message: impl Into<String>) -> anyhow::Error {
        Self::with_code(code::AUTH, message)
    }

    pub fn document_not_found(message: impl Into<String>) -> anyhow::Error {
        Self::with_code(code::DOCUMENT_NOT_FOUND, message)
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}

/// Map an error chain to its documented exit code (default: 1).
pub fn exit_code(error: &anyhow::Error) -> i32 {
    error
        .chain()
        .find_map(|cause| cause.downcast_ref::<CliError>())
        .map(|error| error.code)
        .unwrap_or(code::GENERAL)
}
