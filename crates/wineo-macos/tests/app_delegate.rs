//! The Dock methods on a real `NSApplication` delegate that lacks them, as
//! winit's does. Runs on the process's main thread (`harness = false`) and
//! needs no window or Dock.
//!
//! Quit and the menu rows go through AppKit (`terminate:` and
//! `performActionForItemAtIndex:`). Only the Dock sends `applicationDockMenu:`
//! and the reopen message, so those are sent directly here, and the spike's
//! how-to covers them on a real Dock.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
    println!("app_delegate: all checks passed");
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod mac {
    use std::sync::{Mutex, mpsc};

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{
        NSApplication, NSApplicationDelegate, NSApplicationTerminateReply, NSMenu,
    };
    use wineo_macos::{DockItem, Event, InstallError, install, set_dock_menu};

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
            // AppKit sends this just before it exits the process, which it
            // must never do here, and a plain exit would read as a pass.
            // SAFETY: the signature matches `applicationWillTerminate:`.
            #[unsafe(method(applicationWillTerminate:))]
            fn will_terminate(&self, _notification: &AnyObject) {
                eprintln!("app_delegate: AppKit terminated the app instead of asking");
                std::process::exit(1);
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

    type Listener = (Box<dyn Fn(Event) + Send + Sync>, mpsc::Receiver<Event>);

    fn listen() -> Listener {
        let (sender, events) = mpsc::channel();
        let sender = Mutex::new(sender);
        let handler = move |event| {
            let _ = sender.lock().unwrap().send(event);
        };
        (Box::new(handler), events)
    }

    fn same(a: &AnyObject, b: &AnyObject) -> bool {
        std::ptr::eq(a, b)
    }

    pub fn run() {
        let mtm = MainThreadMarker::new().expect("the main thread");
        let app = NSApplication::sharedApplication(mtm);

        assert_eq!(install(|_| {}), Err(InstallError::NoDelegate));
        let off_main = std::thread::spawn(|| install(|_| {})).join().unwrap();
        assert_eq!(off_main, Err(InstallError::NotMainThread));

        let delegate = TestDelegate::new(mtm);
        app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        let selectors: [Sel; 3] = [
            sel!(applicationShouldHandleReopen:hasVisibleWindows:),
            sel!(applicationDockMenu:),
            sel!(applicationShouldTerminate:),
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

        // AppKit itself asks the delegate, as Cmd+Q and the Dock's Quit do.
        app.terminate(None);
        assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());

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
        app.terminate(None);
        assert_eq!(events.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());
        assert!(refused_events.try_recv().is_err());

        // A handler that panics: Cmd+Q still cancels, and nothing unwinds.
        install(|event| panic!("handler panicked on {event:?}")).unwrap();
        app.terminate(None);

        // A second install keeps working and swaps the handler.
        let (handler, second) = listen();
        install(handler).unwrap();
        app.terminate(None);
        assert_eq!(second.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());
    }
}
