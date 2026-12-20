use std::ffi::CString;
use std::fmt;
use std::mem;
use std::ptr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use objc2::encode::{EncodeArguments, EncodeReturn, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, MethodImplementation, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, ffi, sel};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply, NSMenu, NSMenuItem};
use objc2_foundation::{NSString, ns_string};

/// What the Dock or Cmd+Q asks of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The Dock icon was clicked while no window was visible.
    Reopen,
    /// A row of the Dock menu was chosen, by its [`DockItem::id`].
    MenuItem(String),
    /// Cmd+Q, the app menu's Quit, or the Dock's Quit. AppKit was told not to
    /// terminate, so the app quits through its own path, ending with iced's
    /// `exit()`.
    QuitRequested,
}

/// A row of the Dock menu, above macOS's own items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DockItem {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallError {
    /// AppKit's delegate and menus belong to the main thread.
    NotMainThread,
    /// The event loop hasn't set its delegate yet.
    NoDelegate,
    /// The delegate's class already has a method by this name that isn't
    /// ours, so adding it would change what another library relies on.
    Taken(Sel),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotMainThread => f.write_str("the Dock can only be set up on the main thread"),
            Self::NoDelegate => f.write_str("the app has no delegate yet"),
            Self::Taken(sel) => write!(f, "the app delegate already implements {sel}"),
        }
    }
}

impl std::error::Error for InstallError {}

type Handler = Arc<dyn Fn(Event) + Send + Sync>;

struct State {
    handler: Option<Handler>,
    items: Vec<DockItem>,
    /// The rows of the menu the Dock last asked for, which a chosen row's tag
    /// indexes, so a menu change while the menu is open can't pick another row.
    shown: Vec<DockItem>,
}

static STATE: Mutex<State> = Mutex::new(State {
    handler: None,
    items: Vec::new(),
    shown: Vec::new(),
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

fn emit(event: Event) {
    // Cloned out so the handler can call `set_dock_menu` without deadlocking.
    let handler = state().handler.clone();
    if let Some(handler) = handler {
        handler(event);
    }
}

/// Adds the Dock methods to the app delegate's class and sends their events
/// to `handler`, replacing any handler from an earlier call.
///
/// Call it on the main thread once winit has set its delegate, which it does
/// when the event loop is built: from iced, in `update`, for example on a
/// message the boot task sends. `handler` runs on the main thread inside
/// AppKit's callbacks, so it should only queue the event, as a channel send.
pub fn install(handler: impl Fn(Event) + Send + Sync + 'static) -> Result<(), InstallError> {
    let mtm = MainThreadMarker::new().ok_or(InstallError::NotMainThread)?;
    let app = NSApplication::sharedApplication(mtm);
    let delegate = app.delegate().ok_or(InstallError::NoDelegate)?;
    state().handler = Some(Arc::new(handler));
    let object: &AnyObject = (*delegate).as_ref();
    add_methods(object.class())?;
    // AppKit may have cached which methods the delegate answers when it was
    // set, so setting it again makes it look at the new ones. Nothing runs in
    // between, so winit never finds the delegate missing.
    app.setDelegate(None);
    app.setDelegate(Some(&delegate));
    Ok(())
}

/// The rows the Dock menu shows from now on, in order. An empty list leaves
/// only macOS's own items.
pub fn set_dock_menu(items: Vec<DockItem>) {
    state().items = items;
}

fn selectors() -> [Sel; 4] {
    [
        sel!(applicationShouldHandleReopen:hasVisibleWindows:),
        sel!(applicationDockMenu:),
        sel!(applicationShouldTerminate:),
        sel!(wineoDockItem:),
    ]
}

/// Adds the delegate methods to `class`. Calling it again for the same class
/// changes nothing.
pub(crate) fn add_methods(class: &AnyClass) -> Result<(), InstallError> {
    let [reopen, menu, terminate, item] = selectors();
    add(class, reopen, should_handle_reopen as ReopenFn)?;
    add(class, menu, dock_menu as DockMenuFn)?;
    add(class, terminate, should_terminate as TerminateFn)?;
    add(class, item, dock_item as DockItemFn)
}

fn add<F: MethodImplementation + Copy>(
    class: &AnyClass,
    sel: Sel,
    method: F,
) -> Result<(), InstallError> {
    let imp = erase(method);
    let types = type_encoding(&F::Return::ENCODING_RETURN, F::Arguments::ENCODINGS);
    if register(class, sel, imp, &types) {
        return Ok(());
    }
    // Already there: fine if it's ours from an earlier `install`.
    match class.instance_method(sel) {
        Some(existing) if ptr::fn_addr_eq(existing.implementation(), imp) => Ok(()),
        _ => Err(InstallError::Taken(sel)),
    }
}

/// The method's types as the runtime wants them: return, `self`, `_cmd`, then
/// the arguments. objc2 builds the same string for the classes it declares.
fn type_encoding(ret: &Encoding, args: &[Encoding]) -> CString {
    let mut types = format!("{ret}@:");
    for arg in args {
        types.push_str(&arg.to_string());
    }
    CString::new(types).expect("encodings have no NUL")
}

#[allow(unsafe_code)]
fn erase<F: MethodImplementation + Copy>(method: F) -> Imp {
    assert_eq!(mem::size_of::<F>(), mem::size_of::<Imp>());
    // SAFETY: `MethodImplementation` is sealed and only implemented for
    // `extern "C-unwind"` function pointers, which have the same size and
    // representation as `Imp`. The result is only handed to the runtime,
    // which calls it with the signature `type_encoding` describes for `F`;
    // nothing here calls it as `Imp`.
    unsafe { mem::transmute_copy(&method) }
}

#[allow(unsafe_code)]
fn register(class: &AnyClass, sel: Sel, imp: Imp, types: &CString) -> bool {
    // SAFETY: `class` is a registered class from a live object or
    // `ClassBuilder::register`. `class_addMethod` only adds and never
    // replaces, takes the runtime's own lock, and copies `types`. `imp`
    // takes exactly the arguments `types` lists, both coming from the same
    // function type in `add`, so the runtime calls it soundly.
    unsafe { ffi::class_addMethod(ptr::from_ref(class).cast_mut(), sel, imp, types.as_ptr()) }
        .as_bool()
}

// The `'static` in the function types only names them for objc2's encodings,
// which don't accept functions generic over lifetimes; the runtime calls them,
// never Rust code holding these types.
//
// The methods below never panic, since they run inside AppKit's callbacks.
// AppKit always passes a valid object or nil for each object argument, which
// is what `Option<&T>` means, and calls them on the main thread.

type ReopenFn =
    extern "C-unwind" fn(&'static AnyObject, Sel, Option<&'static NSApplication>, Bool) -> Bool;

extern "C-unwind" fn should_handle_reopen(
    _this: &AnyObject,
    _cmd: Sel,
    _app: Option<&NSApplication>,
    has_visible_windows: Bool,
) -> Bool {
    if !has_visible_windows.as_bool() {
        emit(Event::Reopen);
    }
    // AppKit still does its usual part, such as unminimizing a window.
    Bool::YES
}

type DockMenuFn =
    extern "C-unwind" fn(&'static AnyObject, Sel, Option<&'static NSApplication>) -> *mut NSMenu;

extern "C-unwind" fn dock_menu(
    this: &AnyObject,
    _cmd: Sel,
    _app: Option<&NSApplication>,
) -> *mut NSMenu {
    let Some(mtm) = MainThreadMarker::new() else {
        return ptr::null_mut();
    };
    let shown = {
        let mut state = state();
        state.shown = state.items.clone();
        state.shown.clone()
    };
    if shown.is_empty() {
        return ptr::null_mut();
    }
    // `applicationDockMenu:` returns an object the caller doesn't own.
    Retained::autorelease_return(menu(mtm, this, &shown))
}

#[allow(unsafe_code)]
fn menu(mtm: MainThreadMarker, target: &AnyObject, items: &[DockItem]) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    for (index, item) in items.iter().enumerate() {
        let title = NSString::from_str(&item.title);
        // SAFETY: the action is a selector `add_methods` gave the delegate,
        // which takes the item as its one argument.
        let row = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                NSMenuItem::alloc(mtm),
                &title,
                Some(sel!(wineoDockItem:)),
                ns_string!(""),
            )
        };
        // SAFETY: `target` is the delegate the Dock asked, which answers the
        // action. The target is weak, and the delegate outlives the menu.
        unsafe { row.setTarget(Some(target)) };
        row.setTag(isize::try_from(index).unwrap_or(isize::MAX));
        menu.addItem(&row);
    }
    menu
}

type TerminateFn = extern "C-unwind" fn(
    &'static AnyObject,
    Sel,
    Option<&'static NSApplication>,
) -> NSApplicationTerminateReply;

extern "C-unwind" fn should_terminate(
    _this: &AnyObject,
    _cmd: Sel,
    _app: Option<&NSApplication>,
) -> NSApplicationTerminateReply {
    emit(Event::QuitRequested);
    NSApplicationTerminateReply::TerminateCancel
}

type DockItemFn = extern "C-unwind" fn(&'static AnyObject, Sel, Option<&'static NSMenuItem>);

extern "C-unwind" fn dock_item(_this: &AnyObject, _cmd: Sel, sender: Option<&NSMenuItem>) {
    let Some(index) = sender.and_then(|item| usize::try_from(item.tag()).ok()) else {
        return;
    };
    let id = state().shown.get(index).map(|item| item.id.clone());
    if let Some(id) = id {
        emit(Event::MenuItem(id));
    }
}

#[cfg(test)]
mod tests;
