//! The `glossyshot` command. Thin: reads files, turns flags into a scene, calls the renderer, writes a PNG.

mod profile;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use glossyshot_core::render;
use glossyshot_core::scene::{Scene, Template};
use serde_json::{Value, json};

/// Turn screenshots into polished images. Runs locally: nothing is uploaded.
///
/// Example: glossyshot app.png --background berry --frame macos -o hero.png
#[derive(Parser)]
#[command(name = "glossyshot", version)]
struct Args {
    /// Screenshots (PNG, JPEG or WebP): 1, or 2 for overlap, 3 for fan (the first is in front)
    #[arg(required_unless_present = "save_profile", num_args = 1..=3)]
    images: Vec<PathBuf>,

    /// Where to save the PNG [default: <first image>-styled.png, next to it]
    #[arg(short, long, help_heading = "Output")]
    output: Option<PathBuf>,

    /// fit, 1:1, 4:3, 16:9 or 3:4 [default: fit]
    #[arg(long, help_heading = "Output")]
    size: Option<String>,

    /// single, overlap or fan [default: whichever fits the number of images]
    #[arg(long, help_heading = "Layout")]
    template: Option<String>,

    /// One image only: flat, tilt_left, tilt_right, lean_back, angle_left or angle_right
    /// [default: flat]
    #[arg(long, help_heading = "Layout")]
    tilt: Option<String>,

    /// One image only: center, bleed_right or bleed_corner [default: center]
    #[arg(long, help_heading = "Layout")]
    position: Option<String>,

    /// dusk, berry, lagoon, apricot, meadow, abyss, winter_woods, peach_sea, blue_red, piggy_pink,
    /// cool_blues, transparent, or a hex colour [default: dusk]
    #[arg(short, long, help_heading = "Background")]
    background: Option<String>,

    /// none, dots, grid, lines or crosses [default: none]
    #[arg(long, help_heading = "Background")]
    pattern: Option<String>,

    /// default, sheen or grain [default: default]
    #[arg(long, help_heading = "Background")]
    finish: Option<String>,

    /// none, macos or browser [default: none]
    #[arg(short, long, help_heading = "Window")]
    frame: Option<String>,

    /// none, small, medium, large, or a number of px [default: medium]
    #[arg(long, help_heading = "Window")]
    radius: Option<String>,

    /// none, float, tight, crisp or hard [default: float]
    #[arg(long, help_heading = "Shadow")]
    shadow: Option<String>,

    /// low, medium or high [default: medium]
    #[arg(long, help_heading = "Shadow")]
    shadow_weight: Option<String>,

    /// Where the light comes from: top, top_left, top_right, left, right, bottom, bottom_left or
    /// bottom_right [default: top]
    #[arg(long, help_heading = "Shadow")]
    shadow_light: Option<String>,

    /// Start from a saved look, or `none` for the built-in one [default: the profile called
    /// `default`, if you've saved one]
    #[arg(short, long, value_name = "NAME", help_heading = "Saved looks")]
    profile: Option<String>,

    /// Save this look to use again with --profile. Works with or without an image
    #[arg(long, value_name = "NAME", help_heading = "Saved looks")]
    save_profile: Option<String>,

    /// A whole scene as JSON, for exact values. Overrides the profile; other flags override it
    #[arg(long, value_name = "JSON", help_heading = "Saved looks")]
    scene: Option<String>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: &Args) -> Result<(), Box<dyn Error>> {
    let profiles = profile::folder();
    let look = build_look(args, profiles.as_deref())?;

    if let Some(name) = &args.save_profile {
        let path = profile::save(profiles.as_deref(), name, &without_template(&look))?;
        // Not stdout, which is only ever the path of the image.
        eprintln!("saved profile {name}: {}", path.display());
    }
    if args.images.is_empty() {
        return Ok(());
    }

    let scene = build_scene(args, look)?;
    let saved = render_file(args, &scene)?;
    println!("{}", saved.display());
    Ok(())
}

/// Renders the image and returns where it was saved.
fn render_file(args: &Args, scene: &Scene) -> Result<PathBuf, Box<dyn Error>> {
    let mut images = Vec::with_capacity(args.images.len());
    for path in &args.images {
        let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        images.push(bytes);
    }

    let rendered = render::render_png(&images, scene)?;
    let output = match &args.output {
        Some(path) => path.clone(),
        None => default_output(&args.images[0]),
    };
    fs::write(&output, rendered.png).map_err(|error| format!("{}: {error}", output.display()))?;
    Ok(output)
}

fn default_output(image: &Path) -> PathBuf {
    let name = image.file_stem().unwrap_or_default().to_string_lossy();
    image.with_file_name(format!("{name}-styled.png"))
}

/// The profile, then `--scene`, then the flags, each on top of the last. Holds only the values that were
/// chosen, so a saved profile still picks up better defaults later.
fn build_look(args: &Args, profiles: Option<&Path>) -> Result<Value, Box<dyn Error>> {
    // Each is checked on its own, so a mistake is blamed on the right one.
    let mut look = profile::load(profiles, args.profile.as_deref())?;
    check(&look).map_err(|error| {
        let name = args.profile.as_deref().unwrap_or("default");
        format!("profile {name}: {error}")
    })?;

    if let Some(json) = &args.scene {
        let scene = serde_json::from_str(json).map_err(|error| format!("--scene: {error}"))?;
        check(&scene).map_err(|error| format!("--scene: {error}"))?;
        merge(&mut look, scene);
    }

    let flags = [
        ("--template", "template", &args.template),
        ("--background", "background.style", &args.background),
        ("--pattern", "background.pattern", &args.pattern),
        ("--finish", "background.finish", &args.finish),
        ("--size", "canvas.size", &args.size),
        ("--position", "shot.position", &args.position),
        ("--tilt", "shot.tilt", &args.tilt),
        ("--frame", "shot.frame", &args.frame),
        ("--radius", "shot.radius", &args.radius),
        ("--shadow", "shot.shadow.style", &args.shadow),
        (
            "--shadow-weight",
            "shot.shadow.intensity",
            &args.shadow_weight,
        ),
        ("--shadow-light", "shot.shadow.light", &args.shadow_light),
    ];
    for (flag, path, value) in flags {
        apply(&mut look, flag, path, value)?;
    }
    Ok(look)
}

/// The look for these images: picks the template if none was chosen.
fn build_scene(args: &Args, mut look: Value) -> Result<Scene, Box<dyn Error>> {
    if look.get("template").is_none() {
        let template = match args.images.len() {
            1 => "single",
            2 => "overlap",
            _ => "fan",
        };
        look["template"] = json!(template);
    }
    let scene: Scene = serde_json::from_value(look)?;

    // Only the flags: a profile's tilt is skipped quietly, so one profile suits any number of images.
    if scene.template != Template::Single {
        if args.tilt.is_some() {
            return Err("--tilt only works with one image".into());
        }
        if args.position.is_some() {
            return Err("--position only works with one image".into());
        }
    }
    Ok(scene)
}

fn check(look: &Value) -> Result<(), String> {
    if !look.is_object() {
        return Err("must be a JSON object".into());
    }
    match serde_json::from_value::<Scene>(look.clone()) {
        Ok(_) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

/// Lays `top` over `base`, going into nested objects (≈ PHP's `array_replace_recursive`).
fn merge(base: &mut Value, top: Value) {
    if !base.is_object() || !top.is_object() {
        *base = top;
        return;
    }
    if let Value::Object(fields) = top {
        for (key, value) in fields {
            merge(&mut base[key], value);
        }
    }
}

/// The template goes with the number of images, so it isn't part of a saved look.
fn without_template(look: &Value) -> Value {
    let mut look = look.clone();
    if let Some(fields) = look.as_object_mut() {
        fields.remove("template");
    }
    look
}

/// Puts a flag's value (if it was given) at `path` in the scene. Checks it straight away, so the error
/// can name the flag.
fn apply(
    scene: &mut Value,
    flag: &str,
    path: &str,
    value: &Option<String>,
) -> Result<(), Box<dyn Error>> {
    let Some(value) = value else {
        return Ok(());
    };
    set(scene, path, flag_value(value));
    if serde_json::from_value::<Scene>(scene.clone()).is_err() {
        return Err(format!("{flag}: `{value}` isn't an option (see glossyshot --help)").into());
    }
    Ok(())
}

/// `24` is a number (px); anything else is a preset name or a colour.
fn flag_value(text: &str) -> Value {
    match text.parse::<f32>() {
        Ok(number) => json!(number),
        Err(_) => json!(text),
    }
}

/// Sets a nested value, creating the objects on the way (≈ Laravel's `data_set`).
fn set(scene: &mut Value, path: &str, value: Value) {
    let mut target = scene;
    for key in path.split('.') {
        target = &mut target[key];
    }
    *target = value;
}

#[cfg(test)]
mod tests {
    use super::*;
    use glossyshot_core::scene::{Frame, Position, Radius, Tilt};

    fn parse(args: &[&str]) -> Args {
        Args::parse_from([&["glossyshot"], args].concat())
    }

    fn scene(args: &[&str]) -> Result<Scene, Box<dyn Error>> {
        scene_with(args, None)
    }

    fn scene_with(args: &[&str], profiles: Option<&Path>) -> Result<Scene, Box<dyn Error>> {
        let args = parse(args);
        let look = build_look(&args, profiles)?;
        build_scene(&args, look)
    }

    /// An empty profiles folder for one test.
    fn profiles(test: &str) -> PathBuf {
        let name = format!("glossyshot-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&folder);
        folder
    }

    fn save(folder: &Path, name: &str, args: &[&str]) {
        let look = build_look(&parse(args), Some(folder)).unwrap();
        profile::save(Some(folder), name, &without_template(&look)).unwrap();
    }

    #[test]
    fn template_follows_the_number_of_images() {
        assert_eq!(scene(&["a.png"]).unwrap().template, Template::Single);
        assert_eq!(
            scene(&["a.png", "b.png"]).unwrap().template,
            Template::Overlap
        );
        assert_eq!(
            scene(&["a.png", "b.png", "c.png"]).unwrap().template,
            Template::Fan
        );
    }

    #[test]
    fn flags_override_the_scene() {
        let json = r#"{"shot": {"frame": "macos", "radius": "large"}}"#;
        let scene = scene(&[
            "a.png", "--scene", json, "--frame", "browser", "--radius", "24",
        ]);
        assert_eq!(scene.unwrap().shot.frame, Frame::Browser);
    }

    #[test]
    fn a_bad_value_names_its_flag() {
        let error = scene(&["a.png", "--shadow", "massive"]).unwrap_err();
        assert!(error.to_string().starts_with("--shadow: `massive`"));
    }

    #[test]
    fn output_defaults_to_beside_the_first_image() {
        assert_eq!(
            default_output(Path::new("shots/app.png")),
            Path::new("shots/app-styled.png")
        );
    }

    #[test]
    fn single_image_flags_are_errors_with_more_images() {
        for flag in [["--tilt", "lean_back"], ["--position", "bleed_right"]] {
            assert!(scene(&["a.png", flag[0], flag[1]]).is_ok());
            let error = scene(&["a.png", "b.png", flag[0], flag[1]]).unwrap_err();
            assert_eq!(
                error.to_string(),
                format!("{} only works with one image", flag[0])
            );
        }
    }

    #[test]
    fn flags_beat_the_scene_which_beats_the_profile() {
        let folder = profiles("order");
        let look = [
            "a.png",
            "--frame",
            "macos",
            "--radius",
            "10",
            "--position",
            "bleed_right",
        ];
        save(&folder, "blog", &look);

        let json = r#"{"shot": {"frame": "browser", "radius": 20}}"#;
        let args = [
            "a.png",
            "--profile",
            "blog",
            "--scene",
            json,
            "--radius",
            "30",
        ];
        let shot = scene_with(&args, Some(&folder)).unwrap().shot;
        assert_eq!(shot.position, Position::BleedRight);
        assert_eq!(shot.frame, Frame::Browser);
        assert_eq!(shot.radius, Radius::Px(30.0));
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_default_profile_applies_unless_another_is_named() {
        let folder = profiles("default");
        assert_eq!(
            scene_with(&["a.png"], Some(&folder)).unwrap().shot.frame,
            Frame::None
        );

        save(&folder, "default", &["a.png", "--frame", "macos"]);
        save(
            &folder,
            "blog",
            &["a.png", "--profile", "none", "--tilt", "lean_back"],
        );
        let frame = |args: &[&str]| scene_with(args, Some(&folder)).unwrap().shot.frame;
        assert_eq!(frame(&["a.png"]), Frame::Macos);
        assert_eq!(frame(&["a.png", "--profile", "none"]), Frame::None);
        assert_eq!(frame(&["a.png", "--profile", "blog"]), Frame::None);
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_profile_with_a_tilt_works_for_any_number_of_images() {
        let folder = profiles("tilt");
        let saved = [
            "a.png",
            "b.png",
            "--template",
            "overlap",
            "--scene",
            r#"{"shot": {"tilt": "lean_back"}}"#,
        ];
        save(&folder, "hero", &saved);

        let one = scene_with(&["a.png", "-p", "hero"], Some(&folder)).unwrap();
        assert_eq!(one.template, Template::Single);
        assert_ne!(one.shot.tilt, Tilt::default());
        let three = ["a.png", "b.png", "c.png", "-p", "hero"];
        assert_eq!(
            scene_with(&three, Some(&folder)).unwrap().template,
            Template::Fan
        );
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_missing_profile_lists_the_saved_ones() {
        let folder = profiles("missing");
        let args = ["a.png", "--profile", "blgo"];
        let error = scene_with(&args, Some(&folder)).unwrap_err().to_string();
        assert!(error.contains("--save-profile blgo"), "{error}");

        save(&folder, "docs", &["a.png"]);
        save(&folder, "blog", &["a.png"]);
        let error = scene_with(&args, Some(&folder)).unwrap_err().to_string();
        assert!(error.contains("saved: blog, docs"), "{error}");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn profile_names_cannot_leave_the_folder() {
        let folder = profiles("names");
        for name in ["", "../blog", "a/b", "a b", "none"] {
            assert!(
                profile::save(Some(&folder), name, &json!({})).is_err(),
                "{name}"
            );
        }
        assert!(!folder.exists());
    }

    #[test]
    fn saving_a_profile_needs_no_image() {
        let args = Args::try_parse_from(["glossyshot", "--save-profile", "blog", "-f", "macos"]);
        assert!(args.unwrap().images.is_empty());
        assert!(Args::try_parse_from(["glossyshot", "-f", "macos"]).is_err());
    }
}
