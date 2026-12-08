//! This module contains the different media processing options available in the application.

pub use image::{ImageFormat, ImageOptions};

mod image;

/// Represents the different types of options available for processing media.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[serde(tag = "media", rename_all = "lowercase")]
pub enum FormatOptions {
    /// Options for image processing.
    Image(ImageOptions),
}

/// Represents the options for processing media, including format options, overwrite behavior, and input deletion.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The format options for processing the media.
    pub format: FormatOptions,
    /// Indicates whether to overwrite the output file if it already exists.
    pub overwrite: bool,
    /// Indicates whether to delete the input file after processing.
    pub delete_input: bool,
}
