// SPDX-License-Identifier: Apache-2.0
//! The Dioxus renderer: a virtual DOM per surface, and the patches it commits.
//!
//! A patch is a byte string whose first byte is its format:
//!
//! | Byte | Meaning                                    |
//! |------|--------------------------------------------|
//! | 0x01 | An HTML document that replaces the surface |
//! | 0x02 | A [`MutationBatch`], as JSON               |
//!
//! [`commit_css`] sends 0x01 and every render sends 0x02.

/// The component model: `rsx!`, `#[component]`, `Element` and the rest.
pub use dioxus::prelude::*;

use dioxus::dioxus_core::{AttributeValue, ElementId, WriteMutations};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::HashMap;

// ── Where a render goes ───────────────────────────────────────────────────────

/// Something a render can commit a patch to.
///
/// A trait rather than the surface resource itself, so a test on the host can stand in
/// for one. A refusal from the host is logged and not returned: the app has nothing to
/// do about it.
pub trait SurfaceSink {
    /// Push one patch.
    fn commit_patch(&self, patch: &[u8]);

    /// Which of this instance's surfaces this is.
    fn ordinal(&self) -> u32;

    /// Give the surface back to the host. Call [`forget_surface`] too, to stop drawing on
    /// it.
    fn close(&self);

    /// Ask that this surface be brought to the front. The host decides.
    fn raise(&self);

    /// Ask for a size on this surface. The compositor decides.
    fn request_size(&self, width: u32, height: u32);

    /// Say what this window is about, for the host to draw in its frame.
    fn set_title(&self, title: &str);
}

impl SurfaceSink for crate::surface::Surface {
    fn commit_patch(&self, patch: &[u8]) {
        if let Err(e) = crate::_generated::kotton::app::surface::Surface::commit(self, patch) {
            eprintln!("[kotton-sdk] surface.commit: host refused the patch: {e}");
        }
    }

    fn ordinal(&self) -> u32 {
        crate::_generated::kotton::app::surface::Surface::ordinal(self)
    }

    fn close(&self) {
        if let Err(e) = crate::_generated::kotton::app::surface::Surface::close(self) {
            eprintln!("[kotton-sdk] surface.close: host refused: {e}");
        }
    }

    fn raise(&self) {
        if let Err(e) = crate::_generated::kotton::app::surface::Surface::raise(self) {
            eprintln!("[kotton-sdk] surface.raise: host refused: {e}");
        }
    }

    fn request_size(&self, width: u32, height: u32) {
        if let Err(e) =
            crate::_generated::kotton::app::surface::Surface::request_size(self, width, height)
        {
            eprintln!("[kotton-sdk] surface.request-size: host refused: {e}");
        }
    }

    fn set_title(&self, title: &str) {
        if let Err(e) = crate::_generated::kotton::app::surface::Surface::set_title(self, title) {
            eprintln!("[kotton-sdk] surface.set-title: host refused: {e}");
        }
    }
}

/// A shared handle on a surface: the renderer keeps one and the app may keep another.
pub type SurfaceRef = std::rc::Rc<dyn SurfaceSink>;

/// Wrap the surface the host handed `on_launch` so the renderer can take it.
///
/// ```rust,ignore
/// fn on_launch(surface: Surface, args: Vec<(String, String)>) -> Result<(), String> {
///     let surface = kotton_sdk::render::surface_ref(surface);
///     kotton_sdk::render::init_vdom(surface.clone(), App);
///     kotton_sdk::render::commit_component(&surface, App);
///     Ok(())
/// }
/// ```
pub fn surface_ref(surface: crate::surface::Surface) -> SurfaceRef {
    std::rc::Rc::new(surface)
}

// ── The virtual DOMs ──────────────────────────────────────────────────────────

/// One virtual DOM and the surface it draws on.
struct Renderer {
    /// The surface's ordinal, which both the app and the host know it by. An incoming event
    /// lends the surface as a fresh handle, so the handle itself cannot be the key.
    key: u32,
    vdom: VirtualDom,
    surface: SurfaceRef,
}

/// The key a [`SurfaceRef`] is filed under.
fn key_of(surface: &SurfaceRef) -> u32 {
    surface.ordinal()
}

thread_local! {
    /// One renderer per surface, in the order they were initialised. An instance holds
    /// only a few, so a scan is enough.
    static RENDERERS: RefCell<Vec<Renderer>> = const { RefCell::new(Vec::new()) };
    /// The ordinal of the surface being rendered, or `u32::MAX` outside a render. See
    /// [`rendering_surface`].
    static RENDERING: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) };
    /// Whether a listener is running. See [`in_event_dispatch`].
    static IN_EVENT_DISPATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The id of every template seen on each surface.
    ///
    /// A template's definition is sent the first time it appears on a surface and named by
    /// id after that. The compositor keeps the definitions per surface, so the ids are per
    /// surface too.
    static TEMPLATE_IDS: RefCell<HashMap<u32, HashMap<Template, u32>>> =
        RefCell::new(HashMap::new());
}

/// Create the virtual DOM for `root`, bound to `surface`, without rendering it.
///
/// Call it at the top of `on_launch`, before anything that needs [`with_runtime`]. No-op
/// if this surface already has one.
pub fn init_vdom(surface: SurfaceRef, root: fn() -> Element) {
    // Setting the same converter again is harmless.
    dioxus::html::set_event_converter(Box::new(KottonHtmlConverter));
    let key = key_of(&surface);
    RENDERERS.with(|cell| {
        let mut rs = cell.borrow_mut();
        if rs.iter().any(|r| r.key == key) {
            return;
        }
        rs.push(Renderer {
            key,
            vdom: VirtualDom::new(root),
            surface,
        });
    });
}

/// Run `f` with the Dioxus runtime of the first surface active.
///
/// `f` may call [`rerender`]: the renderers are not borrowed while it runs.
///
/// # Panics
/// Panics if [`init_vdom`] has not been called.
pub fn with_runtime<R>(f: impl FnOnce() -> R) -> R {
    let runtime = RENDERERS.with(|cell| {
        cell.borrow()
            .first()
            .expect("with_runtime called before init_vdom")
            .vdom
            .runtime()
    });
    // The borrow has ended, so `f` may take it again.
    let _guard = RuntimeGuard::new(runtime);
    f()
}

/// Render `root` in full onto `surface`. Call it once per surface, after writing any
/// initial state; [`rerender`] does the updates.
///
/// Creates the virtual DOM if [`init_vdom`] has not.
pub fn commit_component(surface: &SurfaceRef, root: fn() -> Element) {
    let key = key_of(surface);
    RENDERERS.with(|cell| {
        let mut rs = cell.borrow_mut();
        let idx = match rs.iter().position(|r| r.key == key) {
            Some(i) => i,
            None => {
                rs.push(Renderer {
                    key,
                    vdom: VirtualDom::new(root),
                    surface: std::rc::Rc::clone(surface),
                });
                rs.len() - 1
            }
        };
        let mut s = MutationSerializer::for_surface(key);
        let _on = RenderingSurface::begin(key);
        rs[idx].vdom.rebuild(&mut s);
        s.commit(&**surface);
    });
}

/// Commit what has changed, on every surface this instance draws on.
///
/// It takes no surface because a write to the app's one model makes every view of it
/// stale. Each virtual DOM renders only its own changed components. No-op before
/// [`init_vdom`].
pub fn rerender() {
    RENDERERS.with(|cell| {
        for renderer in cell.borrow_mut().iter_mut() {
            let _on = RenderingSurface::begin(renderer.key);
            renderer.vdom.process_events();
            let mut s = MutationSerializer::for_surface(renderer.key);
            renderer.vdom.render_immediate(&mut s);
            s.commit(&*renderer.surface);
        }
    });
}

/// Stop drawing on a surface this instance has closed, by its ordinal. Answers whether
/// it was being drawn on.
///
/// Without this, every repaint keeps committing to a surface the host no longer has.
pub fn forget_surface(key: u32) -> bool {
    RENDERERS.with(|cell| {
        let mut rs = cell.borrow_mut();
        match rs.iter().position(|r| r.key == key) {
            Some(i) => {
                rs.remove(i);
                // The compositor dropped its definitions with the surface.
                TEMPLATE_IDS.with(|m| {
                    m.borrow_mut().remove(&key);
                });
                true
            }
            None => false,
        }
    })
}

/// The ordinal of the surface being rendered, or `None` outside a render.
///
/// A root is a `fn() -> Element` and takes no argument, so an app whose windows show
/// different things asks this which one it is drawing.
pub fn rendering_surface() -> Option<u32> {
    RENDERING.with(|c| match c.get() {
        u32::MAX => None,
        key => Some(key),
    })
}

/// Sets [`rendering_surface`] for one render, and restores the value it found on drop, so
/// a panic or a nested render leaves it right.
struct RenderingSurface(u32);

impl RenderingSurface {
    fn begin(key: u32) -> Self {
        RENDERING.with(|c| {
            let was = c.get();
            c.set(key);
            RenderingSurface(was)
        })
    }
}

impl Drop for RenderingSurface {
    fn drop(&mut self) {
        RENDERING.with(|c| c.set(self.0));
    }
}

/// Whether a listener is running.
///
/// Dioxus holds a borrow across a listener that a render would need, so `update()` from
/// [`app_state!`](crate::app_state) leaves the repaint to [`dispatch_dom_event`], which
/// does it once the listener returns.
pub fn in_event_dispatch() -> bool {
    IN_EVENT_DISPATCH.with(|f| f.get())
}

/// What a component subscribes to when it reads the app's state.
///
/// It is a counter and holds no state. Dioxus keeps one per virtual DOM, and
/// [`state_written`] bumps them all.
static STATE_VERSION: GlobalSignal<u64> = Signal::global(|| 0);

/// Subscribe the component being rendered to the app's state. Does nothing outside a
/// Dioxus runtime.
#[doc(hidden)]
pub fn subscribe_to_state() {
    if dioxus::dioxus_core::Runtime::current().is_ok() {
        let _ = STATE_VERSION.read();
    }
}

/// Mark every view of the app's state stale. [`rerender`] paints them.
#[doc(hidden)]
pub fn state_written() {
    let runtimes = RENDERERS.with(|cell| {
        cell.borrow()
            .iter()
            .map(|r| r.vdom.runtime())
            .collect::<Vec<_>>()
    }); // borrow released before any dioxus work
    for runtime in runtimes {
        let _guard = RuntimeGuard::new(runtime);
        let next = STATE_VERSION.peek().wrapping_add(1);
        *STATE_VERSION.write() = next;
    }
}

/// Run the listener for one mouse event, then repaint.
///
/// `surface` is the one the event happened on. An element id means something only in the
/// virtual DOM that issued it, so the surface says which one to ask. An event for a
/// surface with no renderer is logged and dropped.
pub fn dispatch_dom_event(
    surface: &dyn SurfaceSink,
    event_type: &str,
    element_id: u64,
    x: f32,
    y: f32,
) {
    let key = surface.ordinal();
    let maybe_runtime = RENDERERS.with(|cell| {
        cell.borrow()
            .iter()
            .find(|r| r.key == key)
            .map(|r| r.vdom.runtime())
    }); // immutable borrow released here
    if maybe_runtime.is_none() {
        eprintln!("[kotton-sdk] input for surface {key}, which this instance has no renderer for");
    }
    if let Some(runtime) = maybe_runtime {
        let _guard = RuntimeGuard::new(runtime.clone());
        let eid = ElementId(element_id as usize);
        // Dioxus listeners take `PlatformEventData`, which `KottonHtmlConverter` turns into
        // `MouseData`.
        let data: std::rc::Rc<dyn std::any::Any> =
            std::rc::Rc::new(PlatformEventData::new(Box::new(KottonMouseData {
                x: x as f64,
                y: y as f64,
            })));
        IN_EVENT_DISPATCH.with(|f| f.set(true));
        runtime.handle_event(event_type, Event::new(data, true), eid);
        IN_EVENT_DISPATCH.with(|f| f.set(false));
    }
    rerender();
}

/// Hand one input event to the component tree drawn on `surface`.
///
/// Mouse events go to [`dispatch_dom_event`]. Everything else is dropped: the renderer
/// builds mouse data and no other kind, so a listener that reads a field's value or a key
/// has nothing to be given. An app that needs one writes its own [`Guest`](crate::Guest)
/// and reads the event.
pub fn route_input(
    surface: &dyn SurfaceSink,
    event: crate::_generated::kotton::app::surface::InputEvent,
) {
    use crate::_generated::kotton::app::surface::InputEvent;
    if let InputEvent::Dom(dom) = event {
        if MOUSE_EVENTS.contains(&dom.event_type.as_str()) {
            dispatch_dom_event(surface, &dom.event_type, dom.element_id, dom.x, dom.y);
        }
    }
}

/// The events whose listeners take mouse data, by the name a listener is registered
/// under. The compositor sends `"click"`.
const MOUSE_EVENTS: &[&str] = &[
    "click",
    "contextmenu",
    "dblclick",
    "mousedown",
    "mouseenter",
    "mouseleave",
    "mousemove",
    "mouseout",
    "mouseover",
    "mouseup",
];

// ── Mouse data ────────────────────────────────────────────────────────────────

use dioxus::html::{
    geometry::{ClientPoint, ElementPoint, PagePoint, ScreenPoint},
    input_data::{MouseButton, MouseButtonSet},
};

struct KottonMouseData {
    x: f64,
    y: f64,
}

impl HasMouseData for KottonMouseData {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

impl InteractionLocation for KottonMouseData {
    fn client_coordinates(&self) -> ClientPoint {
        ClientPoint::new(self.x, self.y)
    }
    fn page_coordinates(&self) -> PagePoint {
        PagePoint::new(self.x, self.y)
    }
    fn screen_coordinates(&self) -> ScreenPoint {
        ScreenPoint::new(self.x, self.y)
    }
}

impl InteractionElementOffset for KottonMouseData {
    fn element_coordinates(&self) -> ElementPoint {
        ElementPoint::new(self.x, self.y)
    }
}

impl ModifiersInteraction for KottonMouseData {
    fn modifiers(&self) -> Modifiers {
        Modifiers::empty()
    }
}

impl PointerInteraction for KottonMouseData {
    fn held_buttons(&self) -> MouseButtonSet {
        MouseButtonSet::empty()
    }
    fn trigger_button(&self) -> Option<MouseButton> {
        Some(MouseButton::Primary)
    }
}

/// Turns the event data [`dispatch_dom_event`] builds into what a listener takes. Only
/// mouse events are dispatched, so only that conversion is implemented.
struct KottonHtmlConverter;

impl HtmlEventConverter for KottonHtmlConverter {
    fn convert_mouse_data(&self, event: &PlatformEventData) -> MouseData {
        let d = event
            .downcast::<KottonMouseData>()
            .expect("KottonMouseData in PlatformEventData");
        MouseData::new(KottonMouseData { x: d.x, y: d.y })
    }

    fn convert_animation_data(&self, _: &PlatformEventData) -> AnimationData {
        unimplemented!()
    }
    fn convert_clipboard_data(&self, _: &PlatformEventData) -> ClipboardData {
        unimplemented!()
    }
    fn convert_composition_data(&self, _: &PlatformEventData) -> CompositionData {
        unimplemented!()
    }
    fn convert_drag_data(&self, _: &PlatformEventData) -> DragData {
        unimplemented!()
    }
    fn convert_focus_data(&self, _: &PlatformEventData) -> FocusData {
        unimplemented!()
    }
    fn convert_form_data(&self, _: &PlatformEventData) -> FormData {
        unimplemented!()
    }
    fn convert_image_data(&self, _: &PlatformEventData) -> ImageData {
        unimplemented!()
    }
    fn convert_keyboard_data(&self, _: &PlatformEventData) -> KeyboardData {
        unimplemented!()
    }
    fn convert_media_data(&self, _: &PlatformEventData) -> MediaData {
        unimplemented!()
    }
    fn convert_mounted_data(&self, _: &PlatformEventData) -> MountedData {
        unimplemented!()
    }
    fn convert_pointer_data(&self, _: &PlatformEventData) -> PointerData {
        unimplemented!()
    }
    fn convert_resize_data(&self, _: &PlatformEventData) -> ResizeData {
        unimplemented!()
    }
    fn convert_scroll_data(&self, _: &PlatformEventData) -> ScrollData {
        unimplemented!()
    }
    fn convert_selection_data(&self, _: &PlatformEventData) -> SelectionData {
        unimplemented!()
    }
    fn convert_toggle_data(&self, _: &PlatformEventData) -> ToggleData {
        unimplemented!()
    }
    fn convert_touch_data(&self, _: &PlatformEventData) -> TouchData {
        unimplemented!()
    }
    fn convert_transition_data(&self, _: &PlatformEventData) -> TransitionData {
        unimplemented!()
    }
    fn convert_visible_data(&self, _: &PlatformEventData) -> VisibleData {
        unimplemented!()
    }
    fn convert_wheel_data(&self, _: &PlatformEventData) -> WheelData {
        unimplemented!()
    }
}

// ── The 0x02 format ───────────────────────────────────────────────────────────

/// One render's changes to a surface.
#[derive(Default, Serialize, Deserialize)]
pub struct MutationBatch {
    /// Templates this surface has not seen. They come first, so a mutation can always find
    /// the template it clones.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub templates: Vec<WireTemplate>,
    /// The changes, in the order to apply them.
    pub mutations: Vec<WireMutation>,
}

/// A Dioxus `Template`. `id` is its number on this surface.
#[derive(Serialize, Deserialize)]
pub struct WireTemplate {
    pub id: u32,
    pub roots: Vec<WireTemplateNode>,
    /// Paths from each root to its dynamic nodes.
    pub node_paths: Vec<Vec<u8>>,
    /// Paths from each root to its dynamic attributes.
    pub attr_paths: Vec<Vec<u8>>,
}

/// A Dioxus `TemplateNode`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum WireTemplateNode {
    El {
        tag: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ns: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        attrs: Vec<WireTemplateAttr>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        children: Vec<WireTemplateNode>,
    },
    Text {
        s: String,
    },
    /// A dynamic node, filled in at render time.
    Dyn {
        id: usize,
    },
    /// A dynamic text node.
    DynText {
        id: usize,
    },
}

/// A Dioxus `TemplateAttribute`.
#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum WireTemplateAttr {
    Static {
        name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ns: Option<String>,
        value: String,
    },
    /// A dynamic attribute, set by `SetAttribute`.
    Dynamic { idx: usize },
}

/// One change to the element tree.
#[derive(Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum WireMutation {
    AppendChildren {
        id: u64,
        m: u32,
    },
    AssignNodeId {
        path: Vec<u8>,
        id: u64,
    },
    CreatePlaceholder {
        id: u64,
    },
    CreateTextNode {
        value: String,
        id: u64,
    },
    /// Clone root `index` of template `tpl` and push it.
    LoadTemplate {
        tpl: u32,
        index: u32,
        id: u64,
    },
    ReplaceWith {
        id: u64,
        m: u32,
    },
    ReplacePlaceholder {
        path: Vec<u8>,
        m: u32,
    },
    InsertAfter {
        id: u64,
        m: u32,
    },
    InsertBefore {
        id: u64,
        m: u32,
    },
    SetAttribute {
        id: u64,
        name: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        ns: Option<String>,
        value: WireAttrValue,
    },
    SetText {
        id: u64,
        value: String,
    },
    NewEventListener {
        id: u64,
        name: String,
    },
    RemoveEventListener {
        id: u64,
        name: String,
    },
    Remove {
        id: u64,
    },
    PushRoot {
        id: u64,
    },
}

/// A Dioxus `AttributeValue`. Listeners travel as `NewEventListener` and
/// `RemoveEventListener` instead.
#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum WireAttrValue {
    Text { v: String },
    Float { v: f64 },
    Int { v: i64 },
    Bool { v: bool },
    None,
}

// ── Collecting mutations ──────────────────────────────────────────────────────

/// Collects the mutations of one render into a [`MutationBatch`].
#[derive(Default)]
pub struct MutationSerializer {
    batch: MutationBatch,
    /// The ordinal of the surface this batch is for, which its template ids belong to.
    key: u32,
}

impl MutationSerializer {
    fn for_surface(key: u32) -> Self {
        Self {
            batch: MutationBatch::default(),
            key,
        }
    }

    /// Serialise the batch and push it to `surface`.
    fn commit(self, surface: &dyn SurfaceSink) {
        let json = match serde_json::to_vec(&self.batch) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[kotton-sdk] surface.commit: serialisation failed: {e}");
                return;
            }
        };

        let mut patch = Vec::with_capacity(1 + json.len());
        patch.push(0x02u8);
        patch.extend_from_slice(&json);
        surface.commit_patch(&patch);
    }
}

impl WriteMutations for MutationSerializer {
    fn append_children(&mut self, id: ElementId, m: usize) {
        self.batch.mutations.push(WireMutation::AppendChildren {
            id: id.0 as u64,
            m: m as u32,
        });
    }

    fn assign_node_id(&mut self, path: &'static [u8], id: ElementId) {
        self.batch.mutations.push(WireMutation::AssignNodeId {
            path: path.to_vec(),
            id: id.0 as u64,
        });
    }

    fn create_placeholder(&mut self, id: ElementId) {
        self.batch
            .mutations
            .push(WireMutation::CreatePlaceholder { id: id.0 as u64 });
    }

    fn create_text_node(&mut self, value: &str, id: ElementId) {
        self.batch.mutations.push(WireMutation::CreateTextNode {
            value: value.to_owned(),
            id: id.0 as u64,
        });
    }

    fn load_template(&mut self, template: Template, index: usize, id: ElementId) {
        let tpl = TEMPLATE_IDS.with(|m| {
            let mut all = m.borrow_mut();
            let map = all.entry(self.key).or_default();
            if let Some(&existing) = map.get(&template) {
                return existing;
            }
            let new_id = map.len() as u32;
            map.insert(template, new_id);
            self.batch.templates.push(WireTemplate {
                id: new_id,
                roots: template.roots.iter().map(wire_template_node).collect(),
                node_paths: template.node_paths.iter().map(|p| p.to_vec()).collect(),
                attr_paths: template.attr_paths.iter().map(|p| p.to_vec()).collect(),
            });
            new_id
        });
        self.batch.mutations.push(WireMutation::LoadTemplate {
            tpl,
            index: index as u32,
            id: id.0 as u64,
        });
    }

    fn replace_node_with(&mut self, id: ElementId, m: usize) {
        self.batch.mutations.push(WireMutation::ReplaceWith {
            id: id.0 as u64,
            m: m as u32,
        });
    }

    fn replace_placeholder_with_nodes(&mut self, path: &'static [u8], m: usize) {
        self.batch.mutations.push(WireMutation::ReplacePlaceholder {
            path: path.to_vec(),
            m: m as u32,
        });
    }

    fn insert_nodes_after(&mut self, id: ElementId, m: usize) {
        self.batch.mutations.push(WireMutation::InsertAfter {
            id: id.0 as u64,
            m: m as u32,
        });
    }

    fn insert_nodes_before(&mut self, id: ElementId, m: usize) {
        self.batch.mutations.push(WireMutation::InsertBefore {
            id: id.0 as u64,
            m: m as u32,
        });
    }

    fn set_attribute(
        &mut self,
        name: &'static str,
        ns: Option<&'static str>,
        value: &AttributeValue,
        id: ElementId,
    ) {
        let wire_value = match value {
            AttributeValue::Text(t) => WireAttrValue::Text { v: t.to_string() },
            AttributeValue::Float(f) => WireAttrValue::Float { v: *f },
            AttributeValue::Int(i) => WireAttrValue::Int { v: *i },
            AttributeValue::Bool(b) => WireAttrValue::Bool { v: *b },
            // Neither a listener nor an opaque value has anything to serialise.
            AttributeValue::Listener(_) | AttributeValue::Any(_) | AttributeValue::None => {
                WireAttrValue::None
            }
        };
        self.batch.mutations.push(WireMutation::SetAttribute {
            id: id.0 as u64,
            name: name.to_owned(),
            ns: ns.map(|s| s.to_owned()),
            value: wire_value,
        });
    }

    fn set_node_text(&mut self, value: &str, id: ElementId) {
        self.batch.mutations.push(WireMutation::SetText {
            id: id.0 as u64,
            value: value.to_owned(),
        });
    }

    fn create_event_listener(&mut self, name: &'static str, id: ElementId) {
        // Dioxus says "onclick" where the compositor says "click".
        let event_name = name.strip_prefix("on").unwrap_or(name);
        self.batch.mutations.push(WireMutation::NewEventListener {
            id: id.0 as u64,
            name: event_name.to_owned(),
        });
    }

    fn remove_event_listener(&mut self, name: &'static str, id: ElementId) {
        let event_name = name.strip_prefix("on").unwrap_or(name);
        self.batch
            .mutations
            .push(WireMutation::RemoveEventListener {
                id: id.0 as u64,
                name: event_name.to_owned(),
            });
    }

    fn remove_node(&mut self, id: ElementId) {
        self.batch
            .mutations
            .push(WireMutation::Remove { id: id.0 as u64 });
    }

    fn push_root(&mut self, id: ElementId) {
        self.batch
            .mutations
            .push(WireMutation::PushRoot { id: id.0 as u64 });
    }
}

fn wire_template_node(node: &TemplateNode) -> WireTemplateNode {
    match node {
        TemplateNode::Element {
            tag,
            namespace,
            attrs,
            children,
        } => WireTemplateNode::El {
            tag: tag.to_string(),
            ns: namespace.map(|s| s.to_string()),
            attrs: attrs.iter().map(wire_template_attr).collect(),
            children: children.iter().map(wire_template_node).collect(),
        },
        TemplateNode::Text { text } => WireTemplateNode::Text {
            s: text.to_string(),
        },
        TemplateNode::Dynamic { id } => WireTemplateNode::Dyn { id: *id },
    }
}

fn wire_template_attr(attr: &TemplateAttribute) -> WireTemplateAttr {
    match attr {
        TemplateAttribute::Static {
            name,
            namespace,
            value,
        } => WireTemplateAttr::Static {
            name: name.to_string(),
            ns: namespace.map(|s| s.to_string()),
            value: value.to_string(),
        },
        TemplateAttribute::Dynamic { id } => WireTemplateAttr::Dynamic { idx: *id },
    }
}

// ── The 0x01 format ───────────────────────────────────────────────────────────

/// Send a style sheet to `surface`. Call it before the first [`commit_component`], which
/// draws into the document this establishes.
pub fn commit_css(surface: &dyn SurfaceSink, css: &str) {
    let html = format!("<html><head><style>{css}</style></head><body></body></html>");
    commit_html(surface, &html);
}

/// Replace what `surface` shows with an HTML document.
pub fn commit_html(surface: &dyn SurfaceSink, html: &str) {
    let mut patch = Vec::with_capacity(1 + html.len());
    patch.push(0x01u8);
    patch.extend_from_slice(html.as_bytes());
    surface.commit_patch(&patch);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A surface that keeps what was drawn on it.
    #[derive(Default)]
    struct Recorder {
        patches: RefCell<Vec<Vec<u8>>>,
        ordinal: u32,
    }

    impl SurfaceSink for Recorder {
        fn commit_patch(&self, patch: &[u8]) {
            self.patches.borrow_mut().push(patch.to_vec());
        }

        fn ordinal(&self) -> u32 {
            self.ordinal
        }

        // The renderer only commits; an app makes the calls below.
        fn close(&self) {}

        fn raise(&self) {}

        fn request_size(&self, _width: u32, _height: u32) {}

        fn set_title(&self, _title: &str) {}
    }

    fn recorder(ordinal: u32) -> (SurfaceRef, std::rc::Rc<Recorder>) {
        let rec = std::rc::Rc::new(Recorder {
            patches: RefCell::new(Vec::new()),
            ordinal,
        });
        (std::rc::Rc::clone(&rec) as SurfaceRef, rec)
    }

    fn empty() -> Element {
        rsx! { div {} }
    }

    /// Forgets every renderer at the end of a test.
    ///
    /// Dropping a `VirtualDom` reaches for a Dioxus thread-local, and thread-locals are
    /// destroyed in no fixed order, so one left for the end of the thread can panic there and
    /// hide the test's own message.
    struct LeakRenderer;

    impl Drop for LeakRenderer {
        fn drop(&mut self) {
            RENDERERS.with(|cell| std::mem::forget(std::mem::take(&mut *cell.borrow_mut())));
        }
    }

    #[test]
    fn a_render_commits_to_the_surface_it_was_given() {
        let _leak = LeakRenderer;
        let (surface, rec) = recorder(0);
        commit_component(&surface, empty);

        let patches = rec.patches.borrow();
        assert_eq!(patches.len(), 1, "one rebuild, one patch");
        assert_eq!(
            patches[0].first().copied(),
            Some(0x02),
            "a component rebuild is a 0x02 mutation batch"
        );
    }

    #[test]
    fn the_same_render_path_can_be_pointed_at_another_surface() {
        let _leak = LeakRenderer;
        let (first, a) = recorder(0);
        let (second, b) = recorder(1);

        commit_css(&*first, "body { color: red }");
        commit_component(&first, empty);
        assert_eq!(a.patches.borrow().len(), 2, "a CSS preamble and a rebuild");
        assert_eq!(a.patches.borrow()[0].first().copied(), Some(0x01));
        assert!(
            String::from_utf8_lossy(&a.patches.borrow()[0]).contains("color: red"),
            "the preamble should carry the CSS it was given"
        );
        assert!(
            b.patches.borrow().is_empty(),
            "a surface nobody drew on receives nothing"
        );

        commit_component(&second, empty);
        assert_eq!(
            b.patches.borrow().len(),
            1,
            "the render went to the surface this call named"
        );
        assert_eq!(
            a.patches.borrow().len(),
            2,
            "and the first surface received nothing more"
        );
    }

    /// `rerender` takes no surface, so the binding made at `init_vdom` has to carry it.
    #[test]
    fn a_rerender_lands_on_the_bound_surface() {
        let _leak = LeakRenderer;
        let (surface, rec) = recorder(0);
        init_vdom(std::rc::Rc::clone(&surface), empty);
        commit_component(&surface, empty);
        let after_initial = rec.patches.borrow().len();
        assert_eq!(after_initial, 1, "the rebuild goes to the bound surface");

        // Nothing has changed, so this commits an empty batch. What is under test is where it
        // goes.
        rerender();
        assert!(
            rec.patches.borrow().len() > after_initial,
            "a rerender must reach the surface the renderer was bound to"
        );
    }

    #[test]
    fn two_surfaces_of_one_instance_render_from_their_own_roots() {
        let _leak = LeakRenderer;
        let (first, a) = recorder(0);
        let (second, b) = recorder(1);

        fn one() -> Element {
            rsx! { div { "one" } }
        }
        fn two() -> Element {
            rsx! { span { "two" } }
        }

        init_vdom(std::rc::Rc::clone(&first), one);
        init_vdom(std::rc::Rc::clone(&second), two);
        commit_component(&first, one);
        commit_component(&second, two);

        assert_eq!(
            a.patches.borrow().len(),
            1,
            "one rebuild on the first surface"
        );
        assert_eq!(b.patches.borrow().len(), 1, "one rebuild on the second");
        let first_text = String::from_utf8_lossy(&a.patches.borrow()[0]).into_owned();
        let second_text = String::from_utf8_lossy(&b.patches.borrow()[0]).into_owned();
        assert!(
            first_text.contains("one") && !first_text.contains("two"),
            "the first surface drew its own root: {first_text}"
        );
        assert!(
            second_text.contains("two") && !second_text.contains("one"),
            "the second surface drew its own root: {second_text}"
        );
    }

    /// The app has one model, however many surfaces show it.
    mod state_is_per_instance {
        use super::*;

        #[derive(Default)]
        pub(crate) struct Counter {
            n: u32,
        }

        crate::app_state!(Counter);

        fn counter_view() -> Element {
            let n = state(|s| s.n);
            rsx! { div { "{n}" } }
        }

        fn last(rec: &std::rc::Rc<Recorder>) -> String {
            String::from_utf8_lossy(rec.patches.borrow().last().expect("a patch")).into_owned()
        }

        #[test]
        fn one_write_reaches_both_surfaces_of_one_instance() {
            let _leak = LeakRenderer;
            let (first, a) = recorder(0);
            let (second, b) = recorder(1);

            init_vdom(std::rc::Rc::clone(&first), counter_view);
            init_vdom(std::rc::Rc::clone(&second), counter_view);
            crate::state::register_rerender(rerender);
            commit_component(&first, counter_view);
            commit_component(&second, counter_view);
            assert!(
                last(&a).contains('0') && last(&b).contains('0'),
                "both start at 0"
            );

            update(|s| s.n = 7);

            assert!(
                last(&a).contains('7'),
                "the surface the write was 'nearest' shows it: {}",
                last(&a)
            );
            assert!(
                last(&b).contains('7'),
                "and so does the other view of the same model — a second copy of \
                 the state is what this asserts against: {}",
                last(&b)
            );
        }

        #[test]
        fn state_is_readable_with_no_virtual_dom_at_all() {
            let _leak = LeakRenderer;
            mutate(|s| s.n = 3);
            assert_eq!(state(|s| s.n), 3);
        }
    }

    /// The element id is the same on both surfaces, so only the surface can say which tree is
    /// meant.
    #[test]
    fn a_click_lands_on_the_surface_it_happened_on() {
        let _leak = LeakRenderer;

        thread_local! {
            static CLICKED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
        }

        fn note(which: &'static str) {
            CLICKED.with(|c| c.borrow_mut().push(which));
        }

        fn first_root() -> Element {
            rsx! { div { onclick: move |_| note("first"), "one" } }
        }
        fn second_root() -> Element {
            rsx! { div { onclick: move |_| note("second"), "two" } }
        }

        let (first, _a) = recorder(0);
        let (second, _b) = recorder(1);
        init_vdom(std::rc::Rc::clone(&first), first_root);
        init_vdom(std::rc::Rc::clone(&second), second_root);
        commit_component(&first, first_root);
        commit_component(&second, second_root);

        dispatch_dom_event(&*second, "click", 1, 0.0, 0.0);

        assert_eq!(
            CLICKED.with(|c| c.borrow().clone()),
            vec!["second"],
            "the event must reach the renderer bound to the surface it happened on, and no other"
        );

        dispatch_dom_event(&*first, "click", 1, 0.0, 0.0);
        assert_eq!(
            CLICKED.with(|c| c.borrow().clone()),
            vec!["second", "first"],
            "and the first surface's own click still reaches the first"
        );
    }

    #[test]
    fn a_repaint_reaches_every_surface_the_instance_holds() {
        let _leak = LeakRenderer;
        let (first, a) = recorder(0);
        let (second, b) = recorder(1);

        init_vdom(std::rc::Rc::clone(&first), empty);
        init_vdom(std::rc::Rc::clone(&second), empty);
        commit_component(&first, empty);
        commit_component(&second, empty);
        let (before_a, before_b) = (a.patches.borrow().len(), b.patches.borrow().len());

        rerender();
        assert!(
            a.patches.borrow().len() > before_a && b.patches.borrow().len() > before_b,
            "a repaint that reached only one surface leaves the other showing stale state"
        );
    }

    /// A component handed to [`app!`](crate::app!) hears a click, and paints what it did.
    ///
    /// The macro's expansion is compiled here. Its exports take the host's surface, which has
    /// no working methods off wasm, so the tests make the calls the exports make, with a
    /// recorder as the surface.
    mod app_macro_routes_input {
        use super::*;
        use crate::_generated::kotton::app::surface::{DomEvent, InputEvent};

        #[derive(Default)]
        pub(crate) struct Presses {
            n: u32,
        }

        crate::app_state!(Presses);

        fn pressable() -> Element {
            let n = state(|s| s.n);
            rsx! { button { onclick: move |_| update(|s| s.n += 1), "pressed {n}" } }
        }

        crate::app!(pressable);

        fn last(rec: &std::rc::Rc<Recorder>) -> String {
            String::from_utf8_lossy(rec.patches.borrow().last().expect("a patch")).into_owned()
        }

        #[test]
        fn a_click_reaches_a_component_exported_through_app() {
            let _leak = LeakRenderer;
            let (surface, rec) = recorder(0);

            // As `on_launch` does.
            init_vdom(std::rc::Rc::clone(&surface), pressable);
            crate::state::register_rerender(rerender);
            commit_component(&surface, pressable);
            assert!(
                last(&rec).contains("pressed 0"),
                "drawn once: {}",
                last(&rec)
            );

            // As `on_input` does.
            route_input(
                &*surface,
                InputEvent::Dom(DomEvent {
                    element_id: 1,
                    event_type: "click".to_owned(),
                    x: 4.0,
                    y: 2.0,
                    value: None,
                }),
            );

            assert_eq!(state(|s| s.n), 1, "the button's onclick ran once");
            assert!(
                last(&rec).contains("pressed 1"),
                "and what it wrote was painted on the surface the click happened on: {}",
                last(&rec)
            );
        }

        /// The compositor sends `"input"` with a field's value. The renderer has no form data to
        /// give a listener, so the event is dropped.
        #[test]
        fn an_input_event_is_dropped_and_a_click_beside_it_still_lands() {
            let _leak = LeakRenderer;

            thread_local! {
                static TYPED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
            }

            fn form() -> Element {
                let n = state(|s| s.n);
                rsx! {
                    div {
                        input { oninput: move |_| TYPED.with(|t| t.set(t.get() + 1)) }
                        button { onclick: move |_| update(|s| s.n += 1), "pressed {n}" }
                    }
                }
            }

            /// The element a listener of this name was registered on.
            fn listener(rec: &std::rc::Rc<Recorder>, name: &str) -> u64 {
                let patches = rec.patches.borrow();
                let batch: MutationBatch =
                    serde_json::from_slice(&patches[0][1..]).expect("a 0x02 batch");
                batch
                    .mutations
                    .iter()
                    .find_map(|m| match m {
                        WireMutation::NewEventListener { id, name: n } if n == name => Some(*id),
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("no {name} listener in the rebuild"))
            }

            let (surface, rec) = recorder(0);
            init_vdom(std::rc::Rc::clone(&surface), form);
            commit_component(&surface, form);
            let field = listener(&rec, "input");
            let button = listener(&rec, "click");

            route_input(
                &*surface,
                InputEvent::Dom(DomEvent {
                    element_id: field,
                    event_type: "input".to_owned(),
                    x: 0.0,
                    y: 0.0,
                    value: Some("typed".to_owned()),
                }),
            );
            assert_eq!(
                TYPED.with(|t| t.get()),
                0,
                "the oninput listener was not called"
            );

            route_input(
                &*surface,
                InputEvent::Dom(DomEvent {
                    element_id: button,
                    event_type: "click".to_owned(),
                    x: 4.0,
                    y: 2.0,
                    value: None,
                }),
            );
            assert_eq!(state(|s| s.n), 1, "the button's onclick ran once");
            assert!(
                last(&rec).contains("pressed 1"),
                "and was painted: {}",
                last(&rec)
            );
        }
    }
}
