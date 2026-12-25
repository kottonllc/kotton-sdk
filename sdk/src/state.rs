// SPDX-License-Identifier: Apache-2.0
//! The repaint hook behind [`app_state!`](crate::app_state).

thread_local! {
    static RERENDER_FN: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        std::cell::RefCell::new(None);
}

/// Register the function that repaints the UI.
///
/// [`app!`](crate::app!) does this. An app with its own [`Guest`](crate::Guest) calls it
/// once from `on_launch`.
pub fn register_rerender(f: impl Fn() + 'static) {
    RERENDER_FN.with(|r| *r.borrow_mut() = Some(Box::new(f)));
}

/// Repaint with the function given to [`register_rerender`], or do nothing if there is
/// none.
///
/// `update()` from [`app_state!`](crate::app_state) writes and repaints in one step. Call
/// this after a batch of `mutate()` calls.
pub fn rerender() {
    RERENDER_FN.with(|r| {
        if let Some(f) = r.borrow().as_ref() {
            f();
        }
    });
}
