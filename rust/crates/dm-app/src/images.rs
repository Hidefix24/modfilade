//! Pictures, fetched and decoded off the UI thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use dm_core::catalog;
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

const WORKERS: usize = 6;

enum Source {
    Url(String),
    File(PathBuf),
}

enum Slot {
    Loading,
    Failed,
    /// The texture and the time it arrived, for the fade-in.
    Ready(TextureHandle, f64),
}

pub struct Images {
    slots: HashMap<String, Slot>,
    jobs: Sender<(String, Source)>,
    done: Receiver<(String, Option<ColorImage>)>,
}

fn decode(source: &Source) -> Option<ColorImage> {
    let bytes = match source {
        Source::Url(url) => catalog::image_bytes(url)?,
        Source::File(path) => std::fs::read(path).ok()?,
    };
    let rgba = image::load_from_memory(&bytes).ok()?.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

impl Images {
    pub fn new(ctx: &Context) -> Self {
        let (jobs, job_rx) = mpsc::channel::<(String, Source)>();
        let (done_tx, done) = mpsc::channel();
        let job_rx = Arc::new(Mutex::new(job_rx));
        for _ in 0..WORKERS {
            let (job_rx, done_tx, ctx) = (job_rx.clone(), done_tx.clone(), ctx.clone());
            thread::spawn(move || loop {
                let job = job_rx.lock().ok().and_then(|rx| rx.recv().ok());
                let Some((key, source)) = job else { return };
                if done_tx.send((key, decode(&source))).is_err() {
                    return;
                }
                ctx.request_repaint();
            });
        }
        Self {
            slots: HashMap::new(),
            jobs,
            done,
        }
    }

    pub fn poll(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.time);
        while let Ok((key, picture)) = self.done.try_recv() {
            let slot = match picture {
                Some(p) => Slot::Ready(ctx.load_texture(&key, p, TextureOptions::LINEAR), now),
                None => Slot::Failed,
            };
            self.slots.insert(key, slot);
        }
    }

    fn get(&mut self, key: &str, source: impl FnOnce() -> Source) -> Option<(TextureHandle, f64)> {
        match self.slots.get(key) {
            Some(Slot::Ready(texture, at)) => return Some((texture.clone(), *at)),
            Some(Slot::Loading | Slot::Failed) => return None,
            None => {}
        }
        self.slots.insert(key.to_string(), Slot::Loading);
        let _ = self.jobs.send((key.to_string(), source()));
        None
    }

    pub fn url(&mut self, url: &str) -> Option<(TextureHandle, f64)> {
        self.get(url, || Source::Url(url.to_string()))
    }

    pub fn file(&mut self, path: &Path) -> Option<(TextureHandle, f64)> {
        self.get(&path.to_string_lossy(), || Source::File(path.to_path_buf()))
    }
}
