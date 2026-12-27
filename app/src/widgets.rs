//! Buttons, labels and other small parts that the pages share.

use gpui_kit::base::{Scrollbar, ScrollbarMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::ringed::{Ringed, ringed};
use crate::theme::{Look, SANS, TIGHT, WIDE, r};

/// The space on both sides of every page.
pub fn gutter(window: &Window) -> Rems {
    r(if window.viewport_size().width >= px(900.) { 40. } else { 24. })
}

pub fn icon(name: &str, size: f32, colour: Hsla) -> Svg {
    svg().path(format!("icons/{name}.svg")).size(r(size)).flex_none().text_color(colour)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Main,
    Outline,
    Ghost,
}

/// A button with an icon, a text, or both. `name` is what screen readers say.
pub fn button(id: impl Into<ElementId>, look: &Look, kind: Kind, picture: Option<&'static str>, text: &str, name: &str) -> Ringed {
    sized_button(id, look, kind, 32., picture, text, name)
}

/// The colour of a button without a frame ends one pixel before its edge, as if it had an invisible one.
pub fn sized_button(id: impl Into<ElementId>, look: &Look, kind: Kind, height: f32, picture: Option<&'static str>, text: &str, name: &str) -> Ringed {
    let text = SharedString::from(text.to_string());
    let (back, front, over) = match kind {
        Kind::Main => (look.primary, look.on_primary, look.primary.opacity(0.8)),
        Kind::Outline if look.dark => (look.input.opacity(0.3), look.foreground, look.input.opacity(0.5)),
        Kind::Outline => (look.solid, look.foreground, look.muted),
        Kind::Ghost if look.dark => (transparent_black(), look.foreground, look.muted.opacity(0.5)),
        Kind::Ghost => (transparent_black(), look.foreground, look.muted),
    };
    let framed = kind == Kind::Outline;
    ringed(div().id(id), look, 10., 0.5)
        .map(|this| if framed { this } else { this.edge(look.ring) })
        .role(Role::Button)
        .aria_label(SharedString::from(name.to_string()))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .gap(r(6.))
        .px(r(10.))
        .rounded(r(10.))
        .map(|this| if framed { this.h(r(height)).border_1().border_color(if look.dark { look.input } else { look.border }) } else { this.h(r(height - 2.)).m(r(1.)) })
        .bg(back)
        .text_color(front)
        .text_size(r(14.))
        .line_height(r(20.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .hover(move |style| style.bg(over))
        .active(|style| style.top(px(1.)))
        .children(picture.map(|picture| icon(picture, 16., front)))
        .when(!text.is_empty(), |this| this.child(text))
}

/// A lower button without a frame, inside a row or a tile.
pub fn small_button(id: impl Into<ElementId>, look: &Look, picture: &'static str, text: &str, name: &str) -> Ringed {
    let square = text.is_empty();
    sized_button(id, look, Kind::Ghost, 28., None, "", name)
        .rounded(r(8.))
        .text_size(r(12.8))
        .line_height(r(18.))
        .pb(px(1.))
        .map(|this| if square { this.w(r(26.)).px_0() } else { this.px(r(8.)) })
        .child(icon(picture, if square { 16. } else { 14. }, look.quiet))
        .when(!square, |this| this.child(SharedString::from(text.to_string())))
}

/// The second half of a double click would press whatever is under the pointer by then, such as Disconnect right after
/// Connect. So only the first one counts.
pub fn once(action: impl Fn(&mut Window, &mut App) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
    move |event, window, cx| {
        cx.stop_propagation();
        if event.is_keyboard() || event.click_count() < 2 {
            action(window, cx);
        }
    }
}

pub fn heading(window: &Window, title: &'static str, text: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .gap_x(r(24.))
        .gap_y(r(12.))
        .pt(r(24.))
        .pb(r(20.))
        .px(gutter(window))
        .child(
            div()
                .flex_1()
                .min_w(r(256.))
                .child(div().id(title).role(Role::Heading).aria_level(1).font_family(TIGHT).font_weight(FontWeight::BOLD).text_size(r(30.)).line_height(r(37.5)).child(title))
                .child(div().mt(r(5.)).text_size(r(14.)).line_height(r(20.)).child(text)),
        )
}

/// The small heading above a list or a panel.
pub fn label(text: &str, count: Option<usize>, colour: Hsla) -> Div {
    div()
        .flex()
        .gap(r(10.))
        .font_family(WIDE)
        .font_weight(FontWeight::BOLD)
        .text_size(r(12.))
        .line_height(r(16.))
        .text_color(colour)
        .child(SharedString::from(text.to_uppercase()))
        .children(count.map(|count| div().font_weight(FontWeight::MEDIUM).child(SharedString::from(count.to_string()))))
}

pub fn dot(colour: Hsla) -> Div {
    div().size(r(8.)).flex_none().rounded_full().bg(colour)
}

/// A bar that fills, or slides when nobody knows how far it is.
pub fn progress(id: impl Into<ElementId>, look: &Look, name: &str, percent: Option<u8>) -> Stateful<Div> {
    let colour = look.status;
    let bar = div().absolute().top_0().bottom_0().rounded_full().bg(colour);
    div()
        .id(id)
        .role(Role::ProgressIndicator)
        .aria_label(SharedString::from(name.to_string()))
        .relative()
        .h(r(4.))
        .overflow_hidden()
        .rounded_full()
        .bg(look.foreground.opacity(0.18))
        .map(|this| match percent {
            Some(percent) => this.child(bar.left_0().w(relative(f32::from(percent) / 100.))),
            None => this.child(bar.w(relative(1. / 3.)).with_animation("slide", Animation::new(std::time::Duration::from_millis(1600)).repeat(), |bar, time| {
                let time = if time < 0.5 { 2. * time * time } else { 1. - (2. - 2. * time) * (2. - 2. * time) / 2. };
                bar.left(relative(-1. / 3. + time * 4. / 3.))
            })),
        })
}

pub fn spinner(look: &Look) -> impl IntoElement {
    icon("loader-circle", 16., look.quiet).with_animation("turn", Animation::new(std::time::Duration::from_secs(1)).repeat(), |icon, time| {
        icon.with_transformation(Transformation::rotate(percentage(time)))
    })
}

/// A panel with lines in it.
pub fn panel(look: &Look) -> Div {
    div().flex().flex_col().overflow_hidden().rounded(r(14.)).border_1().border_color(look.border).bg(look.card).text_size(r(14.)).line_height(r(20.))
}

/// A slim bar without arrows or a track, so the glass stays visible beside the text.
pub fn scrollbar(handle: &ScrollHandle, look: &Look) -> Scrollbar {
    let (rest, over) = (look.foreground.opacity(0.35), look.foreground.opacity(0.55));
    let clear = transparent_black();
    Scrollbar::vertical(handle).mode(ScrollbarMode::Always).styles(move |styles| {
        styles
            .track(move |track| track.bg(clear).border_color(clear).width(px(12.)))
            .track_hover(move |track| track.bg(clear).border_color(clear).width(px(12.)))
            .track_active(move |track| track.bg(clear).border_color(clear).width(px(12.)))
            .thumb(move |thumb| thumb.bg(rest).width(px(6.)).inset(px(3.)).radius(px(3.)))
            .thumb_hover(move |thumb| thumb.bg(over).width(px(6.)).inset(px(3.)).radius(px(3.)))
            .thumb_active(move |thumb| thumb.bg(over).width(px(6.)).inset(px(3.)).radius(px(3.)))
    })
}

/// The space that the scrollbar takes. Only when there is something to scroll, as in a browser.
pub const BAR: Pixels = px(12.);

/// A page that scrolls as a whole.
pub fn scrolling(id: &'static str, handle: &ScrollHandle, look: &Look, content: impl IntoElement) -> Div {
    scrolling_page(id, handle, look, false, content)
}

/// With `keep_space` nothing moves when the scrollbar comes and goes.
pub fn scrolling_page(id: &'static str, handle: &ScrollHandle, look: &Look, keep_space: bool, content: impl IntoElement) -> Div {
    let with_bar = handle.max_offset().y > px(0.);
    let after = handle.clone();
    div()
        .relative()
        .size_full()
        .font_family(SANS)
        .child(div().id(id).size_full().overflow_y_scroll().track_scroll(handle).when(with_bar || keep_space, |this| this.pr(BAR)).child(content))
        // How much there is to scroll is only known once the page is laid out.
        .child(canvas(move |_, window, _| if (after.max_offset().y > px(0.)) != with_bar { window.request_animation_frame() }, |_, (), _, _| ()).absolute().size_0())
        .child(div().absolute().inset_0().child(scrollbar(handle, look)))
}
