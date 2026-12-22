use std::fs;
use std::path::Path;

/// Progress is only cosmetic, so failing to write it is not an error
pub fn write_progress_file(path: &Path, text: &str) {
    let _ = fs::write(path, serde_json::json!({ "text": text }).to_string());
}
