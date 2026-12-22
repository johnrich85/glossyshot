//! Saved looks. Each profile is a JSON file in the user's config folder, holding only the values they chose.

use std::env;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

/// Used when `--profile` isn't given, if the user has saved it.
const DEFAULT: &str = "default";
/// `--profile none` starts from the built-in look, so it can't also be the name of a profile.
const NONE: &str = "none";

/// Where profiles are kept, or `None` if this machine has no home folder set.
pub fn folder() -> Option<PathBuf> {
    let config = if cfg!(windows) {
        env_folder("APPDATA")?
    } else if let Some(folder) = env_folder("XDG_CONFIG_HOME") {
        folder
    } else {
        env_folder("HOME")?.join(".config")
    };
    Some(config.join("glossyshot").join("profiles"))
}

fn env_folder(name: &str) -> Option<PathBuf> {
    let value = env::var_os(name)?;
    if value.is_empty() {
        return None;
    }
    Some(PathBuf::from(value))
}

/// The look to start from: the named profile, or the user's default if they have one.
pub fn load(folder: Option<&Path>, name: Option<&str>) -> Result<Value, String> {
    if name == Some(NONE) {
        return Ok(json!({}));
    }
    let Some(folder) = folder else {
        return match name {
            Some(_) => Err(no_folder()),
            None => Ok(json!({})),
        };
    };

    let path = file(folder, name.unwrap_or(DEFAULT))?;
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => {
            return match name {
                Some(name) => Err(not_found(folder, name)),
                None => Ok(json!({})),
            };
        }
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    serde_json::from_str(&text).map_err(|error| format!("{}: {error}", path.display()))
}

/// Saves a look, replacing any profile with the same name. Returns the file it's in.
pub fn save(folder: Option<&Path>, name: &str, look: &Value) -> Result<PathBuf, String> {
    let Some(folder) = folder else {
        return Err(no_folder());
    };
    if name == NONE {
        return Err("a profile can't be called `none`: --profile none means no profile".into());
    }

    let path = file(folder, name)?;
    let text = format!("{look:#}\n");
    fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(path)
}

/// Names are limited to characters that are safe in a file name everywhere.
fn file(folder: &Path, name: &str) -> Result<PathBuf, String> {
    let allowed = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    if name.is_empty() || !name.chars().all(allowed) {
        return Err(format!(
            "`{name}` isn't a valid profile name: use letters, numbers, - and _"
        ));
    }
    Ok(folder.join(format!("{name}.json")))
}

fn no_folder() -> String {
    "can't tell where to keep profiles, as there's no home folder set".into()
}

fn not_found(folder: &Path, name: &str) -> String {
    let saved = names(folder);
    if saved.is_empty() {
        return format!("no profile called `{name}` (make one with --save-profile {name})");
    }
    format!("no profile called `{name}` (saved: {})", saved.join(", "))
}

fn names(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
            && let Some(name) = path.file_stem()
        {
            names.push(name.to_string_lossy().into_owned());
        }
    }
    names.sort();
    names
}
