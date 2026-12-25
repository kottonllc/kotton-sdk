// SPDX-License-Identifier: Apache-2.0
//! The Kotton app kit: what an app that runs as a WebAssembly component builds against.
//!
//! ```toml
//! [lib]
//! crate-type = ["cdylib"]
//!
//! [dependencies]
//! kotton-sdk = { git = "https://github.com/kottonllc/kotton-sdk", features = ["dioxus"] }
//! ```
//!
//! Hand [`app!`] a component and it implements every export:
//!
//! ```rust,ignore
//! use kotton_sdk::prelude::*;
//!
//! #[component]
//! fn App() -> Element {
//!     rsx! { p { "hello" } }
//! }
//!
//! kotton_sdk::app!(App);
//! ```
//!
//! Or implement [`Guest`] yourself and call [`export_app!`].
//!
//! Build with `cargo build --target wasm32-wasip2 --release`.

/// The generated bindings. Public because [`export_app!`] names them from the app's
/// crate; use the modules below instead.
#[doc(hidden)]
#[allow(clippy::all, warnings)]
pub mod _generated {
    #[cfg(not(feature = "desk"))]
    wit_bindgen::generate!({
        path: "wit",
        world: "app",
        pub_export_macro: true,
    });

    #[cfg(feature = "desk")]
    wit_bindgen::generate!({
        path: "wit",
        world: "desk",
        pub_export_macro: true,
    });
}

/// The exports the host calls. Both worlds declare the same ones.
pub use _generated::Guest;

/// Export a type implementing [`Guest`] as the app. Call it once, at the crate root.
///
/// ```rust,ignore
/// kotton_sdk::export_app!(MyApp);
/// ```
#[macro_export]
macro_rules! export_app {
    ($T:ident) => {
        $crate::_generated::export!($T with_types_in $crate::_generated);
    };
}

/// File access inside a directory the host handed over.
///
/// [`preopens`](fs::preopens) returns one [`Directory`](fs::Directory) per root this app
/// was granted, and files are addressed relative to one of those. An app that was granted
/// nothing gets an empty list.
///
/// ```rust,ignore
/// let Some(notes) = kotton_sdk::fs::preopens().into_iter().next() else {
///     return Ok(()); // granted no file access
/// };
/// let body = notes.read("todo.md")?;
/// if notes.writable() {
///     notes.write("todo.md", &body)?;
/// }
/// ```
pub mod fs {
    pub use super::_generated::kotton::app::files::{preopens, DirEntry, Directory};

    use core::cell::RefCell;

    thread_local! {
        /// The app's first granted root, kept because each `preopens()` call mints
        /// fresh handles.
        static ROOT: RefCell<Option<Directory>> = const { RefCell::new(None) };
    }

    /// Run one fallible file operation against the app's first granted root.
    ///
    /// An app that holds several roots uses [`preopens`] and says which one it means.
    pub fn on_root<T>(f: impl FnOnce(&Directory) -> Result<T, String>) -> Result<T, String> {
        with_root(f)?
    }

    /// Run `f` against the app's first granted root, or answer `Err` if there is none.
    pub fn with_root<R>(f: impl FnOnce(&Directory) -> R) -> Result<R, String> {
        ROOT.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.is_none() {
                *slot = preopens().into_iter().next();
            }
            match slot.as_ref() {
                Some(dir) => Ok(f(dir)),
                None => Err("no file capability was granted to this app".to_owned()),
            }
        })
    }
}

/// The surface an app draws on.
///
/// `on_launch` receives the first [`Surface`](surface::Surface);
/// [`create_surface`](surface::create_surface) asks for another, and may be refused
/// because an instance holds a bounded number. An app using the renderer hands each one
/// to `render::init_vdom`.
///
/// ```rust,ignore
/// fn on_launch(surface: Surface, _args: Vec<(String, String)>) -> Result<(), String> {
///     surface.commit(&[])?; // an empty patch is a no-op
///     Ok(())
/// }
/// ```
pub mod surface {
    pub use super::_generated::kotton::app::surface::{create_surface, Size, Surface, SurfaceRole};
}

/// Launching another installed app, in its own sandbox and under its own grants.
///
/// Needs the `apps.launch` capability in the manifest.
pub mod app {
    pub use super::_generated::kotton::app::apps::{launch, launch_with_args};
}

/// The background, the panels and the window list.
#[cfg(feature = "desk")]
pub mod layer {
    pub use super::_generated::kotton::app::layer_surface::{
        create_background, create_panel, list_windows, raise_window, PanelEdge, Window,
    };
    pub use super::_generated::kotton::app::surface::Size;

    /// The whole frame the host sends when the window list has changed.
    pub const WINDOWS_CHANGED_FRAME: &str = r#"{"kind":"kotton:windows-changed","body":null}"#;

    /// Whether an `on_message` string says the window list has changed. If so, ask
    /// [`list_windows`] again.
    pub fn windows_changed(msg: &str) -> bool {
        msg == WINDOWS_CHANGED_FRAME
    }
}

/// The identity this device holds: read it, and change the name it goes by.
#[cfg(feature = "desk")]
pub mod identity {
    pub use super::_generated::kotton::app::identity::{
        read_identity, set_display_name, Identity, IdentityError,
    };
}

/// The devices and browsers paired to this account, and the verbs that revoke them.
///
/// ```rust,ignore
/// for d in kotton_sdk::devices::list_devices()? {
///     // `d.is_this_device` marks the one the person is holding.
/// }
/// kotton_sdk::devices::revoke_browser("kitchen laptop")?;
/// ```
#[cfg(feature = "desk")]
pub mod devices {
    pub use super::_generated::kotton::app::devices::{
        list_browsers, list_devices, revoke_browser, revoke_device, AdmittedBrowser, PairedDevice,
    };
}

/// The person's roots: what their data is divided into.
///
/// ```rust,ignore
/// for root in kotton_sdk::roots::list_roots()? {
///     let name = root.name();
///     if !root.granted() {
///         for entry in root.tree()?.list_entries("/")? { /* … */ }
///     }
/// }
/// ```
#[cfg(feature = "desk")]
pub mod roots {
    pub use super::_generated::kotton::app::roots::{
        list_roots, logged, Keeping, Residency, Root, Target, TargetMember,
    };
}

/// The network this device is on: its relay, its vaults and what it answers to. Every
/// function here reads.
#[cfg(feature = "desk")]
pub mod network {
    pub use super::_generated::kotton::app::network::{
        enrolled_vaults, operated_relays, paired_relay, this_device, DeviceReadout, OperatedRelay,
        Relay, Vault,
    };
}

#[cfg(feature = "dioxus")]
pub mod render;

#[cfg(feature = "dioxus")]
pub mod state;

#[cfg(feature = "dioxus")]
thread_local! {
    static LAUNCH_ARGS: std::cell::RefCell<Vec<(String, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    static LAST_SURFACE_ERROR: std::cell::RefCell<Option<String>> =
        const { std::cell::RefCell::new(None) };
}

/// Store the launch arguments. [`app!`] calls this.
#[cfg(feature = "dioxus")]
#[doc(hidden)]
pub fn set_launch_args(args: Vec<(String, String)>) {
    LAUNCH_ARGS.with(|a| *a.borrow_mut() = args);
}

/// The arguments the app was launched with, or an empty vec before `on_launch`.
#[cfg(feature = "dioxus")]
pub fn launch_args() -> Vec<(String, String)> {
    LAUNCH_ARGS.with(|a| a.borrow().clone())
}

/// Store the reason a patch was rejected. [`app!`] calls this from `on_surface_error`.
#[cfg(feature = "dioxus")]
#[doc(hidden)]
pub fn handle_surface_error(reason: String) {
    eprintln!("[kotton-sdk] surface error: {reason}");
    LAST_SURFACE_ERROR.with(|e| *e.borrow_mut() = Some(reason));
}

/// Take the reason the last patch was rejected, if one was since the last call.
#[cfg(feature = "dioxus")]
pub fn take_last_surface_error() -> Option<String> {
    LAST_SURFACE_ERROR.with(|e| e.borrow_mut().take())
}

/// Export a Dioxus component as the app.
///
/// The component takes no props; it reads its launch arguments with [`launch_args`].
///
/// Input goes to [`render::route_input`], so `onclick` and the other mouse listeners
/// run, and what they write through [`app_state!`] is painted. A listener that reads a
/// field's value or a key (`oninput`, `onkeydown`) is not called: for those, implement
/// [`Guest`] and read the event. An app that saves something when it ends does the same,
/// and saves it in `on_terminate`.
///
/// ```rust,ignore
/// use kotton_sdk::prelude::*;
///
/// #[component]
/// fn App() -> Element {
///     rsx! { div { "Hello Kotton" } }
/// }
///
/// kotton_sdk::app!(App);
/// ```
#[cfg(feature = "dioxus")]
#[macro_export]
macro_rules! app {
    ($Root:ident) => {
        struct _KottonApp;
        impl $crate::Guest for _KottonApp {
            fn on_launch(
                first_surface: $crate::surface::Surface,
                args: Vec<(String, String)>,
            ) -> Result<(), String> {
                let surface = $crate::render::surface_ref(first_surface);
                $crate::set_launch_args(args);
                $crate::render::init_vdom(::std::clone::Clone::clone(&surface), $Root);
                $crate::state::register_rerender(|| $crate::render::rerender());
                $crate::render::commit_component(&surface, $Root);
                Ok(())
            }
            fn on_input(
                surface: &$crate::surface::Surface,
                event: $crate::_generated::kotton::app::surface::InputEvent,
            ) {
                $crate::render::route_input(surface, event);
            }
            fn on_message(_msg: String) -> Result<(), String> {
                Ok(())
            }
            fn on_surface_error(reason: String) {
                $crate::handle_surface_error(reason);
            }
            fn on_terminate() -> Result<(), String> {
                Ok(())
            }
        }
        $crate::export_app!(_KottonApp);
    };
}

/// Declare the app's state type, and the functions that read and write it.
///
/// - `state(f)` reads
/// - `mutate(f)` writes without repainting, for a batch of writes
/// - `update(f)` writes and repaints
///
/// ```rust,ignore
/// use kotton_sdk::prelude::*;
///
/// #[derive(Default)]
/// struct MyState { count: u32 }
///
/// kotton_sdk::app_state!(MyState);
///
/// #[component]
/// fn App() -> Element {
///     let count = state(|s| s.count);
///     rsx! { button { onclick: move |_| update(|s| s.count += 1), "{count}" } }
/// }
/// ```
#[cfg(feature = "dioxus")]
#[macro_export]
macro_rules! app_state {
    ($T:ty) => {
        // An app has one model and many views of it. An instance is one thread, so a
        // thread-local is one copy however many surfaces it draws on; a dioxus
        // `GlobalSignal` would be one copy per virtual DOM.
        ::std::thread_local! {
            static __KOTTON_APP_STATE: ::std::cell::RefCell<$T> =
                ::std::cell::RefCell::new(<$T as ::std::default::Default>::default());
        }

        /// Read state. From a component body this also subscribes the component, so a
        /// later write repaints it.
        #[allow(dead_code)]
        pub(crate) fn state<__R>(f: impl FnOnce(&$T) -> __R) -> __R {
            $crate::render::subscribe_to_state();
            __KOTTON_APP_STATE.with(|__s| f(&__s.borrow()))
        }

        /// Write state without repainting. Call `kotton_sdk::state::rerender()` when the
        /// batch is done.
        #[allow(dead_code)]
        pub(crate) fn mutate(f: impl FnOnce(&mut $T)) {
            __KOTTON_APP_STATE.with(|__s| f(&mut __s.borrow_mut()));
            $crate::render::state_written();
        }

        /// Write state and repaint. Inside an event listener the repaint follows the
        /// listener.
        #[allow(dead_code)]
        pub(crate) fn update(f: impl FnOnce(&mut $T)) {
            __KOTTON_APP_STATE.with(|__s| f(&mut __s.borrow_mut()));
            $crate::render::state_written();
            if !$crate::render::in_event_dispatch() {
                $crate::state::rerender();
            }
        }
    };
}

/// `use kotton_sdk::prelude::*` in app code.
pub mod prelude {
    #[cfg(feature = "desk")]
    pub use crate::identity;
    #[cfg(feature = "dioxus")]
    pub use crate::launch_args;
    #[cfg(feature = "dioxus")]
    pub use crate::render::*;
    pub use crate::{app, fs, surface, Guest};
}
