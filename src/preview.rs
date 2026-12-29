use eframe::egui;
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use std::collections::{HashMap, HashSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PreviewSize {
    Thumb,
    Large,
}

impl PreviewSize {
    fn max_dimensions(self) -> (f32, f32) {
        match self {
            Self::Thumb => (170.0, 220.0),
            Self::Large => (520.0, 700.0),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PreviewRequest {
    page: u32,
    size: PreviewSize,
}

enum PreviewEvent {
    Loaded(u32),
    Page {
        page: u32,
        size: PreviewSize,
        image: egui::ColorImage,
    },
    Failed(String),
}

pub struct PdfPreview {
    path: PathBuf,
    request_tx: Sender<PreviewRequest>,
    event_rx: Receiver<PreviewEvent>,
    textures: HashMap<(u32, PreviewSize), egui::TextureHandle>,
    queued: HashSet<(u32, PreviewSize)>,
    pub total_pages: Option<u32>,
    pub error: Option<String>,
}

impl PdfPreview {
    pub fn spawn(path: &Path) -> Self {
        let (request_tx, request_rx) = channel();
        let (event_tx, event_rx) = channel();
        let path = path.to_path_buf();
        let worker_path = path.clone();
        thread::spawn(move || render_worker(worker_path, request_rx, event_tx));

        Self {
            path,
            request_tx,
            event_rx,
            textures: HashMap::new(),
            queued: HashSet::new(),
            total_pages: None,
            error: None,
        }
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        while let Ok(event) = self.event_rx.try_recv() {
            match event {
                PreviewEvent::Loaded(total_pages) => {
                    self.total_pages = Some(total_pages);
                }
                PreviewEvent::Page { page, size, image } => {
                    self.queued.remove(&(page, size));
                    let texture = ctx.load_texture(
                        format!("{}:{}:{:?}", self.path.display(), page, size),
                        image,
                        egui::TextureOptions::LINEAR,
                    );
                    self.textures.insert((page, size), texture);
                }
                PreviewEvent::Failed(error) => {
                    self.error = Some(error);
                    self.queued.clear();
                }
            }
        }
    }

    pub fn ensure(&mut self, page: u32, size: PreviewSize) {
        if page == 0
            || self
                .total_pages
                .is_some_and(|total_pages| page > total_pages)
        {
            return;
        }

        let key = (page, size);
        if self.textures.contains_key(&key) || !self.queued.insert(key) {
            return;
        }
        if self.request_tx.send(PreviewRequest { page, size }).is_err() {
            self.queued.remove(&key);
            self.error = Some("The PDF preview worker stopped".to_string());
        }
    }

    pub fn texture(&self, page: u32, size: PreviewSize) -> Option<&egui::TextureHandle> {
        self.textures.get(&(page, size))
    }

    pub fn is_busy(&self) -> bool {
        !self.queued.is_empty() || (self.total_pages.is_none() && self.error.is_none())
    }
}

fn render_worker(
    path: PathBuf,
    request_rx: Receiver<PreviewRequest>,
    event_tx: Sender<PreviewEvent>,
) {
    let pdf = std::fs::read(&path)
        .map_err(|error| format!("Could not read the PDF: {error}"))
        .and_then(|bytes| Pdf::new(bytes).map_err(|error| error.to_string()));

    let pdf = match pdf {
        Ok(pdf) => pdf,
        Err(error) => {
            let _ = event_tx.send(PreviewEvent::Failed(error));
            return;
        }
    };

    let _ = event_tx.send(PreviewEvent::Loaded(pdf.pages().len() as u32));
    let cache = RenderCache::new();
    let interpreter_settings = InterpreterSettings::default();
    let render_settings = RenderSettings::default();

    while let Ok(request) = request_rx.recv() {
        let Some(page) = pdf.pages().get((request.page - 1) as usize) else {
            continue;
        };
        let (page_width, page_height) = page.render_dimensions();
        if page_width <= 0.0 || page_height <= 0.0 {
            continue;
        }

        let (max_width, max_height) = request.size.max_dimensions();
        let scale = (max_width / page_width)
            .min(max_height / page_height)
            .clamp(0.01, 4.0);
        let pixmap_settings = PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        };
        let rendered = catch_unwind(AssertUnwindSafe(|| {
            render(
                page,
                &cache,
                &interpreter_settings,
                &render_settings,
                &pixmap_settings,
            )
        }));

        let Ok(pixmap) = rendered else {
            let _ = event_tx.send(PreviewEvent::Failed(format!(
                "Could not render page {} preview",
                request.page
            )));
            return;
        };

        let image = egui::ColorImage::from_rgba_unmultiplied(
            [usize::from(pixmap.width()), usize::from(pixmap.height())],
            pixmap.data_as_u8_slice(),
        );
        if event_tx
            .send(PreviewEvent::Page {
                page: request.page,
                size: request.size,
                image,
            })
            .is_err()
        {
            return;
        }
    }
}
