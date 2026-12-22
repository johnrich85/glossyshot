//! The `glossyshot` command. Thin: reads files, turns flags into a scene, calls the renderer, writes a PNG.

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use glossyshot_core::render;
use glossyshot_core::scene::Scene;
use serde_json::{Value, json};

/// Turn screenshots into polished images. Runs locally: nothing is uploaded.
///
/// Example: glossyshot app.png --background berry --frame macos -o hero.png
#[derive(Parser)]
#[command(name = "glossyshot", version)]
struct Args {
    /// Screenshots (PNG, JPEG or WebP): 1, or 2 for overlap, 3 for fan (the first is in front)
    #[arg(required = true, num_args = 1..=3)]
    images: Vec<PathBuf>,

    /// Where to save the PNG [default: <first image>-styled.png, next to it]
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// single, overlap or fan [default: whichever fits the number of images]
    #[arg(long)]
    template: Option<String>,

    /// dusk, berry, lagoon, apricot, meadow, abyss, winter_woods, peach_sea, blue_red, piggy_pink,
    /// cool_blues, transparent, or a hex colour [default: dusk]
    #[arg(long)]
    background: Option<String>,

    /// none, dots, grid, lines or crosses [default: none]
    #[arg(long)]
    pattern: Option<String>,

    /// default, sheen or grain [default: default]
    #[arg(long)]
    finish: Option<String>,

    /// fit, 1:1, 4:3, 16:9 or 3:4 [default: fit]
    #[arg(long)]
    size: Option<String>,

    /// Single template only: center, bleed_right or bleed_corner [default: center]
    #[arg(long)]
    position: Option<String>,

    /// Single template only: flat, tilt_left, tilt_right, lean_back, angle_left or angle_right
    /// [default: flat]
    #[arg(long)]
    tilt: Option<String>,

    /// none, macos or browser [default: none]
    #[arg(long)]
    frame: Option<String>,

    /// none, small, medium, large, or a number of px [default: medium]
    #[arg(long)]
    radius: Option<String>,

    /// none, float, tight, crisp or hard [default: float]
    #[arg(long)]
    shadow: Option<String>,

    /// Shadow weight: low, medium or high [default: medium]
    #[arg(long)]
    weight: Option<String>,

    /// Where the light comes from: top, top_left, top_right, left, right, bottom, bottom_left or
    /// bottom_right [default: top]
    #[arg(long)]
    light: Option<String>,

    /// A whole scene as JSON, for exact values. Other flags override it
    #[arg(long, value_name = "JSON")]
    scene: Option<String>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    match run(&args) {
        Ok(saved) => {
            println!("{}", saved.display());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Renders the image and returns where it was saved.
fn run(args: &Args) -> Result<PathBuf, Box<dyn Error>> {
    let scene = build_scene(args)?;

    let mut images = Vec::with_capacity(args.images.len());
    for path in &args.images {
        let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
        images.push(bytes);
    }

    let rendered = render::render_png(&images, &scene)?;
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

/// Flags on top of `--scene` (if given), as a `Scene`.
fn build_scene(args: &Args) -> Result<Scene, Box<dyn Error>> {
    let mut scene = match &args.scene {
        Some(json) => serde_json::from_str(json)?,
        None => json!({}),
    };
    // Parsed on its own first, so a bad --scene isn't blamed on a flag (and is known to be an object).
    if let Err(error) = serde_json::from_value::<Scene>(scene.clone()) {
        return Err(format!("--scene: {error}").into());
    }
    if !scene.is_object() {
        return Err("--scene must be a JSON object".into());
    }

    if scene.get("template").is_none() {
        let template = match args.images.len() {
            1 => "single",
            2 => "overlap",
            _ => "fan",
        };
        scene["template"] = json!(template);
    }

    apply(&mut scene, "--template", "template", &args.template)?;
    apply(
        &mut scene,
        "--background",
        "background.style",
        &args.background,
    )?;
    apply(&mut scene, "--pattern", "background.pattern", &args.pattern)?;
    apply(&mut scene, "--finish", "background.finish", &args.finish)?;
    apply(&mut scene, "--size", "canvas.size", &args.size)?;
    apply(&mut scene, "--position", "shot.position", &args.position)?;
    apply(&mut scene, "--tilt", "shot.tilt", &args.tilt)?;
    apply(&mut scene, "--frame", "shot.frame", &args.frame)?;
    apply(&mut scene, "--radius", "shot.radius", &args.radius)?;
    apply(&mut scene, "--shadow", "shot.shadow.style", &args.shadow)?;
    apply(
        &mut scene,
        "--weight",
        "shot.shadow.intensity",
        &args.weight,
    )?;
    apply(&mut scene, "--light", "shot.shadow.light", &args.light)?;
    Ok(serde_json::from_value(scene)?)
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
    use glossyshot_core::scene::{Frame, Template};

    fn scene(args: &[&str]) -> Result<Scene, Box<dyn Error>> {
        let args = Args::parse_from([&["glossyshot"], args].concat());
        build_scene(&args)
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
}
