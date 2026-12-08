#![warn(missing_docs, clippy::missing_docs_in_private_items)]
#![doc = include_str!("../README.md")]

use kitty_media::Options;
use serde::{Deserialize, Serialize};

/// Represents a task for processing media with specific options, input, and output.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ServerTask {
    /// The options for processing the media.
    pub options: Options,
    /// The input file path for the media to be processed.
    pub input: String,
    /// The output file path for the processed media.
    pub output: String,
}
