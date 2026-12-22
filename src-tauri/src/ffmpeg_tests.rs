//! These run the real ffmpeg, so `ffmpeg` and `ffprobe` have to be on the PATH.
//! Windows builds only use the bundled copies, so they are skipped there.
#![cfg(not(target_os = "windows"))]

use crate::ffmpeg::{export_video, extract_preview_track, probe, Encoder, ExportSettings};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("clippit-test-{}-{}", std::process::id(), name));
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    /// Makes a 6 second clip with the given number of audio tracks
    fn clip(&self, size: &str, audio_tracks: usize, extra: &[&str]) -> PathBuf {
        let output = self.file("source.mp4");
        let mut command = Command::new("ffmpeg");
        command.args(["-v", "error", "-y", "-f", "lavfi", "-i"]);
        command.arg(format!("testsrc2=s={}:r=30:d=6", size));
        for track in 0..audio_tracks {
            command.args(["-f", "lavfi", "-i"]);
            command.arg(format!("sine={}:d=6", 440 * (track + 1)));
        }
        for input in 0..=audio_tracks {
            command.args(["-map", &input.to_string()]);
        }
        command.args([
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
        ]);
        command.args(["-c:a", "aac"]).args(extra).arg(&output);
        assert!(command.status().unwrap().success());
        output
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn settings(volumes: &[f32]) -> ExportSettings {
    ExportSettings {
        start_time: 0.0,
        end_time: 6.0,
        volumes: volumes.to_vec(),
        height: None,
        aspect: None,
        max_megabytes: None,
        encoder: Encoder::X264,
    }
}

fn export(dir: &TestDir, source: &Path, settings: &ExportSettings) -> PathBuf {
    let output = dir.file("export.mp4");
    export_video(source, &output, settings, &|_| {}).unwrap();
    output
}

fn entries(file: &Path, stream: &str, entries: &str) -> String {
    let output = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", stream])
        .args(["-show_entries", entries, "-of", "csv=p=0"])
        .arg(file)
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn dimensions(file: &Path) -> String {
    entries(file, "v:0", "stream=width,height")
}

fn duration(file: &Path) -> f64 {
    entries(file, "v:0", "format=duration").parse().unwrap()
}

fn filter_log(file: &Path, args: &[&str]) -> String {
    let output = Command::new("ffmpeg")
        .arg("-i")
        .arg(file)
        .args(args)
        .args(["-f", "null", "-"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stderr).to_string()
}

fn mean_volume(file: &Path, track: usize) -> f64 {
    let map = format!("0:a:{}", track);
    let log = filter_log(file, &["-map", &map, "-af", "volumedetect"]);
    let value = log.split("mean_volume: ").nth(1).unwrap();
    value.split(' ').next().unwrap().parse().unwrap()
}

fn silence_end(file: &Path) -> f64 {
    let log = filter_log(
        file,
        &["-map", "0:a:0", "-af", "silencedetect=n=-50dB:d=0.3"],
    );
    let value = log.split("silence_end: ").nth(1).expect("no silence");
    value.split(' ').next().unwrap().parse().unwrap()
}

fn video_hash(file: &Path) -> String {
    let output = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(file)
        .args(["-map", "0:v:0", "-c", "copy", "-f", "md5", "-"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).to_string()
}

#[test]
fn original_settings_keep_the_video_untouched() {
    let dir = TestDir::new("copy");
    let source = dir.clip("640x480", 1, &[]);
    let output = export(&dir, &source, &settings(&[1.0]));
    assert_eq!(video_hash(&source), video_hash(&output));
}

#[test]
fn trimming_is_accurate() {
    let dir = TestDir::new("trim");
    let source = dir.clip("640x480", 1, &[]);
    let mut trim = settings(&[1.0]);
    trim.end_time = 4.0;
    assert!((duration(&export(&dir, &source, &trim)) - 4.0).abs() < 0.1);
    trim.start_time = 1.5;
    let output = export(&dir, &source, &trim);
    assert!((duration(&output) - 2.5).abs() < 0.1);
}

#[test]
fn volumes_match_the_preview() {
    let dir = TestDir::new("volume");
    let source = dir.clip("320x240", 2, &[]);
    let original = mean_volume(&source, 0);

    let muted = export(&dir, &source, &settings(&[1.0, 0.0]));
    assert!((mean_volume(&muted, 0) - original).abs() < 0.5);

    let half = export(&dir, &source, &settings(&[0.5, 0.0]));
    assert!((mean_volume(&half, 0) - (original - 6.0)).abs() < 0.5);

    // Two equally loud, different tones add up to 3dB more
    let both = export(&dir, &source, &settings(&[1.0, 1.0]));
    assert!((mean_volume(&both, 0) - (original + 3.0)).abs() < 0.7);
}

#[test]
fn works_without_audio() {
    let dir = TestDir::new("silent");
    let source = dir.clip("320x240", 0, &[]);
    let mut silent = settings(&[]);
    assert_eq!(
        entries(&export(&dir, &source, &silent), "a", "stream=index"),
        ""
    );
    silent.max_megabytes = Some(0.2);
    export(&dir, &source, &silent);

    let dir = TestDir::new("all-muted");
    let source = dir.clip("320x240", 2, &[]);
    export(&dir, &source, &settings(&[0.0, 0.0]));
}

#[test]
fn late_audio_stays_in_sync() {
    let dir = TestDir::new("late");
    let source = dir.clip("320x240", 1, &[]);
    let late = dir.file("late.mp4");
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(&source)
        .args(["-itsoffset", "2", "-i"])
        .arg(&source)
        .args(["-map", "0:v", "-map", "1:a", "-c", "copy"])
        .arg(&late)
        .status()
        .unwrap();
    assert!(status.success());

    let output = export(&dir, &late, &settings(&[1.0]));
    assert!((silence_end(&output) - 2.0).abs() < 0.1);

    let mut trimmed = settings(&[1.0]);
    trimmed.start_time = 1.0;
    let output = export(&dir, &late, &trimmed);
    assert!((silence_end(&output) - 1.0).abs() < 0.1);

    let preview = dir.file("track_0.mp3");
    extract_preview_track(&late, 0, &preview).unwrap();
    assert!((silence_end(&preview) - 2.0).abs() < 0.1);
}

#[test]
fn resizes_and_pads() {
    let dir = TestDir::new("resize");
    let source = dir.clip("640x480", 1, &[]);
    let mut resize = settings(&[1.0]);

    resize.height = Some(241);
    assert_eq!(dimensions(&export(&dir, &source, &resize)), "320,240");

    resize.height = Some(360);
    resize.aspect = Some(16.0 / 9.0);
    let output = export(&dir, &source, &resize);
    assert_eq!(dimensions(&output), "640,360");
    // 480 wide picture in a 640 wide frame
    let log = filter_log(&output, &["-vf", "cropdetect=round=2"]);
    assert!(log.contains("crop=480:360:80:0"), "{}", log);

    resize.height = None;
    assert_eq!(dimensions(&export(&dir, &source, &resize)), "854,480");
}

#[test]
fn file_size_is_a_limit() {
    let dir = TestDir::new("size");
    let source = dir.clip("1280x720", 2, &[]);
    let source_bytes = fs::metadata(&source).unwrap().len();

    let mut limited = settings(&[1.0, 1.0]);
    for encoder in [Encoder::X264, Encoder::X265] {
        limited.encoder = encoder;
        for megabytes in [0.3, 1.0] {
            limited.max_megabytes = Some(megabytes);
            let output = export(&dir, &source, &limited);
            let bytes = fs::metadata(&output).unwrap().len() as f64;
            assert!(bytes <= megabytes * 1e6, "{} for {}MB", bytes, megabytes);
            assert!(bytes > megabytes * 0.5e6, "{} for {}MB", bytes, megabytes);
        }
    }

    // Must not inflate a clip that is already small enough
    limited.encoder = Encoder::X264;
    limited.max_megabytes = Some(100.0);
    let bytes = fs::metadata(export(&dir, &source, &limited)).unwrap().len();
    assert!(bytes as f64 <= source_bytes as f64 * 1.05);

    limited.max_megabytes = Some(0.05);
    let error = export_video(&source, &dir.file("export.mp4"), &limited, &|_| {}).unwrap_err();
    assert!(error.contains("Choose at least"), "{}", error);
}

#[test]
fn uses_the_chosen_encoder() {
    let dir = TestDir::new("encoder");
    let source = dir.clip("320x240", 1, &[]);
    let mut x265 = settings(&[1.0]);
    x265.encoder = Encoder::X265;
    let output = export(&dir, &source, &x265);
    assert_eq!(entries(&output, "v:0", "stream=codec_name"), "hevc");
    assert!(Encoder::from_name("av1").is_err());
}

#[test]
fn exports_are_widely_playable() {
    let dir = TestDir::new("pixels");
    let source = dir.clip("320x240", 1, &["-pix_fmt", "yuv444p"]);
    let mut trimmed = settings(&[1.0]);
    trimmed.start_time = 1.0;
    let output = export(&dir, &source, &trimmed);
    assert_eq!(entries(&output, "v:0", "stream=pix_fmt"), "yuv420p");
}

#[test]
fn rejects_files_that_are_not_video() {
    let dir = TestDir::new("invalid");
    let file = dir.file("notes.mp4");
    fs::write(&file, "not a video").unwrap();
    assert!(probe(&file).is_err());
}
