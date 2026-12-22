use crate::build_vars::is_using_sidecar;
use std::process::Command as StdCommand;
use tauri::api::process::Command;

fn bundled_or_system(name: &str) -> StdCommand {
    if is_using_sidecar() {
        let sidecar: Command = Command::new_sidecar(name).expect("Failed to create sidecar");
        return StdCommand::from(sidecar);
    }
    StdCommand::new(name)
}

pub fn ffmpeg_command() -> StdCommand {
    bundled_or_system("ffmpeg")
}

pub fn ffprobe_command() -> StdCommand {
    bundled_or_system("ffprobe")
}
