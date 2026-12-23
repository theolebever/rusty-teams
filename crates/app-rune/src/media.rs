//! Message images and file cards, using the core's authenticated image cache.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::ui::text;
use rune::*;
use teams_core::{FileCard, FileReference, ImageRef, UploadedFile};

use crate::bridge::Shared;
use crate::types::Update;
use crate::types::{Actions, SendTarget};
use crate::ui::UiState;

const KEEP_RECENT: Duration = Duration::from_secs(10);
const PREVIEW_EDGE: u32 = 720;
/// Failed image keys only suppress another request until the next load; they need no history.
const MAX_IMAGE_ERRORS: usize = 256;
pub type Preview = (u32, u32, Vec<u8>);

fn preview(bytes: &[u8]) -> Option<Preview> {
    let format = ::image::guess_format(bytes).ok()?;
    if !matches!(
        format,
        ::image::ImageFormat::Jpeg | ::image::ImageFormat::Png
    ) {
        return None;
    }
    if format == ::image::ImageFormat::Png
        && ::image::codecs::png::PngDecoder::new(std::io::Cursor::new(bytes))
            .ok()?
            .is_apng()
            .ok()?
    {
        return None;
    }
    let reader = || ::image::ImageReader::with_format(std::io::Cursor::new(bytes), format);
    let (width, height) = reader().into_dimensions().ok()?;
    if width.max(height) <= PREVIEW_EDGE {
        return None;
    }
    let image = reader()
        .decode()
        .ok()?
        .thumbnail(PREVIEW_EDGE, PREVIEW_EDGE)
        .into_rgba8();
    Some((image.width(), image.height(), image.into_raw()))
}

pub fn load_image(shared: Arc<Shared>, image: ImageRef) {
    let Some(engine) = shared.engine() else {
        return;
    };
    app_backend::runtime::handle().spawn(async move {
        let key = image.key().to_owned();
        match engine.fetch_image(&image).await {
            Ok(_) => {
                if let Some(stored) = engine.image(&key) {
                    let bytes = stored.bytes;
                    let prepared = tokio::task::spawn_blocking(move || {
                        let preview = preview(&bytes);
                        (bytes, preview)
                    })
                    .await;
                    match prepared {
                        Ok((bytes, preview)) => shared.publish(Update::ImagePreview {
                            key,
                            bytes,
                            preview,
                        }),
                        Err(error) => shared.publish(Update::ImageFailed {
                            key,
                            error: error.to_string(),
                        }),
                    }
                }
            }
            Err(error) => shared.publish(Update::ImageFailed {
                key,
                error: error.to_string(),
            }),
        }
    });
}

pub fn download_file(shared: Arc<Shared>, url: String, destination: PathBuf) {
    if !is_web_url(&url) {
        shared.publish(Update::Status("Invalid attachment URL".into()));
        return;
    }
    let Some(engine) = shared.engine() else {
        shared.publish(Update::Status("Not connected yet".into()));
        return;
    };
    app_backend::runtime::handle().spawn(async move {
        let result: Result<(), String> = async {
            use std::io::Write;
            let directory = destination
                .parent()
                .filter(|path| !path.as_os_str().is_empty())
                .unwrap_or_else(|| std::path::Path::new("."));
            let mut temporary =
                tempfile::NamedTempFile::new_in(directory).map_err(|error| error.to_string())?;
            engine
                .download_file(&url, |bytes| temporary.write_all(bytes), |_| {})
                .await
                .map_err(|error| error.to_string())?;
            temporary
                .as_file()
                .sync_all()
                .map_err(|error| error.to_string())?;
            temporary
                .persist(&destination)
                .map_err(|error| error.to_string())?;
            Ok(())
        }
        .await;
        shared.publish(Update::Status(match result {
            Ok(()) => format!("Saved {}", destination.display()),
            Err(error) => format!("Could not save attachment: {error}"),
        }));
    });
}

pub fn upload_file(shared: Arc<Shared>, target: SendTarget, path: PathBuf) {
    if shared.read_only {
        return;
    }
    let Some(engine) = shared.engine() else {
        shared.publish(Update::Attachment {
            target,
            path,
            result: Err("Not connected yet".into()),
        });
        return;
    };
    app_backend::runtime::handle().spawn(async move {
        let result: Result<UploadedFile, String> = async {
            let file_name = path
                .file_name()
                .and_then(|value| value.to_str())
                .ok_or_else(|| "Invalid file name".to_owned())?
                .to_owned();
            let read_path = path.clone();
            let bytes = tokio::task::spawn_blocking(move || std::fs::read(read_path))
                .await
                .map_err(|error| error.to_string())?
                .map_err(|error| error.to_string())?;
            let uploaded = engine
                .upload_attachment_file(&target.conversation_id, &file_name, &bytes, |_| {})
                .await
                .map_err(|error| error.to_string())?;
            if let Err(error) = engine
                .share_attachment(&target.conversation_id, &uploaded)
                .await
            {
                if let Err(cleanup) = engine.discard_attachment(&uploaded).await {
                    return Err(format!(
                        "{error}; uploaded file could not be removed: {cleanup}"
                    ));
                }
                return Err(error.to_string());
            }
            Ok(uploaded)
        }
        .await;
        shared.publish(Update::Attachment {
            target,
            path,
            result,
        });
    });
}

pub fn discard_attachment(shared: Arc<Shared>, uploaded: UploadedFile) {
    if shared.read_only {
        return;
    }
    let Some(engine) = shared.engine() else {
        return;
    };
    app_backend::runtime::handle().spawn(async move {
        if let Err(error) = engine.discard_attachment(&uploaded).await {
            shared.publish(Update::Status(format!(
                "Could not remove uploaded attachment: {error}"
            )));
        }
    });
}

struct Attachment {
    path: Option<PathBuf>,
    name: String,
    reference: Option<FileReference>,
    uploaded: Option<UploadedFile>,
    error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Content {
    pub rich: crate::rich_text::Rich,
    pub audio: Vec<crate::voice::Clip>,
    pub images: Vec<ImageRef>,
    pub files: Vec<FileCard>,
}

impl Content {
    pub fn from_record(record: &store::MessageRecord) -> Self {
        if record.deleted {
            return Self::default();
        }
        Self {
            rich: crate::rich_text::Rich::from_record(record),
            audio: crate::voice::clips(record),
            images: teams_core::images(record),
            files: teams_core::files(record),
        }
    }
}

struct Watched {
    images: Vec<ImageRef>,
    visible: bool,
    render: u64,
}

pub fn watch<A: Actions + 'static>(
    s: &UiState<A>,
    owner: &str,
    images: Vec<ImageRef>,
    element: El,
) -> El {
    let owner = format!(
        "{}:{}:{owner}",
        s.selected.as_deref().unwrap_or_default(),
        s.shared_open
    );
    let mut watched = s.media.watched.borrow_mut();
    let entry = watched.entry(owner.clone()).or_insert_with(|| Watched {
        images: Vec::new(),
        visible: false,
        render: s.media.render.get(),
    });
    entry.images = images;
    entry.render = s.media.render.get();
    element.on_visible(move |s: &mut UiState<A>, on, _| s.media.visibility(&owner, on, &s.actions))
}

pub struct MediaState {
    pub video: crate::video::State,
    pub voice: crate::voice::State,
    cache: ImageCache,
    /// The app icon the title bar draws.
    logo: Image,
    pub images: HashMap<String, Image>,
    originals: HashMap<String, Vec<u8>>,
    sizes: HashMap<String, usize>,
    shown: RefCell<HashMap<String, Instant>>,
    viewer_image: Option<Image>,
    watched: RefCell<HashMap<String, Watched>>,
    render: Cell<u64>,
    evicted: HashSet<String>,
    /// Asked of the bridge and not answered yet, so a view shown again does not ask twice.
    requested: HashSet<String>,
    pub errors: HashMap<String, String>,
    /// Cache key and alt text of the image open in the full-window viewer.
    pub viewer: Option<(String, String)>,
    pub viewer_state: crate::image_viewer::State,
    pub clipboard_image: Option<Vec<u8>>,
    attachments: HashMap<SendTarget, Vec<Attachment>>,
    /// Chats that got another id, old to new, for uploads that end after the change.
    rekeyed: HashMap<String, String>,
}

impl Default for MediaState {
    fn default() -> Self {
        let cache = ImageCache::new(Arc::new(|| {
            if let Some(wake) = crate::WAKER.get() {
                wake();
            }
        }));
        Self {
            video: Default::default(),
            voice: Default::default(),
            logo: cache.load(app_backend::appearance::AppIcon::RustyTeams.png()),
            cache,
            images: HashMap::new(),
            originals: HashMap::new(),
            sizes: HashMap::new(),
            shown: RefCell::new(HashMap::new()),
            viewer_image: None,
            watched: RefCell::new(HashMap::new()),
            render: Cell::new(0),
            evicted: HashSet::new(),
            requested: HashSet::new(),
            errors: HashMap::new(),
            viewer: None,
            viewer_state: Default::default(),
            clipboard_image: None,
            attachments: HashMap::new(),
            rekeyed: HashMap::new(),
        }
    }
}

impl MediaState {
    pub fn logo(&self) -> &Image {
        &self.logo
    }

    pub fn loaded(&mut self, key: String, bytes: Vec<u8>) {
        self.loaded_preview(key, bytes, None);
    }

    pub fn loaded_preview(&mut self, key: String, bytes: Vec<u8>, preview: Option<Preview>) {
        self.evicted.remove(&key);
        self.errors.remove(&key);
        self.requested.remove(&key);
        let (image, size) = if let Some((width, height, rgba)) = preview {
            let size = rgba.len().saturating_mul(4) / 3 + bytes.len();
            self.originals.insert(key.clone(), bytes);
            (self.cache.rgba(width, height, rgba), size)
        } else {
            let dimensions = ::image::ImageReader::new(std::io::Cursor::new(&bytes))
                .with_guessed_format()
                .ok()
                .and_then(|reader| reader.into_dimensions().ok());
            // shortcut: animated costs cover the first frame, use decoder frame accounting for a hard animation budget.
            let size = dimensions
                .map_or(bytes.len(), |(w, h)| {
                    (w as usize).saturating_mul(h as usize).saturating_mul(16) / 3
                })
                .saturating_add(bytes.len().saturating_mul(2));
            if !key.starts_with("avatar:") {
                self.originals.insert(key.clone(), bytes.clone());
            }
            (self.cache.load(bytes), size)
        };
        self.shown.get_mut().insert(key.clone(), Instant::now());
        // shortcut: avatars remain outside the budget until the bridge supports republishing evicted photos.
        if !key.starts_with("avatar:") {
            self.sizes.insert(key.clone(), size);
        }
        self.images.insert(key, image);
        self.trim(Instant::now());
    }

    pub fn failed(&mut self, key: String, error: String) {
        self.requested.remove(&key);
        if !self.errors.contains_key(&key) && self.errors.len() >= MAX_IMAGE_ERRORS {
            self.errors.clear();
        }
        self.errors.insert(key, error);
    }

    pub fn image(&self, key: &str) -> Option<&Image> {
        self.images.get(key)
    }

    pub fn image_bytes(&self, key: &str) -> Option<&[u8]> {
        self.originals.get(key).map(Vec::as_slice)
    }

    pub fn begin_render(&self) {
        self.render.set(self.render.get().wrapping_add(1));
    }

    fn visibility<A: Actions>(&mut self, owner: &str, on: bool, actions: &A) {
        let Some(watched) = self.watched.get_mut().get_mut(owner) else {
            return;
        };
        watched.visible = on;
        for image in &watched.images {
            if let Some(shown) = self.shown.get_mut().get_mut(image.key()) {
                *shown = Instant::now();
            }
            let key = image.key();
            if on
                && !self.images.contains_key(key)
                && !self.errors.contains_key(key)
                && self.requested.insert(key.to_owned())
            {
                self.evicted.remove(key);
                actions.load_image(image.clone());
            }
        }
    }

    pub fn open_viewer(&mut self, key: String, alt: String) {
        self.viewer_state = Default::default();
        self.viewer_image = self
            .originals
            .get(&key)
            .map(|bytes| self.cache.load(bytes.clone()));
        self.viewer = Some((key, alt));
    }

    pub fn viewed_image(&self, key: &str) -> Option<&Image> {
        self.viewer_image.as_ref().or_else(|| self.image(key))
    }

    pub fn trim(&mut self, now: Instant) {
        if self.viewer.is_none() {
            self.viewer_image = None;
        }
        self.watched
            .get_mut()
            .retain(|_, watched| watched.render == self.render.get());
        // Anything off screen for `KEEP_RECENT` is dropped; scrolling back reloads it from the
        // disk cache. `sizes` lists the evictable keys (avatars are never evicted).
        if self.sizes.is_empty() {
            return;
        }
        let visible: HashSet<_> = self
            .watched
            .get_mut()
            .values()
            .filter(|watched| watched.visible)
            .flat_map(|watched| watched.images.iter().map(|image| image.key().to_owned()))
            .collect();
        let candidates: Vec<_> = self
            .shown
            .get_mut()
            .iter()
            .filter(|(key, shown)| {
                self.sizes.contains_key(*key)
                    && !visible.contains(*key)
                    && self
                        .viewer
                        .as_ref()
                        .is_none_or(|(viewed, _)| viewed != *key)
                    && now.saturating_duration_since(**shown) >= KEEP_RECENT
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in candidates {
            self.sizes.remove(&key);
            self.images.remove(&key);
            self.originals.remove(&key);
            self.shown.get_mut().remove(&key);
            self.evicted.insert(key);
        }
    }

    pub fn files(&self, target: &SendTarget) -> Vec<FileReference> {
        self.attachments
            .get(target)
            .into_iter()
            .flatten()
            .filter_map(|file| file.reference.clone())
            .collect()
    }

    pub fn is_uploading(&self, target: &SendTarget) -> bool {
        self.attachments
            .get(target)
            .into_iter()
            .flatten()
            .any(|file| file.reference.is_none())
    }

    pub fn clear(&mut self, target: &SendTarget) {
        self.attachments.remove(target);
    }

    /// Moves the attachments of a chat, uploading ones too, to its new id.
    pub fn rekey_chat(&mut self, old: &str, new: &str) {
        self.rekeyed.insert(old.to_owned(), new.to_owned());
        let targets: Vec<SendTarget> = self
            .attachments
            .keys()
            .filter(|target| target.conversation_id == old)
            .cloned()
            .collect();
        for target in targets {
            let files = self.attachments.remove(&target).unwrap_or_default();
            self.attachments
                .entry(self.current(&target))
                .or_default()
                .extend(files);
        }
    }

    /// `target` under the id its chat has now.
    fn current(&self, target: &SendTarget) -> SendTarget {
        let mut target = target.clone();
        // An id can change again; the length bounds a loop between two ids.
        for _ in 0..self.rekeyed.len() {
            let Some(new) = self.rekeyed.get(&target.conversation_id) else {
                break;
            };
            target.conversation_id.clone_from(new);
        }
        target
    }

    pub fn restore_files(&mut self, target: SendTarget, files: Vec<FileReference>) {
        let pending = self.attachments.entry(target).or_default();
        for reference in files {
            if pending.iter().any(|file| {
                file.reference
                    .as_ref()
                    .is_some_and(|file| file.attachment_id == reference.attachment_id)
            }) {
                continue;
            }
            // Delivery is uncertain after a failed send, so these files must never be deleted automatically.
            pending.push(Attachment {
                name: reference.name.clone(),
                reference: Some(reference),
                path: None,
                uploaded: None,
                error: None,
            });
        }
    }

    /// A cloud file waiting for its reference; it blocks sending like an upload does.
    pub fn attach_cloud(&mut self, target: SendTarget, name: String) {
        self.attachments
            .entry(target)
            .or_default()
            .push(Attachment {
                path: None,
                name,
                reference: None,
                uploaded: None,
                error: None,
            });
    }

    /// The answer for a pending cloud file. The file stays in OneDrive, so nothing is cleaned up when its draft is gone.
    pub fn cloud_attached(
        &mut self,
        target: &SendTarget,
        name: &str,
        result: Result<FileReference, String>,
    ) {
        let target = self.current(target);
        let pending = self.attachments.get_mut(&target).and_then(|files| {
            files.iter_mut().find(|file| {
                file.path.is_none()
                    && file.reference.is_none()
                    && file.error.is_none()
                    && file.name == name
            })
        });
        if let Some(file) = pending {
            match result {
                Ok(reference) => file.reference = Some(reference),
                Err(error) => file.error = Some(error),
            }
        }
    }

    /// Returns an upload to discard when its draft was removed while uploading.
    pub fn uploaded(
        &mut self,
        target: SendTarget,
        path: PathBuf,
        result: Result<UploadedFile, String>,
    ) -> Option<UploadedFile> {
        let target = self.current(&target);
        let pending = self.attachments.get_mut(&target).and_then(|files| {
            files
                .iter_mut()
                .find(|file| file.path.as_ref() == Some(&path))
        });
        match (pending, result) {
            (Some(file), Ok(uploaded)) => {
                file.reference = uploaded.reference();
                if file.reference.is_none() {
                    file.error = Some("Uploaded file has no attachment ID".into());
                }
                file.uploaded = Some(uploaded);
                None
            }
            (Some(file), Err(error)) => {
                file.error = Some(error);
                None
            }
            (None, uploaded) => uploaded.ok(),
        }
    }
}

/// Opens the file picker for `target`; the chosen file joins that draft's attachments.
pub fn open_picker<A: Actions + 'static>(
    target: &SendTarget,
) -> impl Fn(&mut UiState<A>, &mut Tx) + 'static {
    let select_target = target.clone();
    move |_: &mut UiState<A>, tx: &mut Tx| {
        let target = select_target.clone();
        tx.open_file(
            FileDialogOptions::default(),
            move |s: &mut UiState<A>, result, _| {
                if s.read_only {
                    return;
                }
                match result {
                    Ok(Some(path)) => {
                        let target = s.media.current(&target);
                        let pending = s.media.attachments.entry(target.clone()).or_default();
                        if pending.iter().any(|file| file.path.as_ref() == Some(&path)) {
                            return;
                        }
                        let name = path
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned();
                        pending.push(Attachment {
                            path: Some(path.clone()),
                            name,
                            reference: None,
                            uploaded: None,
                            error: None,
                        });
                        s.actions.upload_file(target, path);
                    }
                    Ok(None) => {}
                    Err(error) => s.status = error.to_string(),
                }
            },
        );
    }
}

pub fn attachments<A: Actions + 'static>(s: &UiState<A>, target: &SendTarget) -> El {
    let mut body = col().key("attachments").w_full().gap(4.0);
    for (index, file) in s
        .media
        .attachments
        .get(target)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let target = target.clone();
        let label = match (&file.reference, &file.error) {
            (_, Some(error)) => format!("{}: {error}", file.name),
            (None, None) if file.path.is_none() => format!("{}: Attaching…", file.name),
            (None, None) => format!("{}: Uploading…", file.name),
            (Some(_), None) => file.name.clone(),
        };
        body = body.child(
            row()
                .key(format!("attachment-{index}"))
                .w_full()
                .gap(8.0)
                .child(text(label).wrap().grow(1.0).min_w(0.0))
                .child(
                    row()
                        .key(format!("attachment-remove-{index}"))
                        .padding(6.0)
                        .on_press(move |s: &mut UiState<A>| {
                            if let Some(files) = s.media.attachments.get_mut(&target)
                                && index < files.len()
                                && let Some(uploaded) = files.remove(index).uploaded
                            {
                                s.actions.discard_attachment(uploaded);
                            }
                        })
                        .child(text("Remove")),
                ),
        );
    }
    body
}

pub fn view<A: Actions + 'static>(s: &UiState<A>, content: &Content, message_id: &str) -> El {
    let mut body = col().key(format!("media-{message_id}")).w_full().gap(6.0);
    for (index, clip) in content.audio.iter().enumerate() {
        body = body.child(crate::voice::view(
            s,
            clip,
            &format!("audio-{message_id}-{index}"),
        ));
    }
    for (index, image) in content.images.iter().enumerate() {
        let key = image.key().to_owned();
        let width = image
            .width
            .filter(|&width| width > 0)
            .unwrap_or(320)
            .min(400) as f32;
        let height = match (image.width, image.height) {
            (Some(w), Some(h)) if w > 0 && h > 0 => (width * h as f32 / w as f32).min(250.0),
            _ => 220.0,
        };
        let mut picture = col()
            .key(format!("image-{message_id}-{index}"))
            .w(width)
            .max_w(400.0)
            .h(height)
            .label(image.alt.clone().unwrap_or_else(|| "Message image".into()));
        let alt = image.alt.clone().unwrap_or_else(|| "Message image".into());
        match s.media.image(&key) {
            Some(image) if image.error().is_none() => {
                let viewed = (key.clone(), alt.clone());
                picture = picture
                    .pixels_fit(image.pixels(), SurfaceFit::Fit)
                    .on_press(move |s: &mut UiState<A>| {
                        s.media.open_viewer(viewed.0.clone(), viewed.1.clone())
                    });
            }
            _ => {
                let label = s
                    .media
                    .errors
                    .get(&key)
                    .cloned()
                    .unwrap_or_else(|| "Load image".into());
                let image = image.clone();
                picture = picture
                    .child(text(label).wrap())
                    .on_press(move |s: &mut UiState<A>| {
                        s.actions.load_image(image.clone());
                    });
            }
        }
        body = body.child(watch(
            s,
            &format!("image-{message_id}-{index}"),
            vec![image.clone()],
            picture,
        ));
    }
    for (index, file) in content.files.iter().enumerate() {
        if file.kind == teams_core::FileKind::Video && is_web_url(&file.open_url) {
            body = body.child(crate::video::view(
                s,
                &file.open_url,
                &file.name,
                &format!("video-{message_id}-{index}"),
            ));
        }
        let url = file.open_url.clone();
        let name = file.name.clone();
        let download_url = url.clone();
        let can_open = is_web_url(&url);
        let palette = app_backend::schemes::active_palette();
        let (badge, tint, kind_label) = file_badge(file.kind);
        let details = match file.size {
            Some(size) => format!(
                "{kind_label} · {}",
                app_backend::format::file_size_label(size)
            ),
            None => kind_label.to_owned(),
        };
        let mut line = row()
            .w_full()
            .gap(10.0)
            .padding(8.0)
            .center_y()
            .child(
                row()
                    .size(36.0, 36.0)
                    .radius(6.0)
                    .center()
                    .fill(crate::avatar::rgb(tint))
                    .child(
                        text(badge)
                            .font(crate::ui::ts(
                                if badge.len() > 2 { 10.0 } else { 14.0 },
                                700.0,
                            ))
                            .color(crate::avatar::rgb(0xFFFFFF)),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(name.clone())
                            .font(crate::ui::ts(13.0, 600.0))
                            .color(crate::avatar::rgb(palette.foreground))
                            .truncate(),
                    )
                    .child(
                        text(details)
                            .font(crate::ui::ts(11.0, 400.0))
                            .color(crate::avatar::rgb(palette.text_muted))
                            .truncate(),
                    ),
            );
        if can_open {
            line = line.child(crate::controls::button::<A>(
                &format!("file-open-{message_id}-{index}"),
                "Open",
                crate::controls::Variant::Secondary,
                crate::controls::Size::Sm,
                move |s: &mut UiState<A>, tx: &mut Tx| {
                    if let Err(error) = tx.open_url(&url) {
                        s.status = error.to_string();
                    }
                },
            ));
            // Loop components open in their web app and are not downloadable files.
            if file.kind != teams_core::FileKind::Loop {
                line = line.child(crate::controls::button::<A>(
                    &format!("file-save-{message_id}-{index}"),
                    "Save as",
                    crate::controls::Variant::Secondary,
                    crate::controls::Size::Sm,
                    move |_: &mut UiState<A>, tx: &mut Tx| {
                        let url = download_url.clone();
                        let file_name = PathBuf::from(&name)
                            .file_name()
                            .map(|value| value.to_string_lossy().into_owned());
                        tx.save_file(
                            FileDialogOptions {
                                file_name,
                                ..Default::default()
                            },
                            move |s: &mut UiState<A>, result, _| match result {
                                Ok(Some(path)) => s.actions.download_file(url, path),
                                Ok(None) => {}
                                Err(error) => s.status = error.to_string(),
                            },
                        );
                    },
                ));
            }
        }
        let mut card = col()
            .key(format!("file-{message_id}-{index}"))
            .w_full()
            .max_w(420.0)
            .radius(6.0)
            .fill(crate::avatar::rgb(palette.surface_raised))
            .clip_soft(0.0);
        // SharePoint renders a thumbnail for documents, images and videos; others keep the badge only.
        let preview = file
            .preview()
            .filter(|_| file.kind != teams_core::FileKind::Video);
        if let Some(thumbnail) = preview
            .as_ref()
            .and_then(|preview| s.media.image(preview.key()))
            .filter(|image| image.is_ready() && image.error().is_none())
        {
            card = card.child(
                el().key(format!("file-preview-{message_id}-{index}"))
                    .w_full()
                    .h(160.0)
                    .pixels_fit(thumbnail.pixels(), SurfaceFit::Fill),
            );
        }
        card = card.child(line);
        body = body.child(match preview {
            Some(preview) => watch(
                s,
                &format!("file-{message_id}-{index}"),
                vec![preview],
                card,
            ),
            None => card,
        });
    }
    let rich = &content.rich;
    if let Some(banner) = &rich.banner {
        body = body.child(crate::cards::banner(
            s,
            banner,
            &format!("banner-{message_id}"),
        ));
    }
    for (index, card) in rich.cards.iter().enumerate() {
        body = body.child(crate::cards::view(
            s,
            card,
            &format!("card-{message_id}-{index}"),
            message_id,
            index,
        ));
    }
    if let Some(preview) = &rich.preview {
        body = body.child(crate::link_preview::view(s, preview, message_id));
    }
    body
}

/// The badge text, its colour and the type's name for a file card.
fn file_badge(kind: teams_core::FileKind) -> (&'static str, u32, &'static str) {
    use teams_core::FileKind;
    match kind {
        FileKind::Word => ("W", 0x185ABD, "Word"),
        FileKind::Excel => ("X", 0x107C41, "Excel"),
        FileKind::PowerPoint => ("P", 0xC43E1C, "PowerPoint"),
        FileKind::Pdf => ("PDF", 0xD13438, "PDF"),
        FileKind::Image => ("IMG", 0x8764B8, "Image"),
        FileKind::Video => ("VID", 0x5C2D91, "Video"),
        FileKind::Archive => ("ZIP", 0x8A6D3B, "Archive"),
        FileKind::Loop => ("L", 0x4F52B2, "Loop"),
        FileKind::Other => ("FILE", 0x616161, "File"),
    }
}

fn is_web_url(value: &str) -> bool {
    value.starts_with("https://") || value.starts_with("http://")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        ::image::RgbaImage::new(width, height)
            .write_to(&mut bytes, ::image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn previews_limit_stills_and_viewer_keeps_the_original_resolution() {
        let bytes = png(1440, 960);
        let thumb = preview(&bytes).expect("large PNG has a thumbnail");
        assert_eq!((thumb.0, thumb.1), (720, 480));
        let mut state = MediaState::default();
        state.loaded_preview("large".into(), bytes, Some(thumb));
        assert_eq!(state.images["large"].wait().unwrap(), [720, 480]);
        state.open_viewer("large".into(), "Original".into());
        assert_eq!(
            state.viewed_image("large").unwrap().wait().unwrap(),
            [1440, 960]
        );
        assert!(preview(&png(32, 32)).is_none());
        let mut gif = std::io::Cursor::new(Vec::new());
        ::image::RgbaImage::new(800, 1)
            .write_to(&mut gif, ::image::ImageFormat::Gif)
            .unwrap();
        assert!(
            preview(&gif.into_inner()).is_none(),
            "animations must use Rune's original decoder"
        );
    }

    #[test]
    fn eviction_keeps_visible_recent_viewer_and_avatar_images() {
        let mut state = MediaState::default();
        for key in ["old", "visible", "recent", "viewer", "avatar:user"] {
            state.loaded(key.into(), png(1, 1));
        }
        let now = Instant::now();
        for key in ["old", "visible", "viewer", "avatar:user"] {
            state.shown.get_mut().insert(key.into(), now - KEEP_RECENT);
        }
        state.sizes.insert("old".into(), 1);
        state.watched.get_mut().insert(
            "visible-owner".into(),
            Watched {
                images: vec![crate::rich_text::remote("visible")],
                visible: true,
                render: 0,
            },
        );
        state.viewer = Some(("viewer".into(), String::new()));
        state.trim(now);
        assert!(!state.images.contains_key("old"));
        assert!(state.evicted.contains("old"));
        for key in ["visible", "recent", "viewer", "avatar:user"] {
            assert!(state.images.contains_key(key), "{key} must stay loaded");
        }
    }

    #[test]
    fn scrolling_an_evicted_message_into_view_reloads_it_once() {
        let image = ImageRef {
            id: "i".into(),
            url: "https://example.com/a.png".into(),
            width: None,
            height: None,
            alt: None,
        };
        let mut state = UiState::new(Recorder::default());
        state.messages.push(message(
            "m",
            Content {
                images: vec![image.clone()],
                ..Default::default()
            },
        ));
        state.media.loaded(image.key().into(), png(1, 1));
        state
            .media
            .shown
            .get_mut()
            .insert(image.key().into(), Instant::now() - KEEP_RECENT);
        state.media.sizes.insert(image.key().into(), 1);
        state.media.trim(Instant::now());
        state.media.watched.get_mut().insert(
            "owner".into(),
            Watched {
                images: vec![image],
                visible: false,
                render: 0,
            },
        );
        state.media.visibility("owner", true, &state.actions);
        state.media.visibility("owner", true, &state.actions);
        assert_eq!(
            state.actions.calls.borrow().as_slice(),
            ["load https://example.com/a.png"]
        );
    }

    #[test]
    fn refresh_preserves_visible_images_and_removed_owners_do_not_pin_them() {
        let mut state = UiState::new(Recorder::default());
        state.selected = Some("chat".into());
        let image = crate::rich_text::remote("https://example.com/a.png");
        state.media.loaded(image.key().into(), png(1, 1));
        state.media.sizes.insert(image.key().into(), 1);
        state
            .media
            .shown
            .get_mut()
            .insert(image.key().into(), Instant::now() - KEEP_RECENT);
        state.media.begin_render();
        let _ = watch(&state, "first", vec![image.clone()], col());
        let _ = watch(&state, "second", vec![image.clone()], col());
        state
            .media
            .visibility("chat:false:first", true, &state.actions);
        state
            .media
            .visibility("chat:false:second", true, &state.actions);
        state
            .media
            .visibility("chat:false:first", false, &state.actions);
        state.apply(Update::Messages {
            conversation_id: "chat".into(),
            rows: Vec::new(),
        });
        state.media.trim(Instant::now() + KEEP_RECENT);
        assert!(
            state.media.images.contains_key(image.key()),
            "second visible instance protects the same URL through refresh"
        );
        state.media.begin_render();
        state.media.trim(Instant::now() + KEEP_RECENT);
        assert!(
            !state.media.images.contains_key(image.key()),
            "unmounted owners receive no false event and must expire"
        );
    }

    #[test]
    fn nonvirtual_shared_and_channel_images_reload_after_scroll() {
        for channel in [false, true] {
            let mut rt = rt();
            let rows: Vec<_> = (0..8)
                .map(|index| {
                    message(
                        &format!("m{index}"),
                        Content {
                            images: vec![ImageRef {
                                id: format!("i{index}"),
                                url: format!("https://example.com/{index}.png"),
                                width: Some(400),
                                height: Some(250),
                                alt: None,
                            }],
                            ..Default::default()
                        },
                    )
                })
                .collect();
            rt.update(|s, _| {
                s.selected = Some("chat".into());
                s.shared_open = !channel;
                if channel {
                    s.teams = vec![crate::types::TeamRow {
                        id: "team".into(),
                        name: "Team".into(),
                        channels: vec![crate::types::ChannelRow {
                            id: "chat".into(),
                            name: "General".into(),
                            hidden: false,
                            unread: false,
                        }],
                    }];
                }
                s.apply(Update::Messages {
                    conversation_id: "chat".into(),
                    rows,
                });
                for index in 0..8 {
                    s.media
                        .loaded(format!("https://example.com/{index}.png"), png(1, 1));
                }
            });
            let scroll = if channel { "messages" } else { "shared" };
            rt.update(|_, tx| tx.scroll_to_y(scroll, 0.0));
            rt.frame(1.0);
            rt.frame(2.0);
            rt.frame(3.0);
            rt.update(|s, _| {
                for shown in s.media.shown.get_mut().values_mut() {
                    *shown = Instant::now() - KEEP_RECENT;
                }
                for size in s.media.sizes.values_mut() {
                    *size = 1;
                }
                s.media.trim(Instant::now());
                s.actions.calls.borrow_mut().clear();
            });
            assert!(
                !rt.state
                    .media
                    .images
                    .contains_key("https://example.com/7.png"),
                "offscreen image must be evictable, channel={channel}"
            );
            rt.update(|_, tx| tx.scroll_to_y(scroll, 10000.0));
            rt.frame(4.0);
            rt.frame(5.0);
            rt.frame(6.0);
            assert!(
                rt.state
                    .actions
                    .calls
                    .borrow()
                    .contains(&"load https://example.com/7.png".into()),
                "scroll must reload evicted nonvirtual image, channel={channel}"
            );
        }
    }

    #[test]
    fn image_only_messages_reserve_a_visible_image_box() {
        let mut rt = rt();
        let image = ImageRef {
            id: "gif".into(),
            url: "https://media0.giphy.com/media/test/giphy.gif".into(),
            width: Some(320),
            height: Some(200),
            alt: Some("Animated GIF".into()),
        };
        let mut row = message(
            "gif",
            Content {
                images: vec![image],
                files: vec![],
                ..Default::default()
            },
        );
        row.text.clear();
        show(&mut rt, row);
        let picture = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("image-gif-0"))
            .unwrap();
        assert!(
            picture.rect[2] >= 300.0,
            "image-only bubbles must not collapse: {:?}",
            picture.rect
        );
        assert_eq!(picture.rect[3], 200.0);
    }

    #[test]
    fn deleted_messages_do_not_keep_media_and_files_cannot_launch_local_programs() {
        let mut record = store::MessageRecord {
            body_html: "<img src=\"https://example.com/image.png\">".into(),
            ..Default::default()
        };
        assert_eq!(Content::from_record(&record).images.len(), 1);
        record.deleted = true;
        assert_eq!(Content::from_record(&record), Content::default());
        assert!(!is_web_url("file:///C:/Windows/notepad.exe"));
        assert!(!is_web_url("javascript:alert(1)"));
        assert!(is_web_url("https://example.com/file"));
    }

    #[test]
    fn restored_attachments_stay_with_their_thread_and_are_not_deleted_on_remove() {
        let root = SendTarget {
            conversation_id: "channel".into(),
            thread_root_id: None,
            channel: true,
        };
        let reply = SendTarget {
            thread_root_id: Some("post".into()),
            ..root.clone()
        };
        let reference = FileReference {
            attachment_id: "file".into(),
            content_url: "https://example.com/file".into(),
            name: "report.txt".into(),
        };
        let mut state = MediaState::default();
        state.restore_files(root.clone(), vec![reference.clone()]);
        state.restore_files(root.clone(), vec![reference.clone()]);
        assert_eq!(state.files(&root), vec![reference.clone()]);
        assert!(state.files(&reply).is_empty());
        state.restore_files(reply.clone(), vec![reference.clone()]);
        state.clear(&root);
        assert_eq!(state.files(&reply), vec![reference]);
        assert!(!state.is_uploading(&reply));
        assert!(
            state.attachments[&reply][0].uploaded.is_none(),
            "uncertain delivery must keep the shared file intact"
        );
    }

    #[derive(Default)]
    struct Recorder {
        calls: std::cell::RefCell<Vec<String>>,
    }

    impl Actions for Recorder {
        fn open(&self, _: &str) {}
        fn send(&self, _: SendTarget, _: String, _: Vec<teams_core::FileReference>) {}
        fn load_image(&self, image: ImageRef) {
            self.calls
                .borrow_mut()
                .push(format!("load {}", image.key()));
        }
    }

    fn rt() -> rune::Runtime<UiState<Recorder>> {
        let env = rune::Env {
            system_dark: false,
            scale: 1.0,
        };
        let mut rt = rune::Runtime::new(
            UiState::new(Recorder::default()),
            crate::ui::view::<Recorder>,
            (1000.0, 700.0),
            env,
        );
        rt.frame(0.0);
        rt
    }

    fn click(rt: &mut rune::Runtime<UiState<Recorder>>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no element {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    fn message(id: &str, media: Content) -> crate::types::MessageRow {
        crate::types::MessageRow {
            forwarded: false,
            importance: Default::default(),
            created_at: Default::default(),
            sender_id: None,
            system: false,
            id: id.into(),
            reply_to_id: None,
            deleted: false,
            can_delete: false,
            reactions: vec![],
            sender: "Ada".into(),
            when: "14:06".into(),
            text: "see attached".into(),
            mine: false,
            media,
        }
    }

    fn show(rt: &mut rune::Runtime<UiState<Recorder>>, row: crate::types::MessageRow) {
        rt.update(|s, _| {
            s.selected = Some("chat".into());
            s.apply(Update::Messages {
                conversation_id: "chat".into(),
                rows: vec![row],
            });
        });
        rt.frame(1.0 / 60.0);
        // Images load once layout reports them visible, which lands on the next frame.
        rt.frame(2.0 / 60.0);
    }

    #[test]
    fn images_load_once_visible_and_a_failed_one_retries_on_click() {
        let mut rt = rt();
        let image = ImageRef {
            id: "i".into(),
            url: "https://example.com/a.png".into(),
            width: None,
            height: None,
            alt: None,
        };
        show(
            &mut rt,
            message(
                "m",
                Content {
                    images: vec![image.clone()],
                    files: vec![],
                    ..Default::default()
                },
            ),
        );
        assert_eq!(
            rt.state.actions.calls.borrow().as_slice(),
            ["load https://example.com/a.png"]
        );
        rt.update(|s, _| {
            s.apply(Update::ImageFailed {
                key: image.key().into(),
                error: "offline".into(),
            })
        });
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.actions.calls.borrow().len(),
            1,
            "a failed image is not re-requested on every update"
        );
        click(&mut rt, "image-m-0");
        assert_eq!(rt.state.actions.calls.borrow().len(), 2);
    }

    #[test]
    fn file_chips_open_web_links_and_save_only_downloadable_files() {
        let mut rt = rt();
        let card = |name: &str, kind, open_url: &str| teams_core::FileCard {
            name: name.into(),
            kind,
            content_type: None,
            size: None,
            open_url: open_url.into(),
        };
        let files = vec![
            card(
                "plan.docx",
                teams_core::FileKind::Word,
                "https://contoso.sharepoint.com/plan.docx",
            ),
            card(
                "Loop page",
                teams_core::FileKind::Loop,
                "https://loop.microsoft.com/page",
            ),
            card(
                "tool.exe",
                teams_core::FileKind::Other,
                "file:///C:/Windows/notepad.exe",
            ),
        ];
        show(
            &mut rt,
            message(
                "m",
                Content {
                    images: vec![],
                    files,
                    ..Default::default()
                },
            ),
        );
        assert!(rt.find("file-open-m-0").is_some() && rt.find("file-save-m-0").is_some());
        assert!(
            rt.find("file-open-m-1").is_some(),
            "loop components open in the web app"
        );
        assert!(
            rt.find("file-save-m-1").is_none(),
            "loop components are not downloadable"
        );
        assert!(
            rt.find("file-open-m-2").is_none(),
            "local paths never get an open action"
        );
        assert!(rt.find("file-save-m-2").is_none());
    }

    #[test]
    fn clicking_a_loaded_image_opens_the_viewer_and_escape_closes_it() {
        let mut png = std::io::Cursor::new(Vec::new());
        ::image::RgbaImage::new(1, 1)
            .write_to(&mut png, ::image::ImageFormat::Png)
            .expect("encode test image");
        let mut rt = rt();
        let image = ImageRef {
            id: "i".into(),
            url: "https://example.com/a.png".into(),
            width: Some(100),
            height: Some(100),
            alt: None,
        };
        show(
            &mut rt,
            message(
                "m",
                Content {
                    images: vec![image.clone()],
                    ..Default::default()
                },
            ),
        );
        rt.update(|s, _| {
            s.apply(Update::Image {
                key: image.key().into(),
                bytes: png.into_inner(),
            })
        });
        rt.frame(1.0 / 60.0);
        click(&mut rt, "image-m-0");
        assert!(rt.state.media.viewer.is_some() && rt.find("image-viewer").is_some());
        rt.key(rune::KeyEvent {
            key: rune::Key::Escape,
            mods: Default::default(),
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.media.viewer.is_none() && rt.find("image-viewer").is_none());
    }

    #[test]
    fn link_previews_and_banners_render_under_the_message() {
        let mut rt = rt();
        let preview = teams_core::LinkPreview {
            url: "https://example.com/post".into(),
            title: Some("A post".into()),
            description: None,
            image_url: None,
            image_width: None,
            image_height: None,
        };
        let banner = teams_core::AnnouncementBanner {
            title: "Big news".into(),
            background: teams_core::BannerBackground::Color("rose".into()),
        };
        let rich = crate::rich_text::Rich {
            preview: Some(preview),
            banner: Some(banner),
            ..Default::default()
        };
        show(
            &mut rt,
            message(
                "m",
                Content {
                    rich,
                    ..Default::default()
                },
            ),
        );
        assert!(rt.find("link-preview-m").is_some() && rt.find("banner-m").is_some());
    }
}
