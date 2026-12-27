//! Long lists and documents: only what is near the visible part is made, and the rest is empty space of the same height.
//! That keeps scrolling smooth with a thousand files, or a table of a thousand rows.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::*;

/// The heights of the parts, from the last time that they were made. Parts are known by a number.
#[derive(Clone, Default)]
pub struct Heights {
    known: Rc<RefCell<HashMap<u64, Pixels>>>,
    /// Other widths and sizes of text give other heights.
    made_for: Rc<Cell<(Pixels, Pixels)>>,
}

/// Decides for one part after the other, from top to bottom.
pub struct Lazy {
    heights: Heights,
    visible: Range<Pixels>,
    y: Pixels,
}

impl Heights {
    pub fn begin(&self, scroll: &ScrollHandle, width: Pixels, window: &Window) -> Lazy {
        let made_for = (width, window.rem_size());
        if self.made_for.replace(made_for) != made_for {
            self.known.borrow_mut().clear();
        }
        // A whole window more on both sides, so there is time to make the next parts.
        let (top, view) = (-scroll.offset().y, window.viewport_size().height);
        Lazy { heights: self.clone(), visible: top - view..top + view * 2., y: px(0.) }
    }
}

impl Lazy {
    /// `guess` is the height of a part that was never made. Without it, unknown parts are always made.
    pub fn part(&mut self, key: u64, space_above: Pixels, guess: Option<Pixels>, make: impl FnOnce() -> AnyElement) -> Div {
        let height = self.heights.known.borrow().get(&key).copied().or(guess);
        let start = self.y + space_above;
        self.y = start + height.unwrap_or_default();
        let part = div().flex_none().mt(space_above);
        match height {
            Some(height) if self.y < self.visible.start || start > self.visible.end => part.h(height),
            _ => {
                let known = self.heights.known.clone();
                let measure = canvas(
                    move |bounds, _, _| {
                        known.borrow_mut().insert(key, bounds.size.height);
                    },
                    |_, (), _, _| (),
                );
                part.relative().child(make()).child(measure.absolute().inset_0())
            }
        }
    }

    /// Makes everything, for selections that go on outside of the visible part.
    pub fn make_all(&mut self) {
        self.visible = px(-1e9)..px(1e9);
    }
}
