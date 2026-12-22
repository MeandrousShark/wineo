//! The Dock methods on a real `NSApplication` delegate that lacks them, as
//! winit's does. Runs on the process's main thread (`harness = false`) and
//! needs no window or Dock.
//!
//! Quit and the menu rows go through AppKit (`terminate:` and
//! `performActionForItemAtIndex:`). Quit waits in AppKit until the answer,
//! which a timer in the run loop's common modes gives, as winit's own run
//! loop sources would. Only the Dock sends `applicationDockMenu:` and the
//! reopen message, so those are sent directly here, and the how-to covers
//! them on a real Dock.
//!
//! The last check answers yes, so AppKit ends the process, and passing is
//! the exit from `applicationWillTerminate:`.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::run()
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Mutex, mpsc};
    use std::time::Duration;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSMenu,
    };
    use objc2_foundation::{NSArray, NSDate, NSRunLoop, NSRunLoopCommonModes};
    use wineo_macos::{
        DockItem, Event, InstallError, install, quit_waiting, reply_to_quit, set_dock_menu,
    };

    /// How many of the test's own answers have run.
    static ANSWERS: AtomicUsize = AtomicUsize::new(0);
    /// The last check's yes is meant to end the process.
    static TERMINATE_EXPECTED: AtomicBool = AtomicBool::new(false);
    /// Inside a `reply_to_quit` call.
    static REPLYING: AtomicBool = AtomicBool::new(false);

    fn replying(quit: bool) -> bool {
        REPLYING.store(true, Ordering::SeqCst);
        let taken = reply_to_quit(quit);
        REPLYING.store(false, Ordering::SeqCst);
        taken
    }

    define_class!(
        // SAFETY: NSObject has no subclassing requirements, and this adds no
        // ivars and no `Drop`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "WineoDockTestDelegate"]
        struct TestDelegate;

        // SAFETY: NSObject already conforms.
        unsafe impl NSObjectProtocol for TestDelegate {}

        // SAFETY: every method of the protocol is optional.
        unsafe impl NSApplicationDelegate for TestDelegate {}

        impl TestDelegate {
            // AppKit sends this just before it exits the process, which only
            // the last check's yes may lead to.
            // SAFETY: the signature matches `applicationWillTerminate:`.
            #[unsafe(method(applicationWillTerminate:))]
            fn will_terminate(&self, _notification: &AnyObject) {
                // The app replies from inside winit's event handler, which
                // AppKit must not re-enter by terminating from the reply.
                if REPLYING.load(Ordering::SeqCst) {
                    eprintln!("app_delegate: AppKit terminated inside reply_to_quit");
                    std::process::exit(1);
                }
                if TERMINATE_EXPECTED.load(Ordering::SeqCst) {
                    println!("app_delegate: all checks passed");
                    std::process::exit(0);
                }
                eprintln!("app_delegate: AppKit terminated the app without a yes");
                std::process::exit(1);
            }

            // The app's answers, from the run loop while AppKit waits.
            // SAFETY: each takes the one object `performSelector:` passes.
            #[unsafe(method(answerNo:))]
            fn answer_no(&self, _object: Option<&AnyObject>) {
                ANSWERS.fetch_add(1, Ordering::SeqCst);
                assert!(replying(false));
            }

            // SAFETY: as for `answerNo:`.
            #[unsafe(method(answerYes:))]
            fn answer_yes(&self, _object: Option<&AnyObject>) {
                ANSWERS.fetch_add(1, Ordering::SeqCst);
                assert!(replying(true));
            }

            // SAFETY: as for `answerNo:`.
            #[unsafe(method(answerNoThenYes:))]
            fn answer_no_then_yes(&self, _object: Option<&AnyObject>) {
                ANSWERS.fetch_add(1, Ordering::SeqCst);
                assert!(replying(false));
                assert!(!replying(true));
            }
        }
    );

    define_class!(
        // SAFETY: as for `TestDelegate`.
        #[unsafe(super(NSObject))]
        #[thread_kind = MainThreadOnly]
        #[name = "WineoDockTakenDelegate"]
        struct TakenDelegate;

        // SAFETY: NSObject already conforms.
        unsafe impl NSObjectProtocol for TakenDelegate {}

        // SAFETY: every method of the protocol is optional.
        unsafe impl NSApplicationDelegate for TakenDelegate {}

        impl TakenDelegate {
            // Another library's answer to quitting, which `install` must
            // leave alone.
            // SAFETY: the signature matches `applicationShouldTerminate:`.
            #[unsafe(method(applicationShouldTerminate:))]
            fn should_terminate(&self, _app: &AnyObject) -> NSApplicationTerminateReply {
                NSApplicationTerminateReply::TerminateCancel
            }
        }
    );

    impl TestDelegate {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(());
            // SAFETY: NSObject's `init` on a freshly allocated object.
            unsafe { msg_send![super(this), init] }
        }
    }

    impl TakenDelegate {
        fn new(mtm: MainThreadMarker) -> Retained<Self> {
            let this = Self::alloc(mtm).set_ivars(());
            // SAFETY: NSObject's `init` on a freshly allocated object.
            unsafe { msg_send![super(this), init] }
        }
    }

    fn row(id: &str) -> DockItem {
        DockItem {
            id: id.into(),
            title: format!("Play {id}"),
        }
    }

    fn dock_menu(delegate: &TestDelegate, app: &NSApplication) -> Option<Retained<NSMenu>> {
        // SAFETY: `install` added the method with these types.
        unsafe { msg_send![delegate, applicationDockMenu: app] }
    }

    fn choose(delegate: &TestDelegate, menu: &NSMenu, index: isize) {
        let item = menu.itemAtIndex(index).expect("a row");
        assert_eq!(item.action(), Some(sel!(wineoDockItem:)));
        let target = item.target().expect("a target");
        assert!(same(&target, delegate.as_ref()));
        menu.performActionForItemAtIndex(index);
    }

    type Listener = (
        Box<dyn Fn(Event) -> bool + Send + Sync>,
        mpsc::Receiver<Event>,
    );

    fn listen() -> Listener {
        let (sender, events) = mpsc::channel();
        let sender = Mutex::new(sender);
        let handler = move |event| sender.lock().unwrap().send(event).is_ok();
        (Box::new(handler), events)
    }

    fn same(a: &AnyObject, b: &AnyObject) -> bool {
        std::ptr::eq(a, b)
    }

    /// Quits through AppKit, with `answer` sent from the run loop's common
    /// modes once AppKit is waiting. Returns once AppKit stops waiting, which
    /// must not be before the answer.
    fn quit_answered(app: &NSApplication, delegate: &TestDelegate, answer: Sel) {
        let before = ANSWERS.load(Ordering::SeqCst);
        // SAFETY: Foundation's constant mode name.
        let common = unsafe { NSRunLoopCommonModes };
        let modes = NSArray::from_slice(&[common]);
        let nothing: Option<&AnyObject> = None;
        // SAFETY: NSObject's delayed perform, with a selector the delegate
        // answers that takes one object, nil here.
        unsafe {
            let () = msg_send![
                delegate,
                performSelector: answer,
                withObject: nothing,
                afterDelay: 0.05f64,
                inModes: &*modes,
            ];
        }
        app.terminate(None);
        assert_eq!(
            ANSWERS.load(Ordering::SeqCst),
            before + 1,
            "AppKit stopped waiting before the answer"
        );
    }

    /// Runs the run loop a while, so a stray answer would reach AppKit.
    fn settle() {
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.3));
    }

    pub fn run() -> ! {
        // A wait AppKit never ends would hang the test run instead.
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(120));
            eprintln!("app_delegate: timed out, AppKit is still waiting");
            std::process::exit(1);
        });
        let mtm = MainThreadMarker::new().expect("the main thread");
        let app = NSApplication::sharedApplication(mtm);

        assert_eq!(install(|_| true), Err(InstallError::NoDelegate));
        let off_main = std::thread::spawn(|| install(|_| true)).join().unwrap();
        assert_eq!(off_main, Err(InstallError::NotMainThread));

        let delegate = TestDelegate::new(mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let selectors: [Sel; 4] = [
            sel!(applicationShouldHandleReopen:hasVisibleWindows:),
            sel!(applicationDockMenu:),
            sel!(applicationShouldTerminate:),
            sel!(wineoReplyToQuit:),
        ];
        for sel in selectors {
            assert!(!delegate.respondsToSelector(sel), "{sel} before");
        }

        let (handler, events) = listen();
        install(handler).unwrap();
        for sel in selectors {
            assert!(delegate.respondsToSelector(sel), "{sel} after");
        }
        let current = app.delegate().expect("the delegate stays set");
        assert!(same((*current).as_ref(), delegate.as_ref()));

        autoreleasepool(|_| {
            set_dock_menu(Vec::new());
            assert!(dock_menu(&delegate, &app).is_none());

            set_dock_menu(vec![row("one"), row("two"), row("three"), row("add")]);
            let first = dock_menu(&delegate, &app).expect("a menu");
            assert_eq!(first.numberOfItems(), 4);
            let titles: Vec<String> = (0..4)
                .map(|index| first.itemAtIndex(index).unwrap().title().to_string())
                .collect();
            assert_eq!(titles, ["Play one", "Play two", "Play three", "Play add"]);

            choose(&delegate, &first, 1);
            assert_eq!(events.try_recv(), Ok(Event::MenuItem("two".into())));

            // A newer menu with other rows doesn't move what the older
            // one's rows pick.
            set_dock_menu(vec![row("other")]);
            let second = dock_menu(&delegate, &app).expect("a menu");
            choose(&delegate, &second, 0);
            assert_eq!(events.try_recv(), Ok(Event::MenuItem("other".into())));
            choose(&delegate, &first, 0);
            assert_eq!(events.try_recv(), Ok(Event::MenuItem("one".into())));
            choose(&delegate, &first, 3);
            assert_eq!(events.try_recv(), Ok(Event::MenuItem("add".into())));
        });

        // SAFETY: `install` added the method with these types.
        let handled: Bool = unsafe {
            msg_send![&*delegate, applicationShouldHandleReopen: &*app, hasVisibleWindows: Bool::NO]
        };
        assert!(handled.as_bool());
        assert_eq!(events.try_recv(), Ok(Event::Reopen));

        // An answer with no request waiting goes nowhere.
        assert!(!reply_to_quit(true));
        settle();

        // AppKit itself asks the delegate, as Cmd+Q, the Dock's Quit, and a
        // logout do, and waits for the answer.
        quit_answered(&app, &delegate, sel!(answerNo:));
        assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());
        // A second answer, after AppKit has the first, goes nowhere.
        assert!(!reply_to_quit(true));
        settle();

        // Of two answers to one request, the first counts.
        quit_answered(&app, &delegate, sel!(answerNoThenYes:));
        assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
        settle();

        // A delegate that already answers one selector gets none of them,
        // and the handler stays the one from before.
        let taken = TakenDelegate::new(mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*taken)));
        let (refused, refused_events) = listen();
        assert_eq!(
            install(refused),
            Err(InstallError::Taken(sel!(applicationShouldTerminate:)))
        );
        assert!(!taken.respondsToSelector(sel!(applicationDockMenu:)));
        assert!(!taken.respondsToSelector(sel!(wineoDockItem:)));
        app.terminate(None);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        quit_answered(&app, &delegate, sel!(answerNo:));
        assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());
        assert!(refused_events.try_recv().is_err());

        // A handler that panics: Cmd+Q cancels at once, since nobody would
        // answer, and nothing unwinds.
        install(|event| panic!("handler panicked on {event:?}")).unwrap();
        app.terminate(None);

        // A handler whose app won't hear it: cancelled at once, not a wait
        // nobody ends.
        install(|_| false).unwrap();
        app.terminate(None);
        assert!(!quit_waiting());

        // A handler that answers before AppKit is answered: no wait.
        // The handler's panics are caught, so it reports through a flag.
        static TAKEN: AtomicBool = AtomicBool::new(false);
        install(|_| {
            TAKEN.store(reply_to_quit(false), Ordering::SeqCst);
            true
        })
        .unwrap();
        app.terminate(None);
        assert!(TAKEN.load(Ordering::SeqCst));
        settle();

        // A second install keeps working and swaps the handler.
        let (handler, second) = listen();
        install(handler).unwrap();
        quit_answered(&app, &delegate, sel!(answerNo:));
        assert_eq!(second.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());

        // Yes: AppKit terminates, and `applicationWillTerminate:` ends the
        // run as a pass.
        TERMINATE_EXPECTED.store(true, Ordering::SeqCst);
        quit_answered(&app, &delegate, sel!(answerYes:));
        eprintln!("app_delegate: AppKit kept running after a yes");
        std::process::exit(1);
    }
}
