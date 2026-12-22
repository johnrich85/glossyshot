//! The scene: plain data describing what to draw (canvas, background, the shot and its effects).
//!
//! This is the contract between the entry points and the renderer.
//! Every field has a default, so `{}` is a valid scene and clients send only what they change.
//! Many fields accept either a preset name or an exact value, e.g. `"radius": "large"` or `"radius": 24`.

use serde::Deserialize;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scene {
    /// How many screenshots, and how they're arranged. `glossyshot` styles every one of them.
    pub template: Template,
    pub canvas: Canvas,
    pub background: Background,
    pub shot: Shot,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Template {
    /// One screenshot.
    #[default]
    Single,
    /// Three: the first in front and centre, the other two angled behind it on either side.
    Fan,
    /// Two overlapping: the first in front, lower right; the second behind, upper left.
    Overlap,
}

impl Template {
    /// How many screenshots the template takes.
    pub fn shot_count(self) -> usize {
        match self {
            Self::Single => 1,
            Self::Fan => 3,
            Self::Overlap => 2,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Canvas {
    pub size: CanvasSize,
    /// Space around the shot, in px. Leave it out for automatic padding that scales with the shot
    /// and suits the layout.
    pub padding: Option<f32>,
    /// Corner radius of the whole output image, in px.
    pub radius: f32,
}

impl Default for Canvas {
    fn default() -> Self {
        Self { size: CanvasSize::default(), padding: None, radius: 0.0 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum CanvasSize {
    Preset(SizePreset),
    Exact { width: u32, height: u32 },
}

impl Default for CanvasSize {
    fn default() -> Self {
        Self::Preset(SizePreset::Fit)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SizePreset {
    /// Canvas wraps the (tilted) shot plus padding.
    Fit,
    /// Aspect ratios: like `fit`, then the background grows on the short side to reach the ratio.
    /// The shot keeps its size and stays centred.
    #[serde(rename = "1:1")]
    Square,
    #[serde(rename = "4:3")]
    Standard,
    #[serde(rename = "16:9")]
    Widescreen,
    #[serde(rename = "3:4")]
    Portrait,
}

/// How the canvas size is worked out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Layout {
    /// Wrap the content, optionally widened or heightened to a width / height ratio.
    Fit { ratio: Option<f32> },
    /// Exact pixel size; the shot is scaled to fit inside the padding.
    Fixed { width: u32, height: u32 },
}

impl CanvasSize {
    pub fn layout(self) -> Layout {
        let preset = match self {
            Self::Exact { width, height } => return Layout::Fixed { width, height },
            Self::Preset(preset) => preset,
        };
        let ratio = match preset {
            SizePreset::Fit => None,
            SizePreset::Square => Some(1.0),
            SizePreset::Standard => Some(4.0 / 3.0),
            SizePreset::Widescreen => Some(16.0 / 9.0),
            SizePreset::Portrait => Some(3.0 / 4.0),
        };
        Layout::Fit { ratio }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
    /// A preset name, or a hex colour like `"#0f172a"`.
    pub style: BackgroundStyle,
    /// Optional geometric pattern overlay (auto-contrasts against the background).
    pub pattern: BackgroundPattern,
    /// Surface finish: plain (`default`), diagonal studio `sheen`, or film `grain`.
    pub finish: BackgroundFinish,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            style: BackgroundStyle::Preset(BackgroundPreset::Dusk),
            pattern: BackgroundPattern::None,
            finish: BackgroundFinish::Default,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundPattern {
    #[default]
    None,
    Dots,
    Grid,
    Lines,
    Crosses,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundFinish {
    #[default]
    Default,
    Sheen,
    Grain,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum BackgroundStyle {
    Preset(BackgroundPreset),
    Color(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackgroundPreset {
    /// Slate blue fading to warm amber.
    Dusk,
    /// Purple / pink / orange mesh.
    Berry,
    /// Blue / teal mesh.
    Lagoon,
    /// Soft grey to warm apricot.
    Apricot,
    /// Green / lime mesh.
    Meadow,
    /// Dark navy with a soft glow.
    Abyss,
    // Left-to-right gradients from uiGradients (uigradients.com).
    /// Charcoal → olive → brick red.
    WinterWoods,
    /// Peach → pale teal.
    PeachSea,
    /// Teal → deep red.
    BlueRed,
    /// Pink → pale pink.
    PiggyPink,
    /// Blue → light blue.
    CoolBlues,
    /// No background (PNG transparency).
    Transparent,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    /// Single shot only: multi-shot templates are always centred (and ignore `tilt` too).
    pub position: Position,
    pub radius: Radius,
    pub shadow: Shadow,
    pub tilt: Tilt,
    pub frame: Frame,
}

/// Window chrome drawn around the screenshot, as a title bar on top.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Frame {
    #[default]
    None,
    /// A light macOS title bar with red, yellow and green window buttons.
    Macos,
    /// A browser toolbar: back, forward, reload and a long address bar.
    Browser,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    #[default]
    Center,
    /// Padding top and bottom, running off the right edge. On wide canvases the shot nudges right
    /// so it still bleeds cleanly without clipping the bottom.
    BleedRight,
    /// Pinned to the top-left padding, running off both the right and bottom edges.
    BleedCorner,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Radius {
    Preset(RadiusPreset),
    Px(f32),
}

impl Default for Radius {
    fn default() -> Self {
        Self::Preset(RadiusPreset::Medium)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RadiusPreset {
    None,
    Small,
    Medium,
    Large,
}

impl Radius {
    pub fn px(self) -> f32 {
        match self {
            Self::Preset(RadiusPreset::None) => 0.0,
            Self::Preset(RadiusPreset::Small) => 10.0,
            Self::Preset(RadiusPreset::Medium) => 18.0,
            Self::Preset(RadiusPreset::Large) => 32.0,
            Self::Px(px) => px.max(0.0),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shadow {
    pub style: ShadowStyle,
    pub intensity: Intensity,
    pub light: Light,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadowStyle {
    None,
    /// Big, soft and lifted.
    #[default]
    Float,
    /// Close to the edges.
    Tight,
    /// Sharper, tighter blur with a clear offset.
    Crisp,
    /// Zero-blur brutalist offset block (semi-transparent dark).
    Hard,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Intensity {
    Low,
    #[default]
    Medium,
    High,
}

/// Where the light comes from; the shadow falls the opposite way.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    #[default]
    Top,
    TopLeft,
    TopRight,
    Left,
    Right,
    Bottom,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Tilt {
    Preset(TiltPreset),
    Custom(Rotation),
}

impl Default for Tilt {
    fn default() -> Self {
        Self::Preset(TiltPreset::Flat)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TiltPreset {
    Flat,
    /// Slight anticlockwise turn.
    TiltLeft,
    /// Slight clockwise turn.
    TiltRight,
    /// Leaning back, like lying on a table (narrower at the top).
    LeanBack,
    /// Angled to face left (right edge further away).
    AngleLeft,
    /// Angled to face right (left edge further away).
    AngleRight,
}

/// 3D rotation in degrees, applied Z (in-plane) first, then Y, then X, like CSS
/// `rotateX(x) rotateY(y) rotateZ(z)`.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rotation {
    /// Positive leans the top edge away.
    pub x: f32,
    /// Positive pushes the right edge away.
    pub y: f32,
    /// Positive turns clockwise.
    pub z: f32,
    /// Camera distance as a multiple of the shot's longest side. Smaller = stronger perspective;
    /// 0 = none (orthographic).
    pub perspective: f32,
}

impl Default for Rotation {
    fn default() -> Self {
        Self { x: 0.0, y: 0.0, z: 0.0, perspective: 2.5 }
    }
}

impl Tilt {
    pub fn rotation(self) -> Rotation {
        let preset = match self {
            Self::Custom(rotation) => return rotation,
            Self::Preset(preset) => preset,
        };
        // Unset fields come from `Rotation::default()` (no rotation, perspective 2.5).
        match preset {
            TiltPreset::Flat => Rotation::default(),
            TiltPreset::TiltLeft => Rotation { z: -4.0, ..Rotation::default() },
            TiltPreset::TiltRight => Rotation { z: 4.0, ..Rotation::default() },
            TiltPreset::LeanBack => Rotation { x: 28.0, perspective: 1.8, ..Rotation::default() },
            TiltPreset::AngleLeft => Rotation { y: 24.0, perspective: 2.0, ..Rotation::default() },
            TiltPreset::AngleRight => {
                Rotation { y: -24.0, perspective: 2.0, ..Rotation::default() }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_json_gives_defaults() {
        let scene: Scene = serde_json::from_str("{}").unwrap();
        assert_eq!(scene.canvas.size, CanvasSize::Preset(SizePreset::Fit));
        assert_eq!(scene.shot.tilt, Tilt::Preset(TiltPreset::Flat));
    }

    #[test]
    fn fields_accept_presets_or_exact_values() {
        let scene: Scene = serde_json::from_str(
            r##"{
                "canvas": {"size": {"width": 800, "height": 600}},
                "background": {"style": "#ff0000"},
                "shot": {"radius": 20, "tilt": {"x": 10, "perspective": 1.5}}
            }"##,
        )
        .unwrap();
        assert_eq!(
            scene.canvas.size.layout(),
            Layout::Fixed { width: 800, height: 600 }
        );
        assert_eq!(
            scene.background.style,
            BackgroundStyle::Color("#ff0000".into())
        );
        assert_eq!(scene.shot.radius.px(), 20.0);
        let rotation = scene.shot.tilt.rotation();
        assert_eq!(
            (rotation.x, rotation.y, rotation.perspective),
            (10.0, 0.0, 1.5)
        );

        let scene: Scene =
            serde_json::from_str(r#"{"shot": {"radius": "large", "tilt": "lean_back"}}"#).unwrap();
        assert_eq!(scene.shot.radius.px(), 32.0);
        assert_eq!(scene.shot.tilt, Tilt::Preset(TiltPreset::LeanBack));
    }

    #[test]
    fn typos_are_rejected() {
        assert!(serde_json::from_str::<Scene>(r#"{"shot": {"raduis": 4}}"#).is_err());
    }
}
