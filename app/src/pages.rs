//! How everything looks. The sizes are the ones of the design in FigCraft.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::glass;
use crate::ringed::{Scrolls, ringed};
use crate::shell::{Page, Shell};
use crate::theme::{SANS, features, TIGHT, r, shadow, solid};
use crate::widgets::{icon, once};

impl Shell {
    /// The wallpaper, blurred, and what makes it look like glass.
    fn glass(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let size = window.viewport_size();
        let known = self.glass.haze.as_ref().is_some_and(|(known, dark, _)| *known == size && *dark == self.look.dark);
        if !known {
            self.glass.haze = Some((size, self.look.dark, glass::haze(size.width.into(), size.height.into(), &self.look)));
        }
        let place = window.display(cx).map(|display| {
            let (screen, own) = (display.bounds(), window.bounds());
            (screen.origin - own.origin, screen.size)
        });
        let wallpaper = self.glass.picture.clone().zip(place).map(|(picture, (origin, size))| {
            img(picture).absolute().left(origin.x).top(origin.y).w(size.width).h(size.height).object_fit(ObjectFit::Fill)
        });
        let noise = if self.look.dark { "noise-dark.png" } else { "noise-light.png" };
        const TILE: f32 = 200.;
        let (across, down) = ((f32::from(size.width) / TILE).ceil() as usize, (f32::from(size.height) / TILE).ceil() as usize);
        let grain = (0..across * down).map(|number| {
            img(noise).absolute().left(px((number % across) as f32 * TILE)).top(px((number / across) as f32 * TILE)).size(px(TILE))
        });
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .bg(self.look.plain())
            .children(wallpaper)
            .children(self.glass.haze.as_ref().map(|(_, _, haze)| {
                // Pictures are smoothed when they are stretched, and at the edges that mixes in what is next to them in memory.
                // So the edges are outside the window.
                let extra = size.map(|side| side / 40.);
                img(haze.clone()).absolute().left(-extra.width).top(-extra.height).w(size.width + extra.width * 2.).h(size.height + extra.height * 2.).object_fit(ObjectFit::Fill)
            }))
            .child(div().absolute().inset_0().opacity(self.look.grain).children(grain))
    }

    fn title_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let look = self.look.clone();
        // With large text in a small window, only what is needed stays.
        let narrow = f32::from(window.viewport_size().width) < 608. * f32::from(window.rem_size()) / 16.;
        let tab = |page: Page, name: &'static str, cx: &mut Context<Self>| {
            let here = self.page == page;
            let shell = cx.weak_entity();
            ringed(div().id(name), &look, 8., 0.5)
                .role(Role::Tab)
                .aria_label(name)
                .aria_selected(here)
                .flex()
                .items_center()
                .h(r(30.))
                .px(r(if narrow { 8. } else { 12. }))
                .whitespace_nowrap()
                .rounded(r(8.))
                .text_size(r(14.))
                .line_height(r(20.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if here { look.foreground } else { look.quiet })
                .when(here, |this| this.bg(look.foreground.opacity(0.1)))
                .hover(|style| style.text_color(look.foreground))
                .on_click(move |_, _, cx| drop(shell.update(cx, |this, cx| this.go_to(page, cx))))
                .child(name)
        };
        let tabs = [tab(Page::Files, "Files", cx), tab(Page::Apps, "Connect AI", cx), tab(Page::Settings, "Settings", cx)];
        let maximized = window.is_maximized();
        let control = |id: &'static str, picture: &'static str, area: WindowControlArea| {
            let close = area == WindowControlArea::Close;
            let (over, front) = if close { (solid(0xc10007), white()) } else { (look.foreground.opacity(0.1), look.foreground) };
            // As in other Windows programs, the keyboard has Alt+F4 and the Windows key with the arrows.
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(id)
                .group(id)
                .window_control_area(area)
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .w(if narrow { Length::from(px(46.)) } else { Length::from(r(46.)) })
                .h_full()
                .pt(px(1.))
                .hover(|style| style.bg(over))
                .on_click(move |_, window, _| match area {
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Max => window.zoom_window(),
                    _ => window.remove_window(),
                })
                .child(icon(picture, 14., look.quiet).group_hover(id, move |style| style.text_color(front)))
        };
        div()
            .flex()
            .flex_none()
            .h(r(46.))
            .border_b_1()
            .border_color(look.border)
            .bg(look.foreground.opacity(0.05))
            .child(
                div()
                    .id("logo")
                    .window_control_area(WindowControlArea::Drag)
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(r(8.))
                    .pl(r(14.))
                    .pr(r(if narrow { 4. } else { 12. }))
                    .child(img("logo.svg").size(r(28.)))
                    .when(!narrow, |this| this.child(div().text_size(r(15.)).font_weight(FontWeight::BOLD).child("2md"))),
            )
            .child(div().id("pages").role(Role::TabList).aria_label("Pages").flex().items_center().pt(px(1.)).when(!narrow, |this| this.gap(r(6.))).children(tabs))
            .child(div().id("drag").window_control_area(WindowControlArea::Drag).flex_1())
            .child(control("Minimize", "thin-minus", WindowControlArea::Min))
            .child(control(if maximized { "Restore" } else { "Maximize" }, if maximized { "thin-restore" } else { "thin-square" }, WindowControlArea::Max))
            .child(control("Close", "thin-x", WindowControlArea::Close))
    }

    fn messages(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let toasts = self.toasts.iter().rev().take(3).rev().map(|toast| {
            let (id, shell) = (toast.id, cx.weak_entity());
            div()
                .id(("toast", id))
                .role(if toast.good { Role::Status } else { Role::Alert })
                .aria_label(SharedString::from(toast.text.clone()))
                .occlude()
                .flex()
                .items_center()
                .gap(r(10.))
                .w(r(356.))
                .p(r(14.))
                .rounded(r(10.))
                .border_1()
                .border_color(look.border)
                .bg(look.popover)
                .shadow(vec![shadow(black().opacity(0.1), 4., 12., 0.)])
                .text_size(r(13.))
                .line_height(r(19.5))
                .font_weight(FontWeight::MEDIUM)
                .on_click(once(move |_, cx| drop(shell.update(cx, |this, cx| this.dismiss(id, cx)))))
                .child(icon(if toast.good { "circle-check" } else { "octagon-x" }, 16., look.foreground))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .py(r(2.))
                        .child(SharedString::from(toast.text.clone()))
                        .children(toast.details.clone().map(|details| div().font_weight(FontWeight::NORMAL).text_color(look.quiet).child(SharedString::from(details)))),
                )
        });
        div().absolute().right(px(24.)).bottom(px(24.)).flex().flex_col().gap(r(14.)).children(toasts)
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = self.look.clone();
        let scrolls = match self.page {
            Page::Files if self.open.is_some() => &self.scroll_viewer,
            Page::Files => &self.scroll_files,
            Page::Apps => &self.scroll_apps,
            Page::Settings => &self.scroll_settings,
        };
        cx.set_global(Scrolls(scrolls.clone()));
        let page = match self.page {
            Page::Files => self.files_page(window, cx).into_any_element(),
            Page::Apps => self.apps_page(window, cx).into_any_element(),
            Page::Settings => self.settings_page(window, cx).into_any_element(),
        };
        // Solid, so its text does not mix with the page below.
        // Files are the only thing that can be dragged here.
        let drop_here = cx.has_active_drag().then(|| div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(look.solid)
            .shadow(vec![BoxShadow { inset: true, ..shadow(look.status, 0., 120., -20.) }])
            .font_family(TIGHT)
            .font_weight(FontWeight::BOLD)
            .text_size(r(32.))
            .child("Drop to convert"));
        div()
            .id("window")
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .font_family(SANS)
            .font_features(features())
            .text_color(look.foreground)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.drop_files(paths.paths(), cx)))
            .child(self.glass(window, cx))
            .child(self.title_bar(window, cx))
            .child(div().relative().flex_1().min_h_0().child(page).children(drop_here))
            .child(self.messages(cx))
    }
}
