#![allow(unsafe_code)]

use std::ffi::CStr;
use std::sync::mpsc;
use std::time::Duration;

use objc2::encode::Encode;
use objc2::runtime::{ClassBuilder, NSObject};
use objc2::{ClassType, msg_send};

use super::*;

// The handler and menu rows are process-wide, so tests that use them take turns.
static TURN: Mutex<()> = Mutex::new(());

fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn scratch_class(name: &CStr) -> &'static AnyClass {
    ClassBuilder::new(name, NSObject::class())
        .expect("a new class name")
        .register()
}

/// A class that already answers `applicationShouldTerminate:` with
/// `TerminateNow`, as another library's delegate might.
fn class_with_theirs(name: &CStr, superclass: &AnyClass) -> &'static AnyClass {
    let mut builder = ClassBuilder::new(name, superclass).expect("a new class name");
    // SAFETY: the function's types match what the selector is called with.
    unsafe { builder.add_method(sel!(applicationShouldTerminate:), theirs as TerminateFn) };
    builder.register()
}

extern "C" fn theirs(
    _: &AnyObject,
    _: Sel,
    _: Option<&NSApplication>,
) -> NSApplicationTerminateReply {
    NSApplicationTerminateReply::TerminateNow
}

fn new_object(class: &AnyClass) -> Retained<AnyObject> {
    // SAFETY: an NSObject subclass with no ivars answers `new`.
    unsafe { msg_send![class, new] }
}

fn channel_handler() -> (Handler, mpsc::Receiver<Event>) {
    let (sender, receiver) = mpsc::channel();
    let sender = Mutex::new(sender);
    let handler: Handler = Arc::new(move |event| sender.lock().unwrap().send(event).is_ok());
    (handler, receiver)
}

/// Points the handler at a channel, as `install` would.
fn listen() -> mpsc::Receiver<Event> {
    let (handler, receiver) = channel_handler();
    set_handler(handler);
    receiver
}

fn nil() -> *mut AnyObject {
    ptr::null_mut()
}

fn terminate(object: &AnyObject) -> NSApplicationTerminateReply {
    // SAFETY: `add_methods` or `class_with_theirs` added the method with
    // these types.
    unsafe { msg_send![object, applicationShouldTerminate: nil()] }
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
fn a_taken_selector_adds_none_of_the_methods() {
    let class = class_with_theirs(c"WineoDockScratchTaken", NSObject::class());
    assert_eq!(
        add_methods(class),
        Err(InstallError::Taken(sel!(applicationShouldTerminate:)))
    );
    for sel in selectors() {
        assert_eq!(
            class.responds_to(sel),
            sel == sel!(applicationShouldTerminate:),
            "{sel}"
        );
    }
}

#[test]
fn an_inherited_selector_is_taken_too() {
    let parent = class_with_theirs(c"WineoDockScratchParent", NSObject::class());
    let child = ClassBuilder::new(c"WineoDockScratchChild", parent)
        .unwrap()
        .register();
    assert_eq!(
        add_methods(child),
        Err(InstallError::Taken(sel!(applicationShouldTerminate:)))
    );
    assert!(!child.responds_to(sel!(applicationDockMenu:)));
    assert_eq!(
        terminate(&new_object(child)),
        NSApplicationTerminateReply::TerminateNow
    );
}

#[test]
fn a_failed_install_keeps_the_old_handler() {
    let _turn = turn();
    let good = scratch_class(c"WineoDockScratchGood");
    let taken = class_with_theirs(c"WineoDockScratchTakenAgain", NSObject::class());
    let (first, first_events) = channel_handler();
    let (second, second_events) = channel_handler();
    install_on(good, first).unwrap();
    assert!(install_on(taken, second).is_err());
    emit(Event::Reopen);
    assert_eq!(first_events.try_recv(), Ok(Event::Reopen));
    assert!(second_events.try_recv().is_err());
}

/// No request left waiting from another test.
fn no_quit_waiting() {
    state().quit = Quit::NONE;
}

#[test]
fn quit_asks_the_app_and_waits_for_its_answer() {
    let _turn = turn();
    no_quit_waiting();
    let class = scratch_class(c"WineoDockScratchQuit");
    add_methods(class).unwrap();
    let events = listen();
    let object = new_object(class);
    let reply = terminate(&object);
    assert_eq!(reply, NSApplicationTerminateReply::TerminateLater);
    assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
    assert!(events.try_recv().is_err());
    // Asked again while AppKit waits: turned away without telling the app,
    // which is still deciding the first, and AppKit's wait stays.
    assert_eq!(
        terminate(&object),
        NSApplicationTerminateReply::TerminateCancel
    );
    assert!(events.try_recv().is_err());
    assert!(state().quit.pending);
    assert!(quit_waiting());
    no_quit_waiting();
}

#[test]
fn a_quit_the_app_wont_hear_is_cancelled_at_once() {
    let _turn = turn();
    no_quit_waiting();
    let class = scratch_class(c"WineoDockScratchUnheard");
    add_methods(class).unwrap();
    // As a handler whose receiver is gone says.
    set_handler(Arc::new(|_| false));
    assert_eq!(
        terminate(&new_object(class)),
        NSApplicationTerminateReply::TerminateCancel
    );
    assert_eq!(state().quit, Quit::NONE);
    assert!(!quit_waiting());
    set_handler(Arc::new(|_| true));
}

#[test]
fn waiting_lasts_until_an_answer() {
    let mut quit = Quit::NONE;
    assert!(!quit.waiting());
    assert!(quit.ask());
    assert!(quit.waiting(), "while asking");
    quit.asked(true);
    assert!(quit.waiting());
    assert_eq!(quit.reply(false), Reply::Deliver);
    assert!(!quit.waiting(), "answered, though not delivered yet");
    quit.deliver();
    assert!(!quit.waiting());
}

#[test]
fn an_answer_given_while_asked_is_answered_at_once() {
    let _turn = turn();
    for (quit, expected) in [
        (false, NSApplicationTerminateReply::TerminateCancel),
        (true, NSApplicationTerminateReply::TerminateNow),
    ] {
        no_quit_waiting();
        let class = scratch_class(if quit {
            c"WineoDockScratchAnswerYes"
        } else {
            c"WineoDockScratchAnswerNo"
        });
        add_methods(class).unwrap();
        // The handler runs on this thread, off the main one, so it replies
        // through the state as `reply_to_quit` does on the main thread.
        set_handler(Arc::new(move |_| {
            assert_eq!(state().quit.reply(quit), Reply::Taken);
            assert_eq!(state().quit.reply(!quit), Reply::Ignored);
            true
        }));
        assert_eq!(terminate(&new_object(class)), expected);
        assert_eq!(state().quit, Quit::NONE);
    }
    set_handler(Arc::new(|_| true));
}

#[test]
fn the_first_answer_reaches_appkit_once() {
    let mut quit = Quit::NONE;
    assert!(quit.ask());
    assert_eq!(
        quit.asked(true),
        NSApplicationTerminateReply::TerminateLater
    );
    assert_eq!(quit.reply(false), Reply::Deliver);
    assert_eq!(quit.reply(true), Reply::Ignored, "a second answer");
    assert_eq!(quit.deliver(), Some(false));
    assert_eq!(quit.deliver(), None, "delivered twice");
    assert_eq!(quit.reply(true), Reply::Ignored, "nothing waiting any more");
    assert_eq!(quit.deliver(), None);
    assert_eq!(quit, Quit::NONE);
}

#[test]
fn an_answer_with_nothing_waiting_does_nothing() {
    let mut quit = Quit::NONE;
    assert_eq!(quit.reply(true), Reply::Ignored);
    assert_eq!(quit.deliver(), None);
    assert_eq!(quit, Quit::NONE);
    // A request after it isn't answered by it.
    assert!(quit.ask());
    assert_eq!(
        quit.asked(true),
        NSApplicationTerminateReply::TerminateLater
    );
    assert_eq!(quit.deliver(), None);
}

#[test]
fn nobody_to_answer_cancels() {
    let mut quit = Quit::NONE;
    assert!(quit.ask());
    assert_eq!(
        quit.asked(false),
        NSApplicationTerminateReply::TerminateCancel
    );
    assert_eq!(quit, Quit::NONE);
}

#[test]
fn a_request_while_one_waits_is_turned_away() {
    let mut quit = Quit::NONE;
    assert!(quit.ask());
    quit.asked(true);
    assert!(!quit.ask());
    // The first request's answer still gets through.
    assert_eq!(quit.reply(true), Reply::Deliver);
    assert_eq!(quit.deliver(), Some(true));
    assert!(quit.ask());
}

#[test]
fn a_panicking_handler_never_leaves_a_callback() {
    let _turn = turn();
    no_quit_waiting();
    let class = scratch_class(c"WineoDockScratchPanic");
    add_methods(class).unwrap();
    set_handler(Arc::new(|event| panic!("handler panicked on {event:?}")));
    let object = new_object(class);
    assert_eq!(
        terminate(&object),
        NSApplicationTerminateReply::TerminateCancel
    );
    // SAFETY: the method was added with these types.
    let handled: Bool = unsafe {
        msg_send![&*object, applicationShouldHandleReopen: nil(), hasVisibleWindows: Bool::NO]
    };
    assert!(handled.as_bool());
    set_handler(Arc::new(|_| true));
}

/// A payload whose drop panics too would abort if `guarded` dropped it.
#[test]
fn a_panic_whose_payload_panics_on_drop_still_answers() {
    struct PanicsOnDrop;
    impl Drop for PanicsOnDrop {
        fn drop(&mut self) {
            panic!("payload dropped");
        }
    }
    let _turn = turn();
    no_quit_waiting();
    let class = scratch_class(c"WineoDockScratchPanicDrop");
    add_methods(class).unwrap();
    set_handler(Arc::new(|_| std::panic::panic_any(PanicsOnDrop)));
    let object = new_object(class);
    assert_eq!(
        terminate(&object),
        NSApplicationTerminateReply::TerminateCancel
    );
    set_handler(Arc::new(|_| true));
}

#[test]
fn reopen_only_without_a_visible_window() {
    let _turn = turn();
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
fn no_menu_off_the_main_thread() {
    let _turn = turn();
    let class = scratch_class(c"WineoDockScratchOffMain");
    add_methods(class).unwrap();
    set_dock_menu(vec![DockItem {
        id: "game".into(),
        title: "Play Game".into(),
    }]);
    // A thread of its own, since with `--test-threads=1` tests run on the
    // main thread.
    let null = std::thread::spawn(move || {
        let object = new_object(class);
        // SAFETY: the method was added with these types.
        let menu: *mut NSMenu = unsafe { msg_send![&*object, applicationDockMenu: nil()] };
        menu.is_null()
    })
    .join()
    .unwrap();
    assert!(null);
    set_dock_menu(Vec::new());
}

#[test]
fn the_row_action_ignores_anything_but_a_menu_item() {
    let _turn = turn();
    let class = scratch_class(c"WineoDockScratchSender");
    add_methods(class).unwrap();
    let events = listen();
    let object = new_object(class);
    let stranger = new_object(NSObject::class());
    let string = NSString::from_str("game");
    // SAFETY: the method was added with these types, and takes any object.
    unsafe {
        let () = msg_send![&*object, wineoDockItem: nil()];
        let () = msg_send![&*object, wineoDockItem: &*stranger];
        let () = msg_send![&*object, wineoDockItem: &*string];
    }
    assert!(events.try_recv().is_err());
}

#[test]
fn replacing_the_handler_drops_the_old_one_outside_the_lock() {
    let _turn = turn();
    struct ChangesMenuOnDrop(mpsc::Sender<()>);
    impl Drop for ChangesMenuOnDrop {
        fn drop(&mut self) {
            set_dock_menu(Vec::new());
            let _ = self.0.send(());
        }
    }
    let (dropped, was_dropped) = mpsc::channel();
    let owned = ChangesMenuOnDrop(dropped);
    set_handler(Arc::new(move |_| {
        let _ = &owned;
        true
    }));
    // On a thread of its own, so a deadlock fails the test instead of
    // hanging it.
    std::thread::spawn(|| set_handler(Arc::new(|_| true)));
    if was_dropped.recv_timeout(Duration::from_secs(10)).is_err() {
        // The other tests would wait on the stuck lock forever.
        eprintln!("replacing the handler deadlocked");
        std::process::exit(1);
    }
}

#[test]
fn set_dock_menu_replaces_the_rows() {
    let _turn = turn();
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
    let _turn = turn();
    let (sender, receiver) = mpsc::channel();
    let sender = Mutex::new(sender);
    set_handler(Arc::new(move |event| {
        set_dock_menu(Vec::new());
        sender.lock().unwrap().send(event).is_ok()
    }));
    assert!(emit(Event::Reopen));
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
