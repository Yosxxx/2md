//! A box with a ring around it while the keyboard is on it. GPUI has no outline, and its shadows are also drawn below
//! the box, where they would show through the glass.

use gpui_kit::*;

use crate::theme::{Look, r};

const WIDE: Pixels = px(3.);

/// What scrolls on the page that is shown. The part that the keyboard goes to is moved into view.
pub struct Scrolls(pub ScrollHandle);

impl Global for Scrolls {}

fn move_into_view(bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    const SPACE: Pixels = px(12.);
    let Some(scroll) = cx.try_global::<Scrolls>().map(|scrolls| scrolls.0.clone()) else { return };
    let view = window.content_mask().bounds;
    let by = if bounds.top() < view.top() {
        view.top() - bounds.top() + SPACE
    } else if bounds.bottom() > view.bottom() {
        view.bottom() - bounds.bottom() - SPACE
    } else {
        return;
    };
    let now = scroll.offset();
    scroll.set_offset(point(now.x, (now.y + by).min(px(0.)).max(-scroll.max_offset().y)));
    window.defer(cx, |window, _| window.refresh());
}

pub struct Ringed {
    inner: Option<Stateful<Div>>,
    shown: Option<AnyElement>,
    corner: Rems,
    colour: Hsla,
    /// Whether the keyboard can get here at all.
    reachable: bool,
    /// For buttons that end one pixel before their edge: a solid line there.
    edge: Option<Hsla>,
    handle: Option<FocusHandle>,
}

/// `corner` is the radius of the box, and `strength` how strong the ring is.
pub fn ringed(inner: Stateful<Div>, look: &Look, corner: f32, strength: f32) -> Ringed {
    Ringed { inner: Some(inner), shown: None, corner: r(corner), colour: look.ring.opacity(strength), reachable: true, edge: None, handle: None }
}

impl Ringed {
    pub fn edge(mut self, colour: Hsla) -> Self {
        self.edge = Some(colour);
        self
    }

    pub fn reachable(mut self, reachable: bool) -> Self {
        self.reachable = reachable;
        self
    }

    fn inner(&mut self) -> &mut Stateful<Div> {
        self.inner.as_mut().expect("nothing changes after the layout")
    }
}

impl Styled for Ringed {
    fn style(&mut self) -> &mut StyleRefinement {
        self.inner().style()
    }
}

impl InteractiveElement for Ringed {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.inner().interactivity()
    }
}

impl StatefulInteractiveElement for Ringed {}

impl ParentElement for Ringed {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.inner().extend(elements);
    }
}

impl Element for Ringed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        let own = Element::id(self.inner.as_ref()?)?;
        Some((own, "ring").into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, id: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let mut inner = self.inner.take().expect("the layout is made once");
        if let (Some(id), true) = (id, self.reachable) {
            let handle = window.with_element_state(id, |known: Option<FocusHandle>, _| {
                let handle = known.unwrap_or_else(|| cx.focus_handle().tab_stop(true).tab_index(0));
                (handle.clone(), handle)
            });
            inner = inner.track_focus(&handle);
            self.handle = Some(handle);
        }
        let mut shown = inner.into_any_element();
        let layout = shown.request_layout(window, cx);
        self.shown = Some(shown);
        (layout, ())
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) {
        if let Some(shown) = &mut self.shown {
            shown.prepaint(window, cx);
        }
    }

    fn paint(&mut self, id: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        if let Some(shown) = &mut self.shown {
            shown.paint(window, cx);
        }
        let focused = window.last_input_was_keyboard() && self.handle.as_ref().is_some_and(|handle| handle.is_focused(window));
        // Only when the keyboard has just come here, so people can still scroll away.
        let new = id.is_some_and(|id| window.with_element_state(id, |before: Option<bool>, _| (focused && before != Some(true), focused)));
        if new {
            move_into_view(bounds, window, cx);
        }
        if !focused {
            return;
        }
        let corner = self.corner.to_pixels(window.rem_size());
        let mut line = |bounds: Bounds<Pixels>, corner: Pixels, wide: Pixels, colour: Hsla| {
            window.paint_quad(quad(bounds.dilate(wide), corner + wide, transparent_black(), wide, colour, BorderStyle::Solid));
        };
        match self.edge {
            Some(edge) => {
                line(bounds, corner, px(1.), edge);
                line(bounds.dilate(px(1.)), corner + px(1.), WIDE, self.colour);
            }
            None => line(bounds, corner, WIDE, self.colour),
        }
    }
}
