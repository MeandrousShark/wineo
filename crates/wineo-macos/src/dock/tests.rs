#![allow(unsafe_code)]

use std::ffi::CStr;
use std::sync::mpsc;

use objc2::encode::Encode;
use objc2::runtime::{ClassBuilder, NSObject};
use objc2::{ClassType, msg_send};

use super::*;

// The handler and menu rows are process-wide, so tests that use them take turns.
static TURN: Mutex<()> = Mutex::new(());

fn scratch_class(name: &CStr) -> &'static AnyClass {
    ClassBuilder::new(name, NSObject::class())
        .expect("a new class name")
        .register()
}

fn new_object(class: &AnyClass) -> Retained<AnyObject> {
    // SAFETY: an NSObject subclass with no ivars answers `new`.
    unsafe { msg_send![class, new] }
}

/// Points the handler at a channel, as `install` would.
fn listen() -> mpsc::Receiver<Event> {
    let (sender, receiver) = mpsc::channel();
    let sender = Mutex::new(sender);
    state().handler = Some(Arc::new(move |event| {
        let _ = sender.lock().unwrap().send(event);
    }));
    receiver
}

fn nil() -> *mut AnyObject {
    ptr::null_mut()
}

#[test]
fn adds_every_method_to_a_class_that_lacks_them() {
    let class = scratch_class(c"WineoDockScratchAdds");
    for sel in selectors() {
        assert!(!class.responds_to(sel), "{sel} before");
    }
    add_methods(class).unwrap();
    for sel in selectors() {
        assert!(class.responds_to(sel), "{sel} after");
    }
    // Again, as a second `install` would.
    add_methods(class).unwrap();
}

#[test]
fn refuses_a_method_the_class_already_has() {
    extern "C-unwind" fn theirs(
        _: &AnyObject,
        _: Sel,
        _: Option<&NSApplication>,
    ) -> NSApplicationTerminateReply {
        NSApplicationTerminateReply::TerminateNow
    }
    let mut builder = ClassBuilder::new(c"WineoDockScratchTaken", NSObject::class()).unwrap();
    // SAFETY: the function's types match what the selector is called with.
    unsafe { builder.add_method(sel!(applicationShouldTerminate:), theirs as TerminateFn) };
    let class = builder.register();
    assert_eq!(
        add_methods(class),
        Err(InstallError::Taken(sel!(applicationShouldTerminate:)))
    );
}

#[test]
fn quit_asks_the_app_and_cancels_termination() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let class = scratch_class(c"WineoDockScratchQuit");
    add_methods(class).unwrap();
    let events = listen();
    let object = new_object(class);
    // SAFETY: the method was added with these types.
    let reply: NSApplicationTerminateReply =
        unsafe { msg_send![&*object, applicationShouldTerminate: nil()] };
    assert_eq!(reply, NSApplicationTerminateReply::TerminateCancel);
    assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
    assert!(events.try_recv().is_err());
}

#[test]
fn reopen_only_without_a_visible_window() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let class = scratch_class(c"WineoDockScratchReopen");
    add_methods(class).unwrap();
    let events = listen();
    let object = new_object(class);
    for (visible, expected) in [(Bool::YES, None), (Bool::NO, Some(Event::Reopen))] {
        // SAFETY: the method was added with these types.
        let handled: Bool = unsafe {
            msg_send![&*object, applicationShouldHandleReopen: nil(), hasVisibleWindows: visible]
        };
        assert!(handled.as_bool());
        assert_eq!(events.try_recv().ok(), expected, "visible: {visible:?}");
    }
}

#[test]
fn rows_off_the_main_thread_or_without_a_sender_do_nothing() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let class = scratch_class(c"WineoDockScratchQuiet");
    add_methods(class).unwrap();
    let events = listen();
    set_dock_menu(vec![DockItem {
        id: "game".into(),
        title: "Play Game".into(),
    }]);
    let object = new_object(class);
    // Test threads are never the main thread, so the Dock gets no menu.
    // SAFETY: the methods were added with these types.
    let menu: *mut NSMenu = unsafe { msg_send![&*object, applicationDockMenu: nil()] };
    assert!(menu.is_null());
    let () = unsafe { msg_send![&*object, wineoDockItem: nil()] };
    assert!(events.try_recv().is_err());
    set_dock_menu(Vec::new());
}

#[test]
fn set_dock_menu_replaces_the_rows() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let row = |id: &str| DockItem {
        id: id.into(),
        title: format!("Play {id}"),
    };
    set_dock_menu(vec![row("a"), row("b")]);
    set_dock_menu(vec![row("c")]);
    assert_eq!(state().items, vec![row("c")]);
    set_dock_menu(Vec::new());
}

#[test]
fn the_handler_may_change_the_menu() {
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let (sender, receiver) = mpsc::channel();
    let sender = Mutex::new(sender);
    state().handler = Some(Arc::new(move |event| {
        set_dock_menu(Vec::new());
        let _ = sender.lock().unwrap().send(event);
    }));
    emit(Event::Reopen);
    assert_eq!(receiver.try_recv(), Ok(Event::Reopen));
}

#[test]
fn encodings_match_what_objc2_declares() {
    // `-(BOOL)m:(id)a flag:(BOOL)b`, with BOOL's encoding for this target.
    let bool_code = Bool::ENCODING.to_string();
    assert_eq!(
        type_encoding(&Bool::ENCODING, &[Encoding::Object, Bool::ENCODING])
            .to_str()
            .unwrap(),
        format!("{bool_code}@:@{bool_code}")
    );
    assert_eq!(
        type_encoding(&Encoding::Void, &[Encoding::Object])
            .to_str()
            .unwrap(),
        "v@:@"
    );
}
