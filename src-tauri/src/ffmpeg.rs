use crate::sidecar_wrappers::{ffmpeg_command, ffprobe_command};

use std::fs;
use std::path::Path;
use std::process::Command;

// File sizes use decimal megabytes, the smaller definition, so a "10MB" export
// also fits under limits that are counted in mebibytes.
const BYTES_PER_MB: f64 = 1_000_000.0;
// Share of a size limit given to the streams, the rest covers mp4 overhead
const USABLE_SHARE: f64 = 0.98;
const MIN_VIDEO_KBPS: f64 = 50.0;
const MIN_AUDIO_KBPS: f64 = 64.0;
const MAX_AUDIO_KBPS: f64 = 192.0;
const SIZE_ATTEMPTS: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Encoder {
    X264,
    X265,
}

impl Encoder {
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name {
            "x264" => Ok(Self::X264),
            "x265" => Ok(Self::X265),
            _ => Err(format!("Unknown encoder: {}", name)),
        }
    }

    fn codec_name(self) -> &'static str {
        match self {
            Self::X264 => "h264",
            Self::X265 => "hevc",
        }
    }

    fn add_args(self, command: &mut Command) {
        match self {
            Self::X264 => command.args(["-c:v", "libx264"]),
            // hvc1 is the tag Apple players need to recognise HEVC
            Self::X265 => command.args(["-c:v", "libx265", "-tag:v", "hvc1"]),
        };
    }

    fn add_pass_args(self, command: &mut Command, pass: u8) {
        match self {
            Self::X264 => command.args(["-pass", &pass.to_string()]),
            Self::X265 => command.args(["-x265-params", &format!("pass={}", pass)]),
        };
    }
}

pub struct ExportSettings {
    pub start_time: f64,
    pub end_time: f64,
    /// One entry per audio track, where 1.0 is unchanged
    pub volumes: Vec<f32>,
    pub height: Option<u32>,
    /// Pads the video with black bars if it is narrower than this
    pub aspect: Option<f64>,
    pub max_megabytes: Option<f64>,
    pub encoder: Encoder,
}

impl ExportSettings {
    fn duration(&self) -> f64 {
        self.end_time - self.start_time
    }

    fn has_audio(&self) -> bool {
        self.volumes.iter().any(|volume| *volume > 0.0)
    }
}

pub struct MediaInfo {
    /// The number of channels in each audio track
    pub audio_channels: Vec<u64>,
    video_codec: String,
    video_kbps: f64,
}

enum VideoMode {
    /// Keep the original video stream untouched
    Copy,
    /// Visually lossless, without going far above the bitrate of the source
    Quality {
        max_kbps: f64,
    },
    TwoPass {
        kbps: f64,
        pass: u8,
    },
}

fn run(mut command: Command) -> Result<String, String> {
    let output = command
        .output()
        .map_err(|err| format!("Could not start ffmpeg: {}", err))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).to_string());
    }

    // The first lines name the cause, later ones are knock-on errors
    let stderr = String::from_utf8_lossy(&output.stderr);
    let reason: Vec<&str> = stderr.lines().take(3).collect();
    Err(format!("{} ({})", reason.join(" / "), output.status))
}

fn quiet_ffmpeg() -> Command {
    let mut command = ffmpeg_command();
    command.args(["-hide_banner", "-loglevel", "error", "-y"]);
    command
}

pub fn probe(file: &Path) -> Result<MediaInfo, String> {
    let mut command = ffprobe_command();
    command.args([
        "-v",
        "error",
        "-show_entries",
        "format=duration,size:stream=codec_type,codec_name,bit_rate,channels",
        "-of",
        "json",
    ]);
    command.arg(file);

    let json: serde_json::Value =
        serde_json::from_str(&run(command)?).map_err(|err| err.to_string())?;
    // ffprobe prints most numbers as strings
    let number = |value: &serde_json::Value| value.as_str().and_then(|s| s.parse::<f64>().ok());

    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let video = streams
        .iter()
        .find(|stream| stream["codec_type"] == "video")
        .ok_or("This file has no video in it")?;

    let video_bps = number(&video["bit_rate"]).or_else(|| {
        let size = number(&json["format"]["size"])?;
        let duration = number(&json["format"]["duration"])?;
        Some(size * 8.0 / duration)
    });

    Ok(MediaInfo {
        audio_channels: streams
            .iter()
            .filter(|stream| stream["codec_type"] == "audio")
            .map(|stream| stream["channels"].as_u64().unwrap_or(2))
            .collect(),
        video_codec: video["codec_name"].as_str().unwrap_or("").to_owned(),
        video_kbps: video_bps.ok_or("Could not read the video's bitrate")? / 1000.0,
    })
}

/// Creates the audio file which is used to preview a single track
pub fn extract_preview_track(source: &Path, track: usize, output: &Path) -> Result<(), String> {
    let mut command = quiet_ffmpeg();
    command.arg("-i").arg(source);
    command.args(["-map", &format!("0:a:{}", track)]);
    // Fill the gap with silence if the track starts later than the video
    command.args(["-af", "aresample=async=1:first_pts=0"]);
    command.arg(output);
    run(command).map(|_| ())
}

fn video_filter(settings: &ExportSettings) -> String {
    // Encoders need even dimensions
    let mut filter = match (settings.height, settings.aspect) {
        (None, None) => "scale=trunc(iw/2)*2:trunc(ih/2)*2".to_owned(),
        (height, _) => format!(
            "scale=round(oh*dar/2)*2:{},setsar=1",
            height.map_or("trunc(ih/2)*2".to_owned(), |h| (h / 2 * 2).to_string())
        ),
    };
    if let Some(aspect) = settings.aspect {
        filter.push_str(&format!(
            ",pad=w='max(iw,round(ih*{}/2)*2)':h=ih:x=(ow-iw)/2:y=0",
            aspect
        ));
    }
    filter.push_str(",format=yuv420p");
    filter
}

/// Mixes all audible tracks into [a], adding them up like the preview does
fn audio_filter(volumes: &[f32], channels: &[u64]) -> String {
    let audible: Vec<(usize, &f32)> = volumes
        .iter()
        .enumerate()
        .filter(|(_, volume)| **volume > 0.0)
        .collect();

    if let [(track, volume)] = audible[..] {
        return format!(
            "[0:a:{}]aresample=async=1:first_pts=0,volume={}[a]",
            track, volume
        );
    }

    let mut filter = String::new();
    let mut labels = String::new();
    for (track, volume) in &audible {
        // The default conversion makes mono tracks 3dB quieter
        let to_stereo = match channels.get(*track) {
            Some(1) => "pan=stereo|c0=c0|c1=c0",
            _ => "aformat=channel_layouts=stereo",
        };
        filter.push_str(&format!(
            "[0:a:{0}]aresample=async=1:first_pts=0,{1},volume={2}[a{0}];",
            track, to_stereo, volume
        ));
        labels.push_str(&format!("[a{}]", track));
    }
    // The limiter only acts if the combined tracks would otherwise clip
    format!(
        "{}{}amix=inputs={}:normalize=0,alimiter=limit=0.97:level=0[a]",
        filter,
        labels,
        audible.len()
    )
}

fn encode(
    source: &Path,
    output: &Path,
    info: &MediaInfo,
    settings: &ExportSettings,
    mode: &VideoMode,
    audio_kbps: f64,
) -> Result<(), String> {
    let mut command = quiet_ffmpeg();
    // Two pass logs are written to the working directory
    if let Some(dir) = output.parent() {
        command.current_dir(dir);
    }

    if !matches!(mode, VideoMode::Copy) {
        command.args(["-ss", &settings.start_time.to_string()]);
    }
    command.args(["-t", &settings.duration().to_string()]);
    command.arg("-i").arg(source);

    let first_pass = matches!(mode, VideoMode::TwoPass { pass: 1, .. });
    let with_audio = settings.has_audio() && !first_pass;

    let mut filters: Vec<String> = vec![];
    if !matches!(mode, VideoMode::Copy) {
        filters.push(format!("[0:v:0]{}[v]", video_filter(settings)));
    }
    if with_audio {
        filters.push(audio_filter(&settings.volumes, &info.audio_channels));
    }
    if !filters.is_empty() {
        command.args(["-filter_complex", &filters.join(";")]);
    }

    match mode {
        VideoMode::Copy => {
            command.args(["-map", "0:v:0", "-c:v", "copy"]);
        }
        VideoMode::Quality { max_kbps } => {
            command.args(["-map", "[v]"]);
            settings.encoder.add_args(&mut command);
            command.args([
                "-crf",
                "18",
                "-maxrate",
                &format!("{:.0}k", max_kbps),
                "-bufsize",
                &format!("{:.0}k", max_kbps * 2.0),
            ]);
        }
        VideoMode::TwoPass { kbps, pass } => {
            command.args(["-map", "[v]"]);
            settings.encoder.add_args(&mut command);
            command.args(["-b:v", &format!("{:.0}k", kbps)]);
            settings.encoder.add_pass_args(&mut command, *pass);
        }
    }

    if with_audio {
        command.args(["-map", "[a]", "-c:a", "aac"]);
        command.args(["-b:a", &format!("{:.0}k", audio_kbps)]);
    }

    if first_pass {
        command.args(["-f", "null", "-"]);
    } else {
        command.args(["-movflags", "+faststart", "-f", "mp4"]);
        command.arg(output);
    }
    run(command).map(|_| ())
}

/// Splits a size limit into a video and an audio bitrate
fn bitrates_for_limit(settings: &ExportSettings, megabytes: f64) -> Result<(f64, f64), String> {
    let duration = settings.duration();
    let megabytes_to_kbps = BYTES_PER_MB * 8.0 / 1000.0 * USABLE_SHARE / duration;
    let total = megabytes * megabytes_to_kbps;

    let (audio, min_audio) = if settings.has_audio() {
        let audio = (total * 0.1).clamp(MIN_AUDIO_KBPS, MAX_AUDIO_KBPS);
        (audio, MIN_AUDIO_KBPS)
    } else {
        (0.0, 0.0)
    };

    if total - audio < MIN_VIDEO_KBPS {
        let minimum = (MIN_VIDEO_KBPS + min_audio) / megabytes_to_kbps;
        return Err(format!(
            "This clip is too long to fit in {}MB. Choose at least {:.1}MB, or trim it further.",
            megabytes,
            (minimum * 10.0).ceil() / 10.0
        ));
    }
    Ok((total - audio, audio))
}

/// `output` has to be in a directory that can hold temporary files
pub fn export_video(
    source: &Path,
    output: &Path,
    settings: &ExportSettings,
    progress: &dyn Fn(&str),
) -> Result<(), String> {
    if settings.duration() <= 0.0 {
        return Err("The selected clip is empty".to_owned());
    }
    if settings.height.is_some_and(|height| height < 16) {
        return Err("The resolution has to be at least 16p".to_owned());
    }

    let info = probe(source)?;
    let same_codec = info.video_codec == settings.encoder.codec_name();

    // H.264 needs more data than newer codecs to look the same
    let max_kbps = if same_codec || settings.encoder == Encoder::X265 {
        info.video_kbps
    } else {
        info.video_kbps * 1.5
    };

    // Video can only be cut without re-encoding if it starts at the beginning
    let can_copy = same_codec
        && settings.start_time < 0.01
        && settings.height.is_none()
        && settings.aspect.is_none();
    let best_mode = if can_copy {
        VideoMode::Copy
    } else {
        VideoMode::Quality { max_kbps }
    };

    let megabytes = match settings.max_megabytes {
        None => {
            progress("Exporting video");
            return encode(source, output, &info, settings, &best_mode, MAX_AUDIO_KBPS);
        }
        Some(megabytes) => megabytes,
    };

    let limit_bytes = megabytes * BYTES_PER_MB;
    let output_bytes = || {
        fs::metadata(output)
            .map(|meta| meta.len() as f64)
            .map_err(|err| err.to_string())
    };
    let (limit_kbps, audio_kbps) = bitrates_for_limit(settings, megabytes)?;

    // The clip may already be small enough at full quality
    if max_kbps <= limit_kbps {
        progress("Exporting video");
        encode(source, output, &info, settings, &best_mode, audio_kbps)?;
        if output_bytes()? <= limit_bytes {
            return Ok(());
        }
    }

    let mut kbps = limit_kbps.min(max_kbps);
    progress("Analyzing video");
    let first_pass = VideoMode::TwoPass { kbps, pass: 1 };
    encode(source, output, &info, settings, &first_pass, audio_kbps)?;

    for _ in 0..SIZE_ATTEMPTS {
        progress(&format!("Compressing to fit in {}MB", megabytes));
        let second_pass = VideoMode::TwoPass { kbps, pass: 2 };
        encode(source, output, &info, settings, &second_pass, audio_kbps)?;

        let bytes = output_bytes()?;
        if bytes <= limit_bytes {
            return Ok(());
        }
        // The encoder overshot, so aim lower by as much as it missed
        kbps *= limit_bytes / bytes * 0.95;
    }

    Err(format!(
        "Could not get this clip under {}MB. Choose a lower resolution, or trim it further.",
        megabytes
    ))
}
