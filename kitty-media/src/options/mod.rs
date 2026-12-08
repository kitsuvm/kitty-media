//! This module contains the different media processing options available in the application.

pub use image::{ImageFormat, ImageOptions};

mod image;

/// Represents the different types of options available for processing media.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Debug, Clone, PartialEq, Eq)]
#[serde(tag = "media", rename_all = "lowercase")]
pub enum Options {
    /// Options for image processing.
    Image(ImageOptions),
}
