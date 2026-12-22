//! Background thumbnail decoding runs off the UI thread.
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;
use std::sync::mpsc;
use std::time::SystemTime;

use eframe::egui::{self, TextureHandle};

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Key {
    path: String,
    modified: Option<SystemTime>,
    length: u64,
    video: bool,
}

impl Key {
    pub fn new(path: &str, video: bool) -> Self {
        let metadata = std::fs::metadata(path).ok();
        Self {
            path: path.to_owned(),
            modified: metadata.as_ref().and_then(|m| m.modified().ok()),
            length: metadata.map_or(0, |m| m.len()),
            video,
        }
    }
}

type Decoded = Option<([usize; 2], Vec<u8>)>;

pub struct Thumbnails {
    requests: mpsc::SyncSender<Key>,
    results: mpsc::Receiver<(Key, Decoded)>,
    pending: HashSet<Key>,
    textures: HashMap<Key, Option<TextureHandle>>,
}

impl Default for Thumbnails {
    fn default() -> Self {
        let (requests, work) = mpsc::sync_channel::<Key>(256);
        let (done, results) = mpsc::channel();
        std::thread::spawn(move || {
            for key in work {
                let decoded = decode(Path::new(&key.path), key.video);
                if done.send((key, decoded)).is_err() {
                    break;
                }
            }
        });
        Self {
            requests,
            results,
            pending: HashSet::new(),
            textures: HashMap::new(),
        }
    }
}

impl Thumbnails {
    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok((key, decoded)) = self.results.try_recv() {
            self.pending.remove(&key);
            let texture = decoded.map(|(size, bytes)| {
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &bytes);
                ctx.load_texture("media-thumbnail", image, egui::TextureOptions::LINEAR)
            });
            self.textures.insert(key, texture);
        }
        if !self.pending.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    pub fn get(&mut self, key: &Key) -> Option<&TextureHandle> {
        if self.textures.len() > 1024 {
            self.textures.clear();
        }
        if !self.textures.contains_key(key)
            && !self.pending.contains(key)
            && self.requests.try_send(key.clone()).is_ok()
        {
            self.pending.insert(key.clone());
        }
        self.textures.get(key).and_then(Option::as_ref)
    }
}

fn decode(path: &Path, video: bool) -> Decoded {
    if video {
        let program = std::env::var("MPH_FFMPEG")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "ffmpeg".into());
        let output = Command::new(program)
            .args(["-v", "error", "-nostdin", "-i"])
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=96:54:force_original_aspect_ratio=decrease,pad=96:54:(ow-iw)/2:(oh-ih)/2",
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "pipe:1",
            ])
            .output()
            .ok()?;
        return (output.status.success() && output.stdout.len() == 96 * 54 * 4)
            .then_some(([96, 54], output.stdout));
    }
    let image = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?
        .thumbnail(96, 54)
        .to_rgba8();
    Some((
        [image.width() as usize, image.height() as usize],
        image.into_raw(),
    ))
}
