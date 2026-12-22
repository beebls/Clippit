// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod build_vars;
mod ffmpeg;
mod progress_file;
mod sidecar_wrappers;
mod temp_dirs;
mod user_prefs;
mod winapi;

#[cfg(test)]
mod ffmpeg_tests;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ffmpeg::{export_video, extract_preview_track, probe, Encoder, ExportSettings};
use progress_file::write_progress_file;
use temp_dirs::{
    clear_temp_dir, create_temp_dir, delete_temp_dir, get_output_dir, get_project_temp_dir,
    trash_file,
};
use user_prefs::get_accent_color as get_platform_accent_color;

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            start_project,
            export_project,
            get_accent_color,
            remove_project
        ])
        .setup(|_app| {
            // Clear the temp dir
            // Potentially should move this to on close (window-close-requested)
            tauri::async_runtime::spawn(async move {
                let _ = clear_temp_dir().await;
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
async fn get_accent_color() -> [u8; 4] {
    get_platform_accent_color().await
}

/// Only copies the contents, so a read-only video doesn't leave a read-only temp file
fn copy_contents(from: &Path, to: &Path) -> io::Result<()> {
    io::copy(&mut fs::File::open(from)?, &mut fs::File::create(to)?)?;
    Ok(())
}

fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    // Renaming doesn't work between drives
    if fs::rename(from, to).is_err() {
        copy_contents(from, to)?;
        let _ = fs::remove_file(from);
    }
    Ok(())
}

#[tauri::command]
async fn start_project(file_name: String) -> Result<(usize, String), String> {
    let input = PathBuf::from(&file_name);
    let audio_tracks = probe(&input)
        .map_err(|err| format!("Cannot open this video: {}", err))?
        .audio_channels
        .len();

    let temp_hash: String = create_temp_dir(file_name).await;
    let temp_dir = get_project_temp_dir(temp_hash.to_owned())
        .await
        .ok_or("Cannot Get Temp Dir")?;
    let progress_file = temp_dir.join("import_progress.json");

    // Everything works from this copy, so the original can be moved or exported over
    write_progress_file(&progress_file, "Copying Video");
    let source = temp_dir.join("video.mp4");
    copy_contents(&input, &source).map_err(|err| format!("Error Copying Video: {}", err))?;

    for track in 0..audio_tracks {
        write_progress_file(
            &progress_file,
            &format!("Extracting Audio Track {}", track + 1),
        );
        extract_preview_track(
            &source,
            track,
            &temp_dir.join(format!("track_{}.mp3", track)),
        )
        .map_err(|err| format!("Error Extracting Audio Track {}: {}", track + 1, err))?;
    }

    Ok((audio_tracks, temp_hash))
}

// "new" values are set to 0 if they aren't meant to be changed;
#[allow(clippy::too_many_arguments)]
#[tauri::command]
async fn export_project(
    project_hash: String,
    start_time: f64,
    end_time: f64,
    audio_volumes: Vec<f32>,
    output_file: String,
    new_height: u32,
    new_megabytes: f64,
    new_aspect: f64,
    encoder_type: String,
) -> Result<(), String> {
    let project_dir = get_project_temp_dir(project_hash.to_owned())
        .await
        .ok_or("Cannot Get Temp Dir")?;
    let output_dir = get_output_dir(project_hash)
        .await
        .ok_or("Cannot create temp output dir")?;

    let settings = ExportSettings {
        start_time,
        end_time,
        volumes: audio_volumes,
        height: (new_height != 0).then_some(new_height),
        aspect: (new_aspect != 0.0).then_some(new_aspect),
        max_megabytes: (new_megabytes != 0.0).then_some(new_megabytes),
        encoder: Encoder::from_name(&encoder_type)?,
    };

    let progress_file = output_dir.join("export_progress.json");
    let progress = |text: &str| write_progress_file(&progress_file, text);

    // Only replace the chosen file once the export has worked
    let temp_output = output_dir.join("export.mp4");
    export_video(
        &project_dir.join("video.mp4"),
        &temp_output,
        &settings,
        &progress,
    )
    .map_err(|err| format!("Could not export video: {}", err))?;

    progress("Saving video");
    move_file(&temp_output, Path::new(&output_file))
        .map_err(|err| format!("Could not save video: {}", err))
}

#[tauri::command]
async fn remove_project(file_name: String, project_hash: String) -> Result<(), String> {
    // If this fails the project has to stay usable, so it goes first
    trash_file(file_name).await?;
    // Leftover temp files are cleared on the next launch
    let _ = delete_temp_dir(project_hash).await;
    Ok(())
}
