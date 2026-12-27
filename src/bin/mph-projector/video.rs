//! Video background playback through an ffmpeg child process.
//! ffmpeg decodes the file to raw RGBA frames; the UI shows the newest frame
//! as an egui texture in both the preview and the projector.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

pub const VIDEO_WIDTH: usize = 960;
pub const VIDEO_HEIGHT: usize = 540;

enum PlayerCommand {
    Restart,
    SetLoop(bool),
    /// Hold the decoder on its current frame or resume playback.
    #[allow(dead_code)]
    SetPaused(bool),
    Stop,
}

pub struct VideoPlayer {
    commands: mpsc::Sender<PlayerCommand>,
    latest: Arc<Mutex<Option<Arc<Vec<u8>>>>>,
    error: Arc<Mutex<Option<String>>>,
    paused: Arc<AtomicBool>,
}

impl VideoPlayer {
    pub fn new(path: String, loop_video: bool) -> Self {
        let (commands, command_rx) = mpsc::channel();
        let latest: Arc<Mutex<Option<Arc<Vec<u8>>>>> = Arc::new(Mutex::new(None));
        let error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let paused = Arc::new(AtomicBool::new(false));
        let thread_latest = latest.clone();
        let thread_error = error.clone();
        let thread_paused = paused.clone();
        thread::spawn(move || {
            supervisor(
                path,
                loop_video,
                command_rx,
                thread_latest,
                thread_error,
                thread_paused,
            );
        });
        Self {
            commands,
            latest,
            error,
            paused,
        }
    }

    pub fn latest_frame(&self) -> Option<Arc<Vec<u8>>> {
        self.latest.lock().ok().and_then(|guard| guard.clone())
    }

    pub fn error(&self) -> Option<String> {
        self.error.lock().ok().and_then(|guard| guard.clone())
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Relaxed)
    }

    pub fn toggle_pause(&self) {
        let was_paused = self.paused.swap(false, Ordering::Relaxed);
        if !was_paused {
            self.paused.store(true, Ordering::Relaxed);
        }
    }

    pub fn restart(&self) {
        let _ = self.commands.send(PlayerCommand::Restart);
    }

    pub fn set_loop(&self, loop_video: bool) {
        let _ = self.commands.send(PlayerCommand::SetLoop(loop_video));
    }

    /// Hold the decoder without restarting it, or resume from where it stopped.
    /// The flag is applied synchronously so callers (the freeze button) observe
    /// it immediately; the decoder thread keeps the last frame while paused.
    #[allow(dead_code)]
    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
        let _ = self.commands.send(PlayerCommand::SetPaused(paused));
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        let _ = self.commands.send(PlayerCommand::Stop);
    }
}

fn ffmpeg_program() -> Result<PathBuf, String> {
    crate::ffmpeg::bundled_ffmpeg()
}

fn spawn_decoder(
    path: &str,
    loop_video: bool,
) -> Result<(Child, mpsc::Receiver<Arc<Vec<u8>>>), String> {
    let mut command = Command::new(ffmpeg_program()?);
    command.arg("-v").arg("error").arg("-nostdin");
    if loop_video {
        command.arg("-stream_loop").arg("-1");
    }
    // Read the input at its own frame rate. Without -re ffmpeg decodes as fast
    // as the CPU allows and playback runs too fast.
    command
        .arg("-re")
        .arg("-i")
        .arg(path)
        .arg("-an")
        .arg("-vf")
        .arg(format!(
            "scale={VIDEO_WIDTH}:{VIDEO_HEIGHT}:force_original_aspect_ratio=increase,crop={VIDEO_WIDTH}:{VIDEO_HEIGHT}"
        ))
        .arg("-r")
        .arg("25")
        .arg("-f")
        .arg("rawvideo")
        .arg("-pix_fmt")
        .arg("rgba")
        .arg("pipe:1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = command
        .spawn()
        .map_err(|error| format!("Could not start the bundled ffmpeg: {error}"))?;
    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Could not read the video output.".to_string())?;
    let (tx, rx) = mpsc::sync_channel::<Arc<Vec<u8>>>(1);
    let frame_size = VIDEO_WIDTH * VIDEO_HEIGHT * 4;
    thread::spawn(move || {
        let mut buffer = vec![0u8; frame_size];
        loop {
            if stdout.read_exact(&mut buffer).is_err() {
                break;
            }
            let frame = Arc::new(buffer.clone());
            if tx.send(frame).is_err() {
                break;
            }
        }
    });
    Ok((child, rx))
}

fn supervisor(
    path: String,
    mut loop_video: bool,
    commands: mpsc::Receiver<PlayerCommand>,
    latest: Arc<Mutex<Option<Arc<Vec<u8>>>>>,
    error: Arc<Mutex<Option<String>>>,
    paused: Arc<AtomicBool>,
) {
    let mut child: Option<Child> = None;
    let mut frames: Option<mpsc::Receiver<Arc<Vec<u8>>>> = None;
    let start = |loop_flag: bool,
                 child: &mut Option<Child>,
                 frames: &mut Option<mpsc::Receiver<Arc<Vec<u8>>>>,
                 error: &Arc<Mutex<Option<String>>>| {
        match spawn_decoder(&path, loop_flag) {
            Ok((new_child, new_frames)) => {
                *child = Some(new_child);
                *frames = Some(new_frames);
                if let Ok(mut guard) = error.lock() {
                    *guard = None;
                }
            }
            Err(message) => {
                if let Ok(mut guard) = error.lock() {
                    *guard = Some(message);
                }
                *child = None;
                *frames = None;
            }
        }
    };
    start(loop_video, &mut child, &mut frames, &error);

    loop {
        let mut stopped = false;
        while let Ok(command) = commands.try_recv() {
            match command {
                PlayerCommand::Stop => {
                    stopped = true;
                    break;
                }
                PlayerCommand::Restart => {
                    if let Some(mut process) = child.take() {
                        let _ = process.kill();
                        let _ = process.wait();
                    }
                    start(loop_video, &mut child, &mut frames, &error);
                }
                PlayerCommand::SetLoop(value) => {
                    if value != loop_video {
                        loop_video = value;
                        if let Some(mut process) = child.take() {
                            let _ = process.kill();
                            let _ = process.wait();
                        }
                        start(loop_video, &mut child, &mut frames, &error);
                    }
                }
                PlayerCommand::SetPaused(value) => {
                    paused.store(value, Ordering::Relaxed);
                }
            }
        }
        if stopped {
            if let Some(mut process) = child.take() {
                let _ = process.kill();
                let _ = process.wait();
            }
            break;
        }
        if !paused.load(Ordering::Relaxed) {
            if let Some(receiver) = &frames {
                let mut newest = None;
                for frame in receiver.try_iter() {
                    newest = Some(frame);
                }
                if let Some(frame) = newest {
                    if let Ok(mut guard) = latest.lock() {
                        *guard = Some(frame);
                    }
                }
            }
        }
        match commands.recv_timeout(Duration::from_millis(8)) {
            Ok(command) => match command {
                PlayerCommand::Stop => {
                    if let Some(mut process) = child.take() {
                        let _ = process.kill();
                        let _ = process.wait();
                    }
                    break;
                }
                PlayerCommand::Restart => {
                    if let Some(mut process) = child.take() {
                        let _ = process.kill();
                        let _ = process.wait();
                    }
                    start(loop_video, &mut child, &mut frames, &error);
                }
                PlayerCommand::SetLoop(value) => {
                    if value != loop_video {
                        loop_video = value;
                        if let Some(mut process) = child.take() {
                            let _ = process.kill();
                            let _ = process.wait();
                        }
                        start(loop_video, &mut child, &mut frames, &error);
                    }
                }
                PlayerCommand::SetPaused(value) => {
                    paused.store(value, Ordering::Relaxed);
                }
            },
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                if let Some(mut process) = child.take() {
                    let _ = process.kill();
                    let _ = process.wait();
                }
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn plays_frames_from_generated_video() {
        let ffmpeg = ffmpeg_program().expect("bundled ffmpeg should be available");
        let dir = std::env::temp_dir().join(format!("mph_video_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("sample.mp4");
        let status = Command::new(ffmpeg)
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc=size=320x240:rate=10",
                "-t",
                "1",
                "-pix_fmt",
                "yuv420p",
                "-y",
            ])
            .arg(&path)
            .status()
            .expect("start ffmpeg");
        if !status.success() {
            eprintln!("ffmpeg could not create the test video; skipping");
            return;
        }
        let player = VideoPlayer::new(path.to_string_lossy().to_string(), true);
        let started = Instant::now();
        let mut frame = None;
        while started.elapsed() < Duration::from_secs(5) {
            if let Some(error) = player.error() {
                panic!("video player reported an error: {error}");
            }
            if let Some(data) = player.latest_frame() {
                frame = Some(data);
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let frame = frame.expect("expected a decoded video frame");
        assert_eq!(frame.len(), VIDEO_WIDTH * VIDEO_HEIGHT * 4);
        assert!(frame.iter().any(|&value| value != 0));
        player.toggle_pause();
        assert!(player.is_paused());
        player.toggle_pause();
        assert!(!player.is_paused());
        // Freeze (keep frame, stop decoding) and resume must leave the player usable.
        player.set_paused(true);
        assert!(player.is_paused());
        player.set_paused(true);
        assert!(player.is_paused());
        let frozen = player.latest_frame().expect("frame while frozen");
        assert_eq!(frozen.len(), VIDEO_WIDTH * VIDEO_HEIGHT * 4);
        player.set_paused(false);
        assert!(!player.is_paused());
        player.set_paused(false);
        assert!(!player.is_paused());
        drop(player);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
