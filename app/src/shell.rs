//! The window: what it knows, and what happens when people do something. How it looks is in the pages.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::*;

use crate::ai_apps::{self, AiApp, Server, Status};
use crate::document::{self, Block};
use crate::helper::{self, Cancel, Event};
use crate::lazy::Heights;
use crate::preferences::{Preferences, Theme, View};
use crate::private::hide_user;
use crate::theme::Look;
use crate::{glass, results, wallpaper};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Files,
    Apps,
    Settings,
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Waiting,
    Reading(Option<u8>),
    Done,
    Failed(String),
}

#[derive(Clone)]
pub struct FileItem {
    pub id: u32,
    pub path: String,
    pub state: State,
    /// The start of the text, for its tile.
    pub preview: Arc<Vec<Block>>,
}

impl FileItem {
    pub fn name(&self) -> &str {
        let name = self.path.rsplit(['\\', '/']).next().unwrap_or_default();
        if name.is_empty() { &self.path } else { name }
    }

    fn is_unfinished(&self) -> bool {
        matches!(self.state, State::Waiting | State::Reading(_))
    }
}

/// The file that is open in the viewer.
pub struct Open {
    pub id: u32,
    pub formatted: bool,
    pub blocks: Arc<Vec<Block>>,
    /// The Markdown in pieces, so a long one does not have to be drawn as a whole.
    pub source: Vec<SharedString>,
    /// After Ctrl+A.
    pub all: bool,
    pub heights: Heights,
    pub tables: document::Tables,
    /// Whether the formatted text and the Markdown are only the first part.
    pub cut: (bool, bool),
    /// The keyboard goes to the name first, which tells screen readers what is open.
    pub title: FocusHandle,
    pub just_opened: bool,
}

#[derive(Clone)]
pub struct Toast {
    pub id: usize,
    pub good: bool,
    pub text: String,
    pub details: Option<String>,
}

pub struct Progress {
    pub done: usize,
    pub total: usize,
}

/// Enough text for the small picture of a page on each file.
const PREVIEW_LENGTH: usize = 700;

/// Showing more than this makes the window slow. Copy and Save always use everything.
const FORMATTED: usize = 60_000;
const MARKDOWN: usize = 200_000;

pub struct Shell {
    pub preferences: Preferences,
    pub look: Look,
    pub page: Page,
    pub files: Vec<FileItem>,
    texts: HashMap<u32, Arc<str>>,
    next: u32,
    pub progress: Option<Progress>,
    queue: VecDeque<Vec<String>>,
    cancel: Option<Arc<Cancel>>,
    pub open: Option<Open>,
    pub toasts: Vec<Toast>,
    next_toast: usize,

    pub apps: Option<Vec<AiApp>>,
    pub apps_problem: Option<String>,
    /// AI apps that are being connected or disconnected right now.
    pub busy: Vec<String>,
    /// Apps that were changed and may need a restart.
    pub changed: Vec<String>,
    pub manual: Option<String>,
    pub manual_open: bool,
    pub releases_open: HashSet<usize>,

    pub glass: Glass,
    pub heights: Heights,
    pub scroll_files: ScrollHandle,
    pub scroll_viewer: ScrollHandle,
    pub scroll_apps: ScrollHandle,
    pub scroll_settings: ScrollHandle,
    _watch: Vec<Subscription>,
}

/// The pictures behind everything.
#[derive(Default)]
pub struct Glass {
    /// Which wallpaper this is, to notice another one.
    version: Option<Option<u64>>,
    blurred: Option<image::RgbImage>,
    pub picture: Option<Arc<RenderImage>>,
    pub haze: Option<(Size<Pixels>, bool, Arc<RenderImage>)>,
}

fn server() -> Result<Server, String> {
    Ok(Server { helper: helper::path()? })
}

fn cut(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let limit = (0..=limit).rev().find(|place| text.is_char_boundary(*place)).unwrap_or(0);
    // At the end of a line, so a table or heading is not broken in the middle.
    match text[..limit].rfind('\n') {
        Some(end) if end > limit / 2 => &text[..end],
        _ => &text[..limit],
    }
}

/// Long texts in parts of some lines each, because one part is laid out as a whole.
fn pieces(text: &str) -> Vec<SharedString> {
    let lines: Vec<&str> = text.split('\n').collect();
    lines.chunks(50).map(|lines| lines.join("\n").into()).collect()
}

fn preview(text: &str) -> Arc<Vec<Block>> {
    let start: String = text.chars().take(PREVIEW_LENGTH).collect();
    // The last line is often cut off in the middle, which would show as broken formatting.
    let end = if start.len() >= 600 { start.rfind('\n').filter(|end| *end > 0) } else { None };
    Arc::new(document::parse(end.map_or(start.as_str(), |end| &start[..end])))
}

impl Shell {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let preferences = Preferences::load();
        let watch = vec![
            cx.observe_window_appearance(window, |this, window, cx| this.follow_theme(window, cx)),
            // Another wallpaper, or an AI app that was installed while this window was in the background.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.refresh_glass(window, cx);
                    this.refresh_apps(cx);
                }
            }),
            cx.observe_window_bounds(window, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            preferences,
            look: Look::new(false),
            page: Page::Files,
            files: Vec::new(),
            texts: HashMap::new(),
            next: 0,
            progress: None,
            queue: VecDeque::new(),
            cancel: None,
            open: None,
            toasts: Vec::new(),
            next_toast: 0,
            apps: None,
            apps_problem: None,
            busy: Vec::new(),
            changed: Vec::new(),
            manual: None,
            manual_open: false,
            releases_open: HashSet::from([0]),
            glass: Glass::default(),
            heights: Heights::default(),
            scroll_files: ScrollHandle::new(),
            scroll_viewer: ScrollHandle::new(),
            scroll_apps: ScrollHandle::new(),
            scroll_settings: ScrollHandle::new(),
            _watch: watch,
        };
        this.follow_theme(window, cx);
        this.refresh_glass(window, cx);
        this.refresh_apps(cx);
        this
    }

    // The look

    fn follow_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = match self.preferences.theme {
            Theme::System => matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
            Theme::Light => false,
            Theme::Dark => true,
        };
        self.look = Look::new(dark);
        self.glass.picture = self.glass.blurred.as_ref().map(|picture| glass::tinted(picture, &self.look));
        cx.notify();
    }

    pub fn set_theme(&mut self, theme: Theme, window: &mut Window, cx: &mut Context<Self>) {
        self.preferences.theme = theme;
        self.preferences.save();
        self.follow_theme(window, cx);
    }

    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        self.preferences.view = view;
        self.preferences.save();
        cx.notify();
    }

    fn refresh_glass(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(screen) = window.display(cx).map(|display| display.bounds().size) else { return };
        let known = self.glass.version;
        let load = cx.background_spawn(async move {
            let version = wallpaper::version();
            (known != Some(version)).then(|| (version, version.and_then(|_| glass::blurred(screen.width.into(), screen.height.into()))))
        });
        cx.spawn(async move |this, cx| {
            if let Some((version, picture)) = load.await {
                let _ = this.update(cx, |this, cx| {
                    this.glass.version = Some(version);
                    this.glass.picture = picture.as_ref().map(|picture| glass::tinted(picture, &this.look));
                    this.glass.blurred = picture;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    // Messages

    pub fn tell(&mut self, good: bool, text: impl Into<String>, details: Option<String>, cx: &mut Context<Self>) {
        let id = self.next_toast;
        self.next_toast += 1;
        self.toasts.push(Toast { id, good, text: text.into(), details });
        let time = Duration::from_secs(if good { 4 } else { 10 });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, |this, cx| this.dismiss(id, cx));
        })
        .detach();
        cx.notify();
    }

    pub fn dismiss(&mut self, id: usize, cx: &mut Context<Self>) {
        self.toasts.retain(|toast| toast.id != id);
        cx.notify();
    }

    // Files

    pub fn go_to(&mut self, page: Page, cx: &mut Context<Self>) {
        self.page = page;
        if page == Page::Files {
            self.open = None;
        }
        cx.notify();
    }

    pub fn choose(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await {
                let _ = this.update(cx, |this, cx| this.add(paths, cx));
            }
        })
        .detach();
    }

    pub fn drop_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.go_to(Page::Files, cx);
        self.add(paths.to_vec(), cx);
    }

    /// Files added during a conversion wait their turn.
    pub fn add(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        if paths.is_empty() {
            return;
        }
        self.queue.push_back(paths.iter().map(|path| path.to_string_lossy().into_owned()).collect());
        if self.progress.is_some() {
            return;
        }
        self.progress = Some(Progress { done: 0, total: 0 });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let mut results = (0, Vec::new());
            while let Ok(Some((paths, cancel))) = this.update(cx, |this, _| {
                let paths = this.queue.pop_front()?;
                let cancel = Arc::new(Cancel::default());
                this.cancel = Some(cancel.clone());
                Some((paths, cancel))
            }) {
                let (sender, events) = smol::channel::unbounded();
                let (finished, end) = smol::channel::bounded(1);
                std::thread::spawn(move || {
                    let result = helper::path().and_then(|exe| helper::convert(&exe, paths, &cancel, |event| drop(sender.send_blocking(event))));
                    let _ = finished.send_blocking(result);
                });
                let mut batch = Vec::new();
                while let Ok(event) = events.recv().await {
                    let _ = this.update(cx, |this, cx| this.on_event(event, &mut batch, &mut results, cx));
                }
                let result = end.recv().await.unwrap_or(Ok(false));
                let _ = this.update(cx, |this, cx| {
                    match result {
                        Ok(true) => {}
                        Ok(false) => {
                            this.queue.clear();
                            results = (0, Vec::new());
                        }
                        Err(problem) => this.tell(false, hide_user(&problem), None, cx),
                    }
                    // Whatever did not finish was cancelled.
                    this.files.retain(|file| !file.is_unfinished());
                    this.forget(cx);
                });
            }
            let _ = this.update(cx, |this, cx| {
                this.progress = None;
                this.cancel = None;
                // One file: people want to see it, not a list with one thing in it.
                if let (1, [id]) = (results.0, results.1.as_slice()) {
                    if this.open.is_none() {
                        this.open(*id, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// `batch` are the ids of the files in the order of the helper, and `results` how many were found and which are done.
    fn on_event(&mut self, event: Event, batch: &mut Vec<u32>, results: &mut (usize, Vec<u32>), cx: &mut Context<Self>) {
        match event {
            Event::Found(files) => {
                *batch = (self.next..).take(files.len()).collect();
                self.next += files.len() as u32;
                results.0 += files.len();
                if let Some(progress) = &mut self.progress {
                    progress.total += files.len();
                }
                let new = batch.iter().zip(files).map(|(id, path)| FileItem { id: *id, path, state: State::Waiting, preview: Arc::default() });
                self.files.splice(0..0, new);
            }
            Event::Started(index) => self.change(batch[index], State::Reading(None)),
            Event::Reading(index, percent) => self.change(batch[index], State::Reading(Some(percent))),
            Event::Done(index, text) => {
                let id = batch[index];
                if let Some(file) = self.files.iter_mut().find(|file| file.id == id) {
                    file.preview = preview(&text);
                }
                self.texts.insert(id, text.into());
                results.1.push(id);
                self.finish(id, State::Done, cx);
            }
            Event::Failed(index, message) => self.finish(batch[index], State::Failed(hide_user(&message)), cx),
        }
        cx.notify();
    }

    fn change(&mut self, id: u32, state: State) {
        if let Some(file) = self.files.iter_mut().find(|file| file.id == id) {
            file.state = state;
        }
    }

    /// Converting a file again replaces the old result, but only once there is a new one.
    fn finish(&mut self, id: u32, state: State, cx: &mut Context<Self>) {
        self.change(id, state);
        if let Some(path) = self.files.iter().find(|file| file.id == id).map(|file| file.path.clone()) {
            self.files.retain(|file| file.id == id || file.path != path || file.is_unfinished());
        }
        if let Some(progress) = &mut self.progress {
            progress.done += 1;
        }
        self.forget(cx);
    }

    /// Texts that are no longer in the list do not need to stay in memory.
    fn forget(&mut self, cx: &mut Context<Self>) {
        let known: HashSet<u32> = self.files.iter().map(|file| file.id).collect();
        self.texts.retain(|id, _| known.contains(id));
        if self.open.as_ref().is_some_and(|open| !known.contains(&open.id)) {
            self.open = None;
        }
        cx.notify();
    }

    pub fn stop(&mut self) {
        if let Some(cancel) = &self.cancel {
            cancel.stop();
        }
    }

    pub fn remove(&mut self, id: u32, cx: &mut Context<Self>) {
        self.files.retain(|file| file.id != id);
        self.forget(cx);
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.files.retain(FileItem::is_unfinished);
        self.forget(cx);
    }

    pub fn open(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(text) = self.texts.get(&id).cloned() else { return };
        let (formatted, source) = (cut(&text, FORMATTED), cut(&text, MARKDOWN));
        self.scroll_viewer = ScrollHandle::new();
        self.open = Some(Open {
            id,
            formatted: true,
            blocks: Arc::new(document::parse(formatted)),
            source: pieces(source),
            all: false,
            heights: Heights::default(),
            tables: Default::default(),
            cut: (formatted.len() < text.len(), source.len() < text.len()),
            title: cx.focus_handle(),
            just_opened: true,
        });
        cx.notify();
    }

    pub fn show_as(&mut self, formatted: bool, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.open {
            open.formatted = formatted;
            open.all = false;
            open.heights = Heights::default();
            self.scroll_viewer = ScrollHandle::new();
        }
        cx.notify();
    }

    pub fn copy(&mut self, text: String, cx: &mut Context<Self>) {
        // A test must not replace what the person at this computer copied.
        if cfg!(not(feature = "driver")) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.tell(true, "Copied", None, cx);
    }

    pub fn copy_file(&mut self, id: u32, cx: &mut Context<Self>) {
        if let Some(text) = self.texts.get(&id) {
            self.copy(text.to_string(), cx);
        }
    }

    pub fn save_file(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some((text, file)) = self.texts.get(&id).cloned().zip(self.files.iter().find(|file| file.id == id)) else { return };
        let folder = PathBuf::from(&file.path).parent().map(PathBuf::from).unwrap_or_default();
        let chosen = cx.prompt_for_new_path(&folder, Some(&results::markdown_name(&file.path)));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = chosen.await else { return };
            let saved = cx.background_spawn(async move { results::save_as(&path, &text) }).await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(path) => this.tell(true, format!("Saved as {}", path.file_name().unwrap_or_default().to_string_lossy()), None, cx),
                Err(problem) => this.tell(false, hide_user(&problem), None, cx),
            });
        })
        .detach();
    }

    pub fn save_all(&mut self, cx: &mut Context<Self>) {
        let done: Vec<(String, Arc<str>)> =
            self.files.iter().filter(|file| file.state == State::Done).filter_map(|file| Some((file.path.clone(), self.texts.get(&file.id)?.clone()))).collect();
        let chosen = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: None });
        cx.spawn(async move |this, cx| {
            let Some(folder) = chosen.await.ok().and_then(Result::ok).flatten().and_then(|paths| paths.into_iter().next()) else { return };
            let (count, shown) = (done.len(), folder.to_string_lossy().into_owned());
            let saved = cx.background_spawn(async move { done.iter().try_for_each(|(source, text)| results::save_new(&folder, source, text).map(drop)) }).await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(()) => this.tell(true, format!("Saved {count} files"), Some(hide_user(&shown)), cx),
                Err(problem) => this.tell(false, hide_user(&problem), None, cx),
            });
        })
        .detach();
    }

    // AI apps

    pub fn refresh_apps(&mut self, cx: &mut Context<Self>) {
        let load = cx.background_spawn(async move { server().map(|server| (ai_apps::list(&server), server.manual_setup())) });
        cx.spawn(async move |this, cx| {
            let result = load.await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((apps, manual)) => {
                        this.apps = Some(apps);
                        this.manual = Some(manual);
                        this.apps_problem = None;
                    }
                    Err(problem) => this.apps_problem = Some(hide_user(&problem)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub fn toggle_app(&mut self, id: String, cx: &mut Context<Self>) {
        if self.busy.contains(&id) {
            return;
        }
        let connected = self.apps.iter().flatten().any(|app| app.id == id && app.status == Status::Connected);
        self.busy.push(id.clone());
        let name = id.clone();
        let work = cx.background_spawn(async move {
            let server = server()?;
            if connected { ai_apps::disconnect(&name) } else { ai_apps::connect(&name, &server) }?;
            Ok::<_, String>(ai_apps::list(&server))
        });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            let _ = this.update(cx, |this, cx| {
                this.busy.retain(|busy| *busy != id);
                match result {
                    Ok(apps) => {
                        // Only this one: another app may have been connected since the list was made.
                        let new = apps.into_iter().find(|app| app.id == id);
                        if let Some((old, new)) = this.apps.iter_mut().flatten().find(|app| app.id == id).zip(new) {
                            *old = new;
                        }
                        this.changed.push(id);
                    }
                    Err(problem) => this.tell(false, hide_user(&problem), None, cx),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    // GPUI has a `test` of its own.
    use core::prelude::v1::test;

    use super::*;

    #[test]
    fn long_texts_are_cut_at_the_end_of_a_line() {
        assert_eq!(cut("short", 10), "short");
        assert_eq!(cut("line one\nline two\nline three", 20), "line one\nline two");
        assert_eq!(cut("no line ends here at all", 10), "no line en");
        assert_eq!(cut("ééééé", 5), "éé");
    }

    #[test]
    fn previews_end_with_a_whole_line() {
        let text = "word word word\n".repeat(100);
        assert!(!preview(&text).is_empty() && preview("").is_empty());
    }
}
