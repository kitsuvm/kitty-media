#![warn(missing_docs, clippy::missing_docs_in_private_items)]
#![doc = include_str!("../README.md")]

use std::borrow::Cow;

use kitty_media::Options;
use serde::{Deserialize, Serialize};

/// Represents options for server tasks, including overwrite and delete input flags.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ServerOptions {
    /// Indicates whether to overwrite existing files during processing.
    pub overwrite: Option<bool>,

    /// Indicates whether to delete the input file after processing.
    #[serde(default)]
    pub delete_input: Option<bool>,

    /// Represents the options for the Kitty Media engine.
    #[serde(flatten)]
    pub options: Options,
}

/// Represents a task for processing media with specific options, input, and output.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ServerTask {
    /// The options for processing the media.
    pub options: ServerOptions,

    /// The input file path for the media to be processed.
    pub input: String,

    /// The output file path for the processed media.
    pub output: String,
}

impl ServerTask {
    /// Returns the input file path and format as a tuple, or an error if the input is invalid.
    pub fn input(&self) -> Result<(String, String), ServerError> {
        let parts: Vec<&str> = self.input.splitn(2, ":").collect();
        if parts.len() != 2 {
            return Err(ServerError::INVALID_INPUT);
        }

        Ok((parts[0].to_owned(), parts[1].to_owned()))
    }

    /// Returns the output file path and format as a tuple, or an error if the output is invalid.
    pub fn output(&self) -> Result<(String, String), ServerError> {
        let parts: Vec<&str> = self.output.splitn(2, ":").collect();
        if parts.len() != 2 {
            return Err(ServerError::INVALID_OUTPUT);
        }

        Ok((parts[0].to_owned(), parts[1].to_owned()))
    }
}

/// Represents an error that can occur on the server, including an error code and a message.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ServerError {
    /// The error code associated with the server error.
    pub code: u8,

    /// A descriptive message explaining the server error.
    pub message: Cow<'static, str>,
}

impl ServerError {
    /// Represents an invalid input error with a specific code and message.
    pub const INVALID_INPUT: Self = Self {
        code: 1,
        message: Cow::Borrowed("Invalid input provided."),
    };

    /// Represents an invalid output error with a specific code and message.
    pub const INVALID_OUTPUT: Self = Self {
        code: 2,
        message: Cow::Borrowed("Invalid output provided."),
    };

    /// Represents a limit exceeded error with a specific code and message.
    pub const LIMIT_EXCEEDED: Self = Self {
        code: 3,
        message: Cow::Borrowed("Limit cannot exceed 100."),
    };

    /// Creates a new [`ServerError`] with the specified code and message.
    pub fn new<S: Into<Cow<'static, str>>>(code: u8, message: S) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
