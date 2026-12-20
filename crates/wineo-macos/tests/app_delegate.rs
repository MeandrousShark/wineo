//! The Dock methods on a real `NSApplication` delegate that lacks them, as
//! winit's does. Runs on the process's main thread (`harness = false`) and
//! needs no window or Dock.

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
    use std::sync::mpsc;

    use objc2::rc::{Retained, autoreleasepool};
    use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject, Sel};
    use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
    use objc2_app_kit::{NSApplication, NSApplicationDelegate, NSMenu};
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

    impl TestDelegate {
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
        let action = item.action().expect("an action");
        assert_eq!(action, sel!(wineoDockItem:));
        let target = item.target().expect("a target");
        assert!(std::ptr::eq(&*target, delegate.as_ref() as &AnyObject));
        // SAFETY: the action takes the item as its argument.
        let () = unsafe { msg_send![delegate, wineoDockItem: &*item] };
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

        let (sender, events) = mpsc::channel();
        let sender = std::sync::Mutex::new(sender);
        install(move |event| {
            let _ = sender.lock().unwrap().send(event);
        })
        .unwrap();
        for sel in selectors {
            assert!(delegate.respondsToSelector(sel), "{sel} after");
        }
        let current = app.delegate().expect("the delegate stays set");
        assert!(std::ptr::eq(
            (*current).as_ref() as &AnyObject,
            delegate.as_ref() as &AnyObject
        ));

        autoreleasepool(|_| {
            set_dock_menu(Vec::new());
            assert!(dock_menu(&delegate, &app).is_none());

            set_dock_menu(vec![row("one"), row("two"), row("three"), row("add")]);
            let menu = dock_menu(&delegate, &app).expect("a menu");
            assert_eq!(menu.numberOfItems(), 4);
            let titles: Vec<String> = (0..4)
                .map(|index| menu.itemAtIndex(index).unwrap().title().to_string())
                .collect();
            assert_eq!(titles, ["Play one", "Play two", "Play three", "Play add"]);

            choose(&delegate, &menu, 1);
            assert_eq!(events.try_recv(), Ok(Event::MenuItem("two".into())));

            // A change while the menu is open doesn't move what its rows pick.
            set_dock_menu(vec![row("other")]);
            choose(&delegate, &menu, 0);
            assert_eq!(events.try_recv(), Ok(Event::MenuItem("one".into())));
            choose(&delegate, &menu, 3);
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

        // A second install keeps working and swaps the handler.
        let (sender, second) = mpsc::channel();
        let sender = std::sync::Mutex::new(sender);
        install(move |event| {
            let _ = sender.lock().unwrap().send(event);
        })
        .unwrap();
        app.terminate(None);
        assert_eq!(second.try_recv(), Ok(Event::QuitRequested));
        assert!(events.try_recv().is_err());
    }
}
