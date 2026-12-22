//! Turns screenshots into polished images: backgrounds, rounding, shadows, tilt, multi-shot templates.
//!
//! - `scene`  — the data describing an image (JSON from the CLI or the web page)
//! - `render` — draws a scene

pub mod render;
pub mod scene;
