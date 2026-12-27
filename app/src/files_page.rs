//! The Files page: nothing added yet, a list, tiles, and one document.

use gpui_kit::base::TextSelection;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::document::{self, NORMAL, Select, TINY};
use crate::preferences::View;
use crate::private::hide_user;
use crate::ringed::{Ringed, ringed};
use crate::shell::{FileItem, Shell, State};
use crate::theme::{Look, MONO, TIGHTER, TextLook, WIDE, r, shadow, type_colour};
use crate::widgets::{BAR, Kind, button, dot, gutter, heading, icon, label, once, progress, scrollbar, sized_button, scrolling_page, scrolling, small_button};

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

impl Shell {
    fn does(cx: &mut Context<Self>, action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> Handler {
        let shell = cx.weak_entity();
        Box::new(once(move |window, cx| drop(shell.update(cx, |this, cx| action(this, window, cx)))))
    }

    pub fn files_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        if self.open.is_some() {
            return self.viewer(window, cx);
        }
        if self.files.is_empty() && self.progress.is_none() {
            return self.drop_screen(window, cx);
        }
        let look = self.look.clone();
        let done = self.files.iter().filter(|file| file.state == State::Done).count();
        let failed = self.files.iter().filter(|file| matches!(file.state, State::Failed(_))).count();
        let status = match &self.progress {
            None => [(done, "converted"), (failed, "failed")].iter().filter(|(count, _)| *count > 0).map(|(count, what)| format!("{count} {what}")).collect::<Vec<_>>().join(", "),
            Some(progress) if progress.total == 0 => "Looking for documents".into(),
            Some(progress) if progress.total == 1 => "Converting".into(),
            Some(progress) => {
                let ready = if done > 0 { ". You can already open the ones that are ready." } else { "" };
                format!("Converting {} of {}{ready}", (progress.done + 1).min(progress.total), progress.total)
            }
        };
        let first = if self.progress.is_some() {
            button("cancel", &look, Kind::Outline, None, "Cancel", "Cancel").on_click(Self::does(cx, |this, _, _| this.stop()))
        } else {
            button("clear", &look, Kind::Ghost, None, "Clear list", "Clear list").on_click(Self::does(cx, |this, _, cx| this.clear(cx)))
        };
        let save = (done > 1).then(|| button("save-all", &look, Kind::Outline, Some("save"), "Save all", "Save all").on_click(Self::does(cx, |this, _, cx| this.save_all(cx))));
        let add = button("add", &look, Kind::Main, Some("plus"), "Add files", "Add files").on_click(Self::does(cx, |this, _, cx| this.choose(cx)));
        let status = div().id("status").role(Role::Status).aria_label(SharedString::from(status.clone())).text_color(look.quiet).child(SharedString::from(status));
        let head = heading(window, "Files", status).child(div().flex().flex_wrap().gap(r(8.)).child(first).children(save).child(add));
        let looking = self.progress.as_ref().is_some_and(|progress| progress.total == 0).then(|| progress("looking", &look, "Looking for documents", None).mb(r(24.)));
        let files = match self.preferences.view {
            View::List => self.list(window, cx),
            View::Tiles => self.tiles(window, cx),
        };
        let content = div().px(gutter(window)).pt(r(4.)).pb(r(40.)).children(looking).child(files);
        // The list scrolls below the heading. When there is hardly any room left for it, the whole page does.
        let low = f32::from(window.viewport_size().height) < 366. * f32::from(window.rem_size()) / 16.;
        if low {
            return scrolling_page("files", &self.scroll_files, &look, true, div().child(head).child(content));
        }
        let list = scrolling_page("files", &self.scroll_files, &look, true, content).h_auto().flex_1().min_h_0();
        // The buttons line up with the list below, which keeps space for its scrollbar.
        div().size_full().flex().flex_col().child(div().pr(BAR).child(head)).child(list)
    }

    fn list(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let mut lazy = self.heights.begin(&self.scroll_files, window.viewport_size().width, window);
        let (gap, guess) = (r(6.).to_pixels(window.rem_size()), Some(r(44.).to_pixels(window.rem_size())));
        let mut out = div().flex().flex_col().gap(r(24.));
        for (number, title) in ["Converting", "Ready", "Failed"].into_iter().enumerate() {
            let files: Vec<&FileItem> = self
                .files
                .iter()
                .filter(|file| match file.state {
                    State::Reading(_) => number == 0,
                    State::Done => number == 1,
                    State::Failed(_) => number == 2,
                    State::Waiting => false,
                })
                .collect();
            if files.is_empty() {
                continue;
            }
            let rows: Vec<_> = files
                .iter()
                .enumerate()
                .map(|(place, file)| {
                    let key = u64::from(file.id) * 3 + number as u64;
                    lazy.part(key, if place == 0 { px(0.) } else { gap }, guess, || self.row(file, cx).into_any_element())
                })
                .collect();
            let colour = if number == 2 { look.bad } else { look.quiet };
            out = out.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(r(12.))
                    .child(label(title, Some(files.len()), colour))
                    .child(div().id(title).role(Role::List).aria_label(title).flex().flex_col().children(rows)),
            );
        }
        let waiting = self.files.iter().filter(|file| file.state == State::Waiting).count();
        let text = if waiting == 1 { "1 more is waiting".to_string() } else { format!("{waiting} more are waiting") };
        out.when(waiting > 0, |out| out.child(div().text_size(r(14.)).line_height(r(20.)).text_color(look.quiet).child(SharedString::from(text))))
    }

    fn row(&self, file: &FileItem, cx: &mut Context<Self>) -> Ringed {
        let look = &self.look;
        let note = |text: &str, colour: Hsla| div().text_size(r(13.)).line_height(r(20.)).text_color(colour).child(SharedString::from(text.to_string()));
        self.openable(("row", file.id as usize), 10., file, cx)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(r(12.))
            .min_h(r(44.))
            .py(r(6.))
            .pr(r(8.))
            .pl(r(16.))
            .child(dot(dot_colour(file, look)))
            .child(
                div()
                    .flex_1()
                    .min_w(r(144.))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_x(r(12.))
                    .child(name(file))
                    .children(match &file.state {
                        State::Reading(_) => Some(note("Reading", look.quiet)),
                        State::Failed(message) => Some(note(message, look.bad)),
                        _ => None,
                    }),
            )
            .children(match file.state {
                State::Reading(percent) => Some(
                    div()
                        .flex()
                        .items_center()
                        .gap(r(16.))
                        .pr(r(8.))
                        .child(progress(("progress", file.id as usize), look, &format!("Reading {}", file.name()), percent).w(r(180.)))
                        .child(div().min_w(r(36.)).flex().justify_end().text_size(r(13.)).font_weight(FontWeight::MEDIUM).child(percent_text(percent))),
                ),
                _ => None,
            })
            .children(self.actions(file, true, cx))
    }

    /// The whole row or tile opens the file.
    fn openable(&self, id: impl Into<ElementId>, corner: f32, file: &FileItem, cx: &mut Context<Self>) -> Ringed {
        let look = &self.look;
        let number = file.id;
        let over = look.foreground.opacity(0.35);
        ringed(div().id(id), look, corner, 0.6)
            .reachable(file.state == State::Done)
            .rounded(r(corner))
            .relative()
            .border_1()
            .border_color(look.border)
            .bg(look.card)
            .text_size(r(14.))
            .line_height(r(20.))
            .when(file.state == State::Done, |this| {
                this.role(Role::Button)
                    .aria_label(SharedString::from(file.name().to_string()))
                    .cursor_pointer()
                    .hover(move |style| style.border_color(over))
                    .on_click(Self::does(cx, move |this, _, cx| this.open(number, cx)))
            })
    }

    fn actions(&self, file: &FileItem, with_remove: bool, cx: &mut Context<Self>) -> Option<Div> {
        let (look, id, name) = (&self.look, file.id, file.name());
        let number = id as usize;
        let buttons = div().flex().items_center().ml_auto();
        let buttons = match file.state {
            State::Done => buttons
                .child(small_button(("copy", number), look, "copy", "Copy", &format!("Copy {name}")).on_click(Self::does(cx, move |this, _, cx| this.copy_file(id, cx))))
                .child(small_button(("save", number), look, "save", "Save", &format!("Save {name}")).on_click(Self::does(cx, move |this, _, cx| this.save_file(id, cx)))),
            State::Failed(_) => {
                let path = std::path::PathBuf::from(&file.path);
                buttons.child(
                    small_button(("again", number), look, "rotate-cw", "Try again", &format!("Try {name} again")).on_click(Self::does(cx, move |this, _, cx| this.add(vec![path.clone()], cx))),
                )
            }
            _ => return None,
        };
        Some(buttons.when(with_remove, |this| this.child(self.remove_button(file, cx))))
    }

    fn remove_button(&self, file: &FileItem, cx: &mut Context<Self>) -> Ringed {
        let id = file.id;
        small_button(("remove", id as usize), &self.look, "x", "", &format!("Remove {} from the list", file.name())).on_click(Self::does(cx, move |this, _, cx| this.remove(id, cx)))
    }

    fn tiles(&self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let rem = f32::from(window.rem_size()) / 16.;
        let room = f32::from(window.viewport_size().width) - f32::from(BAR) - 2. * f32::from(gutter(window).to_pixels(window.rem_size()));
        let (least, gap) = (200. * rem, 16. * rem);
        let across = ((room + gap) / (least + gap)).floor().max(1.);
        let width = px((room - gap * (across - 1.)) / across);
        let mut lazy = self.heights.begin(&self.scroll_files, width, window);
        let mut rows = Vec::new();
        for (number, files) in self.files.chunks(across as usize).enumerate() {
            let above = if number == 0 { px(0.) } else { px(gap) };
            rows.push(lazy.part(number as u64, above, Some(px(226. * rem)), || {
                div().flex().gap(px(gap)).children(files.iter().map(|file| self.tile(file, width, window, cx)).collect::<Vec<_>>()).into_any_element()
            }));
        }
        div().child(div().id("tiles").role(Role::List).aria_label("Files").flex().flex_col().children(rows))
    }

    fn tile(&self, file: &FileItem, width: Pixels, window: &mut Window, cx: &mut Context<Self>) -> Ringed {
        let look = &self.look;
        let number = file.id as usize;
        let group = SharedString::from(format!("tile-{number}"));
        let middle = || div().size_full().flex().flex_col().items_center().justify_center();
        let picture = match &file.state {
            State::Done => Some(paper(file, window).into_any_element()),
            State::Reading(percent) => Some(
                middle()
                    .gap(r(12.))
                    .child(div().min_h(r(28.)).text_size(r(20.)).line_height(r(28.)).font_weight(FontWeight::BOLD).child(percent_text(*percent)))
                    .child(progress(("progress", number), look, &format!("Reading {}", file.name()), *percent).w(r(120.)))
                    .into_any_element(),
            ),
            State::Failed(message) => Some(
                middle()
                    .gap(r(8.))
                    .px(r(12.))
                    .py(r(8.))
                    .text_center()
                    .text_size(r(13.))
                    .line_height(r(18.57))
                    .text_color(look.bad)
                    .child(icon("triangle-alert", 22., look.bad))
                    .child(SharedString::from(message.clone()))
                    .into_any_element(),
            ),
            State::Waiting => None,
        };
        let note = |text: &'static str| div().px(r(6.)).py(r(4.)).text_size(r(13.)).text_color(look.quiet).child(text);
        // The mouse finds it by pointing at the tile.
        let with_keyboard = window.last_input_was_keyboard();
        let removable = matches!(file.state, State::Done | State::Failed(_));
        self.openable(("tile", number), 14., file, cx)
            .group(group.clone())
            .w(width)
            .flex()
            .flex_col()
            .p(r(8.))
            .child(div().relative().h(r(146.)).overflow_hidden().rounded(r(10.)).bg(look.muted).children(picture))
            .child(div().flex().min_w_0().items_center().gap(r(8.)).px(r(6.)).pt(r(10.)).pb(r(4.)).child(dot(dot_colour(file, look))).child(name(file)))
            .child(match file.state {
                State::Reading(_) => note("Reading"),
                State::Waiting => note("Waiting"),
                _ => self.actions(file, false, cx).unwrap_or_else(div),
            })
            .when(removable, |this| {
                let accent = look.accent;
                let remove = self.remove_button(file, cx).bg(look.popover).hover(move |style| style.bg(accent));
                this.child(div().absolute().top(r(12.)).right(r(12.)).opacity(if with_keyboard { 1. } else { 0. }).group_hover(group, |style| style.opacity(1.)).child(remove))
            })
    }

    fn drop_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = self.look.clone();
        // Decoration, and the first thing to go when the window is low.
        let low = window.viewport_size().height <= px(560.);
        let (cards, shadows) = if look.dark { ("cards-dark.png", "shadows-dark.png") } else { ("cards-light.png", "shadows-light.png") };
        let picture = |name: &'static str| img(name).absolute().left(r(-30.)).top(r(-30.)).w(r(480.)).h(r(238.));
        let choose = sized_button("choose", &look, Kind::Main, 36., None, "Choose files", "Choose files").px(r(24.)).on_click(Self::does(cx, |this, _, cx| this.choose(cx)));
        let line = |size: f32, height: f32| div().text_size(r(size)).line_height(r(height)).text_color(look.quiet).text_center();
        let content = div()
            .min_h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .px(r(24.))
            .py(r(24.))
            // The picture has a margin of its own for the shadows: 30 on each side.
            .when(!low, |this| this.child(div().relative().w(r(420.)).h(r(178.)).mt(r(8.)).mb(r(40.)).child(picture(shadows)).child(picture(cards))))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(r(8.))
                    .font_family(WIDE)
                    .font_weight(FontWeight::BOLD)
                    .text_size(r(12.))
                    .line_height(r(16.))
                    .text_color(look.quiet)
                    .child(div().size(r(7.)).rounded_full().bg(look.brand))
                    .child("STAYS ON THIS COMPUTER"),
            )
            .child(div().id("title").role(Role::Heading).aria_level(1).mt(r(12.)).font_family(TIGHTER).font_weight(FontWeight::BOLD).text_size(r(42.)).line_height(r(52.5)).text_center().child("Drop your files here."))
            .child(line(15., 22.5).mt(r(8.)).child("One file or a whole folder. You get clean Markdown that any AI can read."))
            .child(choose.mt(r(25.)))
            .child(line(13., 19.5).mt(r(24.)).child("Also scans, pictures, PowerPoint, Outlook, EPUB, web pages and more"));
        scrolling("drop", &self.scroll_files, &look, content)
    }

    fn viewer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = self.look.clone();
        if let Some(open) = self.open.as_mut().filter(|open| open.just_opened) {
            open.just_opened = false;
            window.focus(&open.title, cx);
        }
        let Some((open, file)) = self.open.as_ref().and_then(|open| Some((open, self.files.iter().find(|file| file.id == open.id)?))) else { return div() };
        let (id, formatted) = (open.id, open.formatted);
        let kind = file.name().rsplit_once('.').map(|(_, kind)| kind.to_lowercase()).filter(|kind| kind.len() <= 5 && kind.chars().all(|letter| letter.is_ascii_alphanumeric()));
        let badge = kind.map(|kind| {
            div()
                .flex_none()
                .px(r(6.))
                .rounded(px(4.))
                .bg(type_colour(&kind))
                .text_color(white())
                .text_size(r(11.))
                .line_height(r(20.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(kind.to_uppercase()))
        });
        let mode = |name: &'static str, on: bool, cx: &mut Context<Self>| {
            let front = look.foreground;
            ringed(div().id(name), &look, 8., 0.5)
                .role(Role::Button)
                .aria_label(name)
                .aria_toggled(if on { Toggled::True } else { Toggled::False })
                .px(r(10.))
                .py(r(2.))
                .rounded(r(8.))
                .text_size(r(14.))
                .line_height(r(20.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if on { look.foreground } else { look.quiet })
                .when(on, |this| this.bg(look.solid).shadow(vec![shadow(black().opacity(0.1), 1., 3., 0.), shadow(black().opacity(0.1), 1., 2., -1.)]))
                .hover(move |style| style.text_color(front))
                .on_click(Self::does(cx, move |this, _, cx| this.show_as(name == "Formatted", cx)))
                .child(name)
        };
        let head = div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_x(r(12.))
            .gap_y(r(8.))
            .px(r(16.))
            .py(r(12.))
            .border_b_1()
            .border_color(look.border)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w(r(160.))
                    .items_center()
                    .gap(r(8.))
                    .child(button("back", &look, Kind::Ghost, Some("arrow-left"), "", "Back to files").w(r(30.)).px_0().on_click(Self::does(cx, |this, _, cx| {
                        this.open = None;
                        cx.notify();
                    })))
                    .child(
                        div()
                            .id("name")
                            .track_focus(&open.title)
                            .role(Role::Heading)
                            .aria_level(1)
                            .aria_label(SharedString::from(hide_user(&file.path)))
                            .min_w_0()
                            .truncate()
                            .text_size(r(16.))
                            .line_height(r(24.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(SharedString::from(file.name().to_string())),
                    )
                    .children(badge),
            )
            .child(div().id("show-as").role(Role::Group).aria_label("Show as").flex().p(r(3.)).rounded(r(10.)).bg(look.muted).child(mode("Formatted", formatted, cx)).child(mode("Markdown", !formatted, cx)))
            .child(
                div()
                    .flex()
                    .gap(r(8.))
                    .child(button("save", &look, Kind::Outline, Some("save"), "Save", "Save").on_click(Self::does(cx, move |this, _, cx| this.save_file(id, cx))))
                    .child(button("copy", &look, Kind::Main, Some("copy"), "Copy", "Copy").on_click(Self::does(cx, move |this, _, cx| this.copy_file(id, cx)))),
            );
        let side = gutter(window).to_pixels(window.rem_size());
        let room = window.viewport_size().width - side * 2. - px(12.);
        let select = if open.all { Select::All } else { Select::Some };
        let mut lazy = open.heights.begin(&self.scroll_viewer, room, window);
        if open.all || TextSelection::has_selection(window, cx) {
            lazy.make_all();
        }
        let text = if formatted {
            let width = room.min(px(768. / 16.) * f32::from(window.rem_size()));
            document::Page::new(&look, NORMAL, select, width, window).show_part(&open.blocks, &open.tables, lazy, window)
        } else {
            let parts = open.source.iter().enumerate().map(|(number, part)| lazy.part(number as u64, px(0.), None, || document::plain(number as u64, select, part, &look).into_any_element()));
            div().w(room).font_family(MONO).text_size(r(13.)).line_height(r(21.125)).children(parts)
        };
        let ring = look.ring.opacity(0.5);
        let body = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    // Another document, or the same one as Markdown, starts at the top with nothing selected.
                    .id(if formatted { ("formatted", id as usize) } else { ("markdown", id as usize) })
                    .role(Role::Document)
                    .aria_label(if formatted { "Formatted text" } else { "Markdown" })
                    .tab_index(0)
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll_viewer)
                    .px(side)
                    .py(r(20.))
                    .focus_visible(move |style| style.shadow(vec![BoxShadow { inset: true, ..shadow(ring, 0., 0., 3.) }]))
                    .capture_any_mouse_down(cx.listener(|this, _, _, cx| this.select_all(false, cx)))
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.text_key(event, window, cx)))
                    .child(text),
            )
            .child(div().absolute().inset_0().child(scrollbar(&self.scroll_viewer, &look)));
        let cut = if formatted { open.cut.0 } else { open.cut.1 };
        let note = cut.then(|| {
            div()
                .flex_none()
                .px(r(24.))
                .py(r(8.))
                .border_t_1()
                .border_color(look.border)
                .bg(look.muted)
                .text_size(r(14.))
                .line_height(r(20.))
                .child("This is a long document, so only the first part is shown. Copy and Save include all of it.")
        });
        div().size_full().flex().flex_col().child(head).child(body).children(note)
    }

    fn select_all(&mut self, all: bool, cx: &mut Context<Self>) {
        if let Some(open) = self.open.as_mut().filter(|open| open.all != all) {
            open.all = all;
            cx.notify();
        }
    }

    /// Ctrl+A selects the document and not the buttons around it. The arrows and Page Down move it.
    fn text_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.control && key.key == "a" {
            TextSelection::clear(window, cx);
            self.select_all(true, cx);
            cx.stop_propagation();
            return;
        }
        let page = self.scroll_viewer.bounds().size.height;
        let step = match key.key.as_str() {
            "down" => px(48.),
            "up" => px(-48.),
            "pagedown" | "space" => page * 0.9,
            "pageup" => page * -0.9,
            "end" => px(1e7),
            "home" => px(-1e7),
            _ => return,
        };
        let (now, most) = (self.scroll_viewer.offset(), self.scroll_viewer.max_offset());
        self.scroll_viewer.set_offset(point(now.x, (now.y - step).min(px(0.)).max(-most.y)));
        cx.stop_propagation();
        cx.notify();
    }
}

fn dot_colour(file: &FileItem, look: &Look) -> Hsla {
    match file.state {
        State::Waiting => look.quiet.opacity(0.7),
        State::Failed(_) => look.bad,
        _ => look.status,
    }
}

fn name(file: &FileItem) -> Div {
    div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(SharedString::from(file.name().to_string()))
}

fn percent_text(percent: Option<u8>) -> SharedString {
    percent.map(|percent| format!("{percent}%")).unwrap_or_default().into()
}

/// The top of the document, on a small sheet of paper. White in both themes, like paper.
fn paper(file: &FileItem, window: &mut Window) -> Div {
    let mut look = Look::new(false);
    look.text = TextLook::light();
    let width = r(127.).to_pixels(window.rem_size());
    let text = document::Page::new(&look, TINY, Select::Never, width, window).show(&file.preview, window);
    div().flex().justify_center().size_full().pt(r(14.)).child(div().w(r(150.)).h_full().overflow_hidden().rounded_t(r(5.)).bg(white()).px(r(12.)).pt(r(10.)).child(text))
}
