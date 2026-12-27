//! Settings: the look, and what is new.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::changelog;
use crate::preferences::{Theme, View};
use crate::ringed::{Ringed, ringed};
use crate::shell::Shell;
use crate::theme::{Look, r, solid};
use crate::widgets::{dot, gutter, heading, icon, label, panel, scrolling};

impl Shell {
    pub fn settings_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = self.look.clone();
        let Self { preferences, .. } = self;
        let (theme, view) = (preferences.theme, preferences.view);
        let themes = [
            self.choice("Light", "Always light.", theme == Theme::Light, window_picture(false).into_any_element(), cx, |this, window, cx| this.set_theme(Theme::Light, window, cx)),
            self.choice("System default", "The same as Windows.", theme == Theme::System, both_pictures().into_any_element(), cx, |this, window, cx| this.set_theme(Theme::System, window, cx)),
            self.choice("Dark", "Always dark.", theme == Theme::Dark, window_picture(true).into_any_element(), cx, |this, window, cx| this.set_theme(Theme::Dark, window, cx)),
        ];
        let views = [
            self.choice("List", "One line for each file.", view == View::List, list_picture(&look).into_any_element(), cx, |this, _, cx| this.set_view(View::List, cx)),
            self.choice("Tiles", "A preview of every file.", view == View::Tiles, tiles_picture(&look).into_any_element(), cx, |this, _, cx| this.set_view(View::Tiles, cx)),
        ];
        let choices = |title: &'static str, parts: Vec<Ringed>| {
            let frame = div().id(title).role(Role::RadioGroup).aria_label(title).flex().flex_wrap().gap(r(24.)).p(r(24.)).rounded(r(14.)).border_1().border_color(look.border).bg(look.card).children(parts);
            div().flex().flex_col().gap(r(12.)).child(label(title, None, look.quiet)).child(frame)
        };
        let intro = div().text_color(look.quiet).child("Changes are saved right away.");
        let content = div().child(heading(window, "Settings", intro)).child(
            div()
                .flex()
                .flex_col()
                .gap(r(28.))
                .px(gutter(window))
                .pb(r(40.))
                .child(choices("Theme", themes.into()))
                .child(choices("Show files as", views.into()))
                .child(self.updates(cx)),
        );
        scrolling("settings", &self.scroll_settings, &look, content)
    }

    fn choice(&self, name: &'static str, text: &'static str, chosen: bool, picture: AnyElement, cx: &mut Context<Self>, choose: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static) -> Ringed {
        let look = &self.look;
        let over = look.foreground.opacity(0.35);
        let sign = chosen.then(|| div().absolute().top(r(8.)).right(r(8.)).size(r(22.)).rounded_full().bg(look.primary).flex().items_center().justify_center().child(icon("check", 14., look.on_primary)));
        let frame = div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .h(r(152.))
            .overflow_hidden()
            .rounded(r(14.))
            .border_2()
            .border_color(if chosen { look.foreground } else { look.border })
            .bg(look.muted)
            .when(!chosen, |this| this.group_hover(name, move |style| style.border_color(over)))
            .child(picture)
            .children(sign);
        ringed(div().id(name), look, 14., 0.6)
            .group(name)
            .role(Role::RadioButton)
            .aria_label(name)
            .aria_description(text)
            .aria_toggled(if chosen { Toggled::True } else { Toggled::False })
            .w(r(264.))
            .max_w_full()
            .cursor_pointer()
            .rounded(r(14.))
            .on_click(cx.listener(move |this, _, window, cx| choose(this, window, cx)))
            .child(frame)
            .child(div().mt(r(12.)).text_size(r(15.)).line_height(r(22.5)).font_weight(FontWeight::SEMIBOLD).child(name))
            .child(div().text_size(r(13.)).line_height(r(19.5)).text_color(look.quiet).child(text))
    }

    fn updates(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let version = panel(look).flex_row().items_center().gap(r(14.)).px(r(16.)).py(r(12.)).child(img("logo-large.svg").size(r(36.))).child(
            div()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(concat!("2md ", env!("CARGO_PKG_VERSION"))))
                .child(div().text_size(r(13.)).line_height(r(19.5)).text_color(look.quiet).child("The version on this computer.")),
        );
        let releases = changelog::releases().into_iter().enumerate().map(|(number, release)| {
            let open = self.releases_open.contains(&number);
            let groups = release.groups.into_iter().map(|group| {
                div().flex().flex_col().gap(r(8.)).child(label(&group.title, Some(group.changes.len()), look.quiet).gap(r(9.))).child(div().flex().flex_col().gap(r(6.)).children(group.changes.into_iter().map(|change| {
                    div().relative().pl(r(20.)).child(div().absolute().left(r(4.)).top(r(7.5)).size(r(5.)).rounded_full().bg(look.status)).child(SharedString::from(change))
                })))
            });
            panel(look)
                .child(
                    ringed(div().id(("release", number)), look, 14., 0.6)
                        .role(Role::Button)
                        .aria_label(SharedString::from(release.version.clone()))
                        .aria_expanded(open)
                        .flex()
                        .items_center()
                        .gap(r(12.))
                        .px(r(16.))
                        .py(r(12.))
                        .rounded(r(14.))
                        .cursor_pointer()
                        .text_size(r(16.))
                        .line_height(r(24.))
                        .font_weight(FontWeight::SEMIBOLD)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.releases_open.remove(&number) {
                                this.releases_open.insert(number);
                            }
                            cx.notify();
                        }))
                        .child(dot(if number == 0 { look.status } else { look.quiet.opacity(0.7) }))
                        .child(SharedString::from(release.version)),
                )
                .when(open, |this| this.child(div().flex().flex_col().gap(r(16.)).px(r(16.)).py(r(16.)).border_t_1().border_color(look.border).children(groups)))
        });
        div()
            .flex()
            .flex_col()
            .gap(r(12.))
            .child(label("Updates", None, look.quiet))
            .child(version)
            .child(label("What is new", None, look.quiet).mt(r(16.)))
            .child(div().flex().flex_col().gap(r(6.)).children(releases))
    }
}

/// A small window that keeps its colours in both themes.
fn window_picture(dark: bool) -> Div {
    let (back, top, line, title, part) = if dark {
        (solid(0x1b2745), white().opacity(0.1), solid(0xb3bed6), solid(0xf4f6fb), white().opacity(0.1))
    } else {
        (solid(0xe6edf9), solid(0x1b2436).opacity(0.08), solid(0x4a5672), solid(0x1b2436), white())
    };
    let bar = |width: f32, height: f32, colour: Hsla| div().w(r(width)).h(r(height)).rounded_full().bg(colour);
    div()
        .w(r(180.))
        .h(r(104.))
        .overflow_hidden()
        .rounded(r(10.))
        .border_1()
        .border_color(Look::new(dark).border)
        .bg(back)
        .child(div().flex().items_center().gap(r(6.)).h(r(20.)).px(r(8.)).bg(top).child(div().size(r(10.)).rounded(r(3.)).bg(solid(0xff6a4d))).child(bar(28., 4., line)))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(r(6.))
                .p(r(10.))
                .child(bar(56., 8., title))
                .children([64., 48., 80.].map(|width| div().flex().items_center().h(r(16.)).rounded(r(4.)).px(r(6.)).bg(part).child(bar(width, 4., line)))),
        )
}

/// Half light and half dark, cut at an angle.
fn both_pictures() -> Div {
    div().w(r(180.)).h(r(104.)).child(img("window-system.png").size_full().rounded(r(10.)))
}

fn list_picture(look: &Look) -> Div {
    div().flex().flex_col().gap(r(6.)).w(r(200.)).children([80., 64., 96., 72.].map(|width| {
        div().flex().items_center().gap(r(8.)).h(r(23.)).rounded(r(8.)).border_1().border_color(look.border).bg(look.card).px(r(10.)).child(dot(look.status)).child(div().w(r(width)).h(r(6.)).rounded_full().bg(look.quiet))
    }))
}

fn tiles_picture(look: &Look) -> Div {
    let line = |width: f32| div().w(relative(width)).h(r(2.)).bg(solid(0xa9b4cc));
    let tile = |width: f32| {
        div()
            .flex()
            .flex_1()
            .flex_col()
            .justify_between()
            .h(r(54.))
            .rounded(r(8.))
            .border_1()
            .border_color(look.border)
            .bg(look.card)
            .p(r(6.))
            .child(div().mx_auto().flex().flex_col().justify_center().gap(r(4.)).w(r(31.)).h(r(29.)).rounded(r(2.)).bg(white()).px(r(6.)).child(line(1.)).child(line(0.8)).child(line(1.)))
            .child(div().w(r(width)).max_w_full().h(r(6.)).rounded_full().bg(look.quiet))
    };
    let row = |widths: [f32; 3]| div().flex().gap(r(6.)).children(widths.map(tile));
    div().flex().flex_col().gap(r(6.)).w(r(200.)).child(row([40., 32., 44.])).child(row([36., 40., 28.]))
}
