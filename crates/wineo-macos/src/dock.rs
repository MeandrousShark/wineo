use std::ffi::CString;
use std::fmt;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use objc2::encode::{EncodeArguments, EncodeReturn, Encoding};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, MethodImplementation, Sel};
use objc2::{MainThreadMarker, MainThreadOnly, ffi, sel};
use objc2_app_kit::{NSApplication, NSApplicationTerminateReply, NSMenu, NSMenuItem};
use objc2_foundation::{NSArray, NSRunLoopCommonModes, NSString, ns_string};

/// What the Dock or Cmd+Q asks of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// The Dock icon was clicked while no window was visible.
    Reopen,
    /// A row of the Dock menu was chosen, by its [`DockItem::id`].
    MenuItem(String),
    /// Cmd+Q, the app menu's Quit, the Dock's Quit, or a logout or shutdown.
    /// AppKit was told to wait (`TerminateLater`), so the app decides through
    /// its own path and answers with [`reply_to_quit`].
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
    /// The delegate's class, or one it inherits from, already answers this
    /// selector with something that isn't ours, so adding it would change
    /// what another library relies on. Nothing was changed.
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

type Handler = Arc<dyn Fn(Event) -> bool + Send + Sync>;

struct State {
    handler: Option<Handler>,
    items: Vec<DockItem>,
    quit: Quit,
}

static STATE: Mutex<State> = Mutex::new(State {
    handler: None,
    items: Vec::new(),
    quit: Quit::NONE,
});

/// Where a quit AppKit asked about stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Quit {
    /// Inside `applicationShouldTerminate:`, before it has answered.
    asking: bool,
    /// AppKit was told `TerminateLater` and waits for the reply.
    pending: bool,
    /// The app's answer, until AppKit has it.
    answer: Option<bool>,
}

/// What became of an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reply {
    /// Nothing waits on it, or an earlier answer counts.
    Ignored,
    /// `applicationShouldTerminate:` hands it to AppKit as it returns.
    Taken,
    /// AppKit waits, so it has to be delivered.
    Deliver,
}

impl Quit {
    /// AppKit waits on an answer nobody has given yet.
    pub(crate) fn waiting(&self) -> bool {
        (self.asking || self.pending) && self.answer.is_none()
    }

    pub(crate) const NONE: Quit = Quit {
        asking: false,
        pending: false,
        answer: None,
    };

    /// AppKit asks. False when it already waits on an answer, which this
    /// request can't add to.
    pub(crate) fn ask(&mut self) -> bool {
        if self.asking || self.pending {
            return false;
        }
        self.asking = true;
        self.answer = None;
        true
    }

    /// What `applicationShouldTerminate:` answers once the handler has
    /// heard, or not heard (none set, or it panicked), of the request.
    pub(crate) fn asked(&mut self, heard: bool) -> NSApplicationTerminateReply {
        self.asking = false;
        match self.answer.take() {
            // The handler replied before AppKit was answered.
            Some(true) => NSApplicationTerminateReply::TerminateNow,
            Some(false) => NSApplicationTerminateReply::TerminateCancel,
            None if heard => {
                self.pending = true;
                NSApplicationTerminateReply::TerminateLater
            }
            // Nobody would ever answer, and AppKit would wait forever.
            None => NSApplicationTerminateReply::TerminateCancel,
        }
    }

    /// Takes the app's answer. Only the first answer to a request counts.
    pub(crate) fn reply(&mut self, quit: bool) -> Reply {
        if self.answer.is_some() {
            return Reply::Ignored;
        }
        if self.asking {
            self.answer = Some(quit);
            Reply::Taken
        } else if self.pending {
            self.answer = Some(quit);
            Reply::Deliver
        } else {
            Reply::Ignored
        }
    }

    /// The answer to hand AppKit, once.
    pub(crate) fn deliver(&mut self) -> Option<bool> {
        if !self.pending {
            return None;
        }
        let answer = self.answer.take()?;
        self.pending = false;
        Some(answer)
    }
}

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The old handler drops after `STATE` is released, so a `Drop` of something
/// it owned may call `set_dock_menu`.
fn set_handler(handler: Handler) {
    let old = state().handler.replace(handler);
    drop(old);
}

/// Sends `event` to the handler. False when there is none, or it says the
/// app won't hear the event.
fn emit(event: Event) -> bool {
    // Cloned out so the handler can call `set_dock_menu` without deadlocking.
    let handler = state().handler.clone();
    handler.is_some_and(|handler| handler(event))
}

/// Adds the Dock methods to the app delegate's class and sends their events
/// to `handler`, replacing any handler from an earlier call.
///
/// Call it on the main thread once winit has set its delegate, which it does
/// when the event loop is built: from iced, in `update`, for example on a
/// message the boot task sends. `handler` runs on the main thread inside
/// AppKit's callbacks, so it should only queue the event, as a channel send,
/// and return whether the app will hear it: AppKit only waits on an answer
/// to a quit the app heard of.
pub fn install(
    handler: impl Fn(Event) -> bool + Send + Sync + 'static,
) -> Result<(), InstallError> {
    let mtm = MainThreadMarker::new().ok_or(InstallError::NotMainThread)?;
    let app = NSApplication::sharedApplication(mtm);
    let delegate = app.delegate().ok_or(InstallError::NoDelegate)?;
    let object: &AnyObject = (*delegate).as_ref();
    install_on(object.class(), Arc::new(handler))?;
    // Kept as a precaution, not proven needed: AppKit may cache which
    // methods a delegate answers when it is set, and setting it again makes
    // it look at the new ones. Without this, `terminate:` still asks the new
    // method (the headless test passes), but the Dock's reopen and menu
    // requests can't be tested headlessly, and setting the same delegate
    // again costs nothing. Nothing runs in between, so winit never finds the
    // delegate missing.
    app.setDelegate(None);
    app.setDelegate(Some(&delegate));
    Ok(())
}

/// Adds the methods to `class`, then stores `handler`; on an error neither
/// happens.
fn install_on(class: &AnyClass, handler: Handler) -> Result<(), InstallError> {
    add_methods(class)?;
    set_handler(handler);
    Ok(())
}

/// The rows the Dock menu shows from now on, in order. An empty list leaves
/// only macOS's own items.
pub fn set_dock_menu(items: Vec<DockItem>) {
    state().items = items;
}

/// Whether AppKit waits on an answer to a quit that nobody has given yet, so
/// an app can tell a [`Event::QuitRequested`] it still has to answer from
/// one already answered.
pub fn quit_waiting() -> bool {
    state().quit.waiting()
}

/// The app's answer to the [`Event::QuitRequested`] AppKit waits on: `true`
/// lets AppKit terminate the app, `false` keeps it running and lets a logout
/// or shutdown know it was cancelled. Only the first answer to a request
/// counts. One with no request waiting, or off the main thread, does nothing.
/// Returns whether this answer goes to AppKit, so an app whose yes didn't
/// can exit by itself.
///
/// AppKit gets the answer on a later turn of the main run loop, never inside
/// this call. A yes terminates the app from inside AppKit, which first tells
/// winit through `applicationWillTerminate:`, and winit panics when that
/// arrives while its event handler runs, as it does around iced's `update`,
/// where the app replies from.
#[must_use]
pub fn reply_to_quit(quit: bool) -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    let reply = state().quit.reply(quit);
    match reply {
        Reply::Ignored => return false,
        Reply::Taken => return true,
        Reply::Deliver => {}
    }
    let app = NSApplication::sharedApplication(mtm);
    let delegate = app.delegate();
    let object: Option<&AnyObject> = delegate.as_deref().map(AsRef::as_ref);
    match object {
        Some(object) if can_schedule_reply(object) => {
            schedule_reply(object);
            true
        }
        // Another delegate took over since `install`, so the one that
        // asked is gone and nothing would deliver the answer.
        _ => {
            let _ = state().quit.deliver();
            false
        }
    }
}

/// The delegate has the reply method `add_methods` gives, and NSObject's
/// perform, which a delegate that isn't an NSObject (an NSProxy) lacks.
fn can_schedule_reply(delegate: &AnyObject) -> bool {
    let class = delegate.class();
    class.responds_to(sel!(wineoReplyToQuit:))
        && class.responds_to(sel!(performSelectorOnMainThread:withObject:waitUntilDone:modes:))
}

#[allow(unsafe_code)]
fn schedule_reply(delegate: &AnyObject) {
    // SAFETY: Foundation's constant mode name, an immutable NSString that
    // lives for the whole process.
    let common = unsafe { NSRunLoopCommonModes };
    // The common modes include `NSModalPanelRunLoopMode`, which AppKit's
    // wait for the answer runs the run loop in.
    let modes = NSArray::from_slice(&[common]);
    let nothing: Option<&AnyObject> = None;
    // SAFETY: the delegate answers
    // `performSelectorOnMainThread:withObject:waitUntilDone:modes:`, which is
    // NSObject's (checked by the caller with `can_schedule_reply`). Its
    // selector is one `add_methods` gave this delegate's class (checked too),
    // which takes one object argument and ignores it, so nil is fine. The
    // run loop retains the delegate and the modes until the call is done.
    unsafe {
        let () = msg_send![
            delegate,
            performSelectorOnMainThread: sel!(wineoReplyToQuit:),
            withObject: nothing,
            waitUntilDone: Bool::NO,
            modes: &*modes,
        ];
    }
}

fn selectors() -> [Sel; 5] {
    [
        sel!(applicationShouldHandleReopen:hasVisibleWindows:),
        sel!(applicationDockMenu:),
        sel!(applicationShouldTerminate:),
        sel!(wineoDockItem:),
        sel!(wineoReplyToQuit:),
    ]
}

/// Adds the delegate methods to `class`, all or none: every selector is
/// checked first, including what the class inherits. Calling it again for the
/// same class changes nothing.
pub(crate) fn add_methods(class: &AnyClass) -> Result<(), InstallError> {
    let [reopen, menu, terminate, item, reply] = selectors();
    let methods = [
        method(reopen, should_handle_reopen as ReopenFn),
        method(menu, dock_menu as DockMenuFn),
        method(terminate, should_terminate as TerminateFn),
        method(item, dock_item as DockItemFn),
        method(reply, deliver_reply as ReplyFn),
    ];
    let mut missing = Vec::new();
    for method in methods {
        match class.instance_method(method.sel) {
            None => missing.push(method),
            Some(existing) if ptr::fn_addr_eq(existing.implementation(), method.imp) => {}
            Some(_) => return Err(InstallError::Taken(method.sel)),
        }
    }
    for method in missing {
        // Only fails if another thread added the selector since the check.
        if !register(class, method.sel, method.imp, &method.types) {
            return Err(InstallError::Taken(method.sel));
        }
    }
    Ok(())
}

struct Method {
    sel: Sel,
    imp: Imp,
    types: CString,
}

fn method<F: MethodImplementation + Copy>(sel: Sel, function: F) -> Method {
    Method {
        sel,
        imp: erase(function),
        types: type_encoding(&F::Return::ENCODING_RETURN, F::Arguments::ENCODINGS),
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
    // SAFETY: `MethodImplementation` is sealed and implemented only for
    // `extern "C"` and `extern "C-unwind"` function pointers, all of which
    // are a plain code address with the same size and representation as
    // `Imp` (the size is asserted above). Transmuting one function pointer
    // type to another is sound; calling through the wrong type wouldn't be,
    // but nothing here calls it: it is only handed to the runtime, which
    // calls it with the arguments its selector's caller passes.
    unsafe { mem::transmute_copy(&method) }
}

#[allow(unsafe_code)]
fn register(class: &AnyClass, sel: Sel, imp: Imp, types: &CString) -> bool {
    // SAFETY: `class` is a registered class, from a live object or
    // `ClassBuilder::register`. `class_addMethod` only adds and never
    // replaces, takes the runtime's own lock, and copies `types`, which
    // `method` built from the same function type as `imp`. For each of the
    // five selectors that type is what AppKit's caller passes: the receiver,
    // `_cmd`, then an `NSApplication` (or the sender `id` for the row
    // action, or the ignored object of the reply's perform) and the reopen
    // `BOOL`, returning `BOOL`, `NSMenu *`, `NSApplicationTerminateReply`,
    // or nothing, as AppKit and Foundation declare them.
    unsafe { ffi::class_addMethod(ptr::from_ref(class).cast_mut(), sel, imp, types.as_ptr()) }
        .as_bool()
}

// The `'static` in the function types only names them for objc2's encodings,
// which don't accept functions generic over lifetimes; the runtime calls them,
// never Rust code holding these types.
//
// AppKit always passes a valid object or nil for each object argument, which
// is what `Option<&T>` means, and calls these on the main thread. They are
// `extern "C"` and run their bodies under `guarded`, so a panic (the app's
// handler, say) never unwinds into AppKit: it is caught and the callback
// still gives its usual answer, and anything that still escaped would abort
// rather than unwind.

/// Runs `body`, or answers `fallback` if it panics.
fn guarded<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    panic::catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|payload| {
        // Dropping the payload could panic again outside `catch_unwind`,
        // which would abort here instead of answering.
        mem::forget(payload);
        fallback
    })
}

type ReopenFn =
    extern "C" fn(&'static AnyObject, Sel, Option<&'static NSApplication>, Bool) -> Bool;

extern "C" fn should_handle_reopen(
    _this: &AnyObject,
    _cmd: Sel,
    _app: Option<&NSApplication>,
    has_visible_windows: Bool,
) -> Bool {
    guarded((), || {
        if !has_visible_windows.as_bool() {
            let _ = emit(Event::Reopen);
        }
    });
    // AppKit still does its usual part, such as unminimizing a window.
    Bool::YES
}

type DockMenuFn =
    extern "C" fn(&'static AnyObject, Sel, Option<&'static NSApplication>) -> *mut NSMenu;

extern "C" fn dock_menu(this: &AnyObject, _cmd: Sel, _app: Option<&NSApplication>) -> *mut NSMenu {
    guarded(ptr::null_mut(), || {
        let Some(mtm) = MainThreadMarker::new() else {
            return ptr::null_mut();
        };
        let items = state().items.clone();
        if items.is_empty() {
            return ptr::null_mut();
        }
        // `applicationDockMenu:` returns an object the caller doesn't own.
        Retained::autorelease_return(menu(mtm, this, &items))
    })
}

#[allow(unsafe_code)]
fn menu(mtm: MainThreadMarker, target: &AnyObject, items: &[DockItem]) -> Retained<NSMenu> {
    let menu = NSMenu::new(mtm);
    for item in items {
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
        // The row carries its own id, so a row of a menu opened before the
        // rows changed still picks what it showed.
        let id = NSString::from_str(&item.id);
        // SAFETY: the row action reads the represented object as an
        // NSString, and ignores anything else.
        unsafe { row.setRepresentedObject(Some(&id)) };
        menu.addItem(&row);
    }
    menu
}

type TerminateFn = extern "C" fn(
    &'static AnyObject,
    Sel,
    Option<&'static NSApplication>,
) -> NSApplicationTerminateReply;

/// Asks the app and has AppKit wait for its answer, so a logout or shutdown
/// waits on the close prompt instead of being cancelled.
extern "C" fn should_terminate(
    _this: &AnyObject,
    _cmd: Sel,
    _app: Option<&NSApplication>,
) -> NSApplicationTerminateReply {
    if !state().quit.ask() {
        // AppKit already waits on an answer, which this request can't
        // share, and the app is already deciding. Telling it again could
        // cut that short, or bring back a prompt it was just told no to.
        return NSApplicationTerminateReply::TerminateCancel;
    }
    let heard = guarded(false, || emit(Event::QuitRequested));
    state().quit.asked(heard)
}

type ReplyFn = extern "C" fn(&'static AnyObject, Sel, Option<&'static AnyObject>);

/// The app's answer reaching AppKit, a run loop turn after `reply_to_quit`.
/// Anyone may send this, so it only hands over an answer that is waiting.
extern "C" fn deliver_reply(_this: &AnyObject, _cmd: Sel, _object: Option<&AnyObject>) {
    guarded((), || {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let answer = state().quit.deliver();
        if let Some(quit) = answer {
            NSApplication::sharedApplication(mtm).replyToApplicationShouldTerminate(quit);
        }
    });
}

type DockItemFn = extern "C" fn(&'static AnyObject, Sel, Option<&'static AnyObject>);

/// Anyone may send the action, so the sender is only trusted once it is
/// checked to be a menu item carrying a string.
extern "C" fn dock_item(_this: &AnyObject, _cmd: Sel, sender: Option<&AnyObject>) {
    guarded((), || {
        let id = sender
            .and_then(|sender| sender.downcast_ref::<NSMenuItem>())
            .and_then(|item| item.representedObject())
            .and_then(|object| object.downcast::<NSString>().ok());
        if let Some(id) = id {
            let _ = emit(Event::MenuItem(id.to_string()));
        }
    });
}

#[cfg(test)]
mod tests;
