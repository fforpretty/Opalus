use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    // Optional public Auth config for desktop builds. Values are never required
    // for the app to compile or start. Do not pass Secret / service_role here.
    //
    // Resolution order for each key:
    // 1) process environment (CI / shell export)
    // 2) repo-root `.env` (local dev; gitignored)
    // Then embed via cargo:rustc-env so `tauri dev` / rebuilds do not need re-export.
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into()));
    let dotenv_path = manifest_dir
        .parent()
        .unwrap_or(manifest_dir.as_path())
        .join(".env");
    apply_dotenv_if_present(&dotenv_path);
    println!("cargo:rerun-if-changed={}", dotenv_path.display());

    emit_auth_rustc_env("OPALUS_SUPABASE_URL");
    emit_auth_rustc_env("OPALUS_SUPABASE_PUBLISHABLE_KEY");
    println!("cargo:rerun-if-env-changed=OPALUS_SUPABASE_URL");
    println!("cargo:rerun-if-env-changed=OPALUS_SUPABASE_PUBLISHABLE_KEY");

    tauri_build::build()
}

fn emit_auth_rustc_env(name: &str) {
    if let Ok(value) = std::env::var(name) {
        if !value.trim().is_empty() {
            println!("cargo:rustc-env={name}={value}");
        }
    }
}

/// Load `KEY=VALUE` pairs from a dotenv file into the process env when unset.
/// Does not override existing variables. Ignores comments and blank lines.
fn apply_dotenv_if_present(path: &Path) {
    let Ok(contents) = fs::read_to_string(path) else {
        return;
    };
    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || !is_allowed_dotenv_key(key) {
            continue;
        }
        if std::env::var_os(key).is_some() {
            continue;
        }
        let value = strip_dotenv_quotes(value.trim());
        if value.is_empty() {
            continue;
        }
        std::env::set_var(key, value);
    }
}

fn is_allowed_dotenv_key(key: &str) -> bool {
    // Only forward known public Auth client keys from `.env`.
    key == "OPALUS_SUPABASE_URL" || key == "OPALUS_SUPABASE_PUBLISHABLE_KEY"
}

fn strip_dotenv_quotes(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.len() >= 2 {
        let first = bytes[0];
        let last = bytes[bytes.len() - 1];
        if (first == b'"' && last == b'"') || (first == b'\'' && last == b'\'') {
            return value[1..value.len() - 1].to_string();
        }
    }
    value.to_string()
}
