//! Plan 0078 step 10's Dock spike: an iced daemon run the way wineo-gui runs,
//! with the Dock methods installed. Closing the window keeps it running, a
//! Dock click reopens it, the Dock menu has three Play rows and Add, and Cmd+Q
//! asks before quitting. Every event is printed.

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() -> iced::Result {
    spike::run()
}

#[cfg(target_os = "macos")]
mod spike {
    use std::sync::Mutex;

    use iced::futures::channel::mpsc;
    use iced::futures::{StreamExt, stream};
    use iced::widget::{button, column, row, text};
    use iced::{Element, Subscription, Task, window};
    use wineo_macos::{DockItem, Event};

    // The subscription's stream starts on iced's executor, so it takes the
    // receiver from here.
    static EVENTS: Mutex<Option<mpsc::UnboundedReceiver<Event>>> = Mutex::new(None);

    struct Spike {
        window: Option<window::Id>,
        sender: mpsc::UnboundedSender<Event>,
        asking: bool,
        last: String,
    }

    #[derive(Debug, Clone)]
    enum Message {
        Install,
        Dock(Event),
        CloseRequested(window::Id),
        Closed(window::Id),
        Quit,
        StayOpen,
    }

    pub fn run() -> iced::Result {
        iced::daemon(boot, update, view)
            .title(|_: &Spike, _| "wineo Dock spike".to_owned())
            .subscription(subscription)
            .run()
    }

    fn boot() -> (Spike, Task<Message>) {
        let (sender, receiver) = mpsc::unbounded();
        *EVENTS.lock().unwrap() = Some(receiver);
        let (id, open) = open_window();
        let spike = Spike {
            window: Some(id),
            sender,
            asking: false,
            last: "nothing yet".to_owned(),
        };
        // `update` runs on the main thread once the app has launched, which
        // is where `install` must run; boot runs before the launch.
        (spike, Task::batch([open, Task::done(Message::Install)]))
    }

    fn open_window() -> (window::Id, Task<Message>) {
        let (id, open) = window::open(window::Settings {
            size: iced::Size::new(480.0, 240.0),
            exit_on_close_request: false,
            ..window::Settings::default()
        });
        (id, open.discard())
    }

    fn update(spike: &mut Spike, message: Message) -> Task<Message> {
        match message {
            Message::Install => {
                let sender = spike.sender.clone();
                let result =
                    wineo_macos::install(move |event| sender.unbounded_send(event).is_ok());
                println!("install: {result:?}");
                let mut items: Vec<DockItem> = ["Halo", "Portal 2", "Celeste"]
                    .into_iter()
                    .map(|game| DockItem {
                        id: format!("play:{game}"),
                        title: format!("Play {game}"),
                    })
                    .collect();
                items.push(DockItem {
                    id: "add".to_owned(),
                    title: "Add".to_owned(),
                });
                wineo_macos::set_dock_menu(items);
                Task::none()
            }
            Message::Dock(event) => {
                println!("dock event: {event:?}");
                spike.last = format!("{event:?}");
                if event == Event::QuitRequested {
                    spike.asking = true;
                }
                show(spike)
            }
            Message::CloseRequested(id) => {
                println!("window closed; still running");
                // Nothing can answer from a closed window, so it's a no.
                if wineo_macos::quit_waiting() {
                    println!("quit cancelled");
                    spike.asking = false;
                    let _ = wineo_macos::reply_to_quit(false);
                }
                window::close(id)
            }
            Message::Closed(id) => {
                if spike.window == Some(id) {
                    spike.window = None;
                }
                Task::none()
            }
            Message::Quit => {
                println!("quitting through the app's own path");
                // AppKit waits on a quit it asked about and ends the process
                // once it has the yes; otherwise iced exits.
                if wineo_macos::reply_to_quit(true) {
                    Task::none()
                } else {
                    iced::exit()
                }
            }
            Message::StayOpen => {
                println!("quit cancelled");
                spike.asking = false;
                let _ = wineo_macos::reply_to_quit(false);
                Task::none()
            }
        }
    }

    fn show(spike: &mut Spike) -> Task<Message> {
        match spike.window {
            Some(id) => Task::batch([window::minimize(id, false), window::gain_focus(id)]),
            None => {
                let (id, open) = open_window();
                spike.window = Some(id);
                open
            }
        }
    }

    fn view(spike: &Spike, _: window::Id) -> Element<'_, Message> {
        let body = column![
            text("Close this window, then use the Dock."),
            text(format!("Last: {}", spike.last))
        ]
        .spacing(12)
        .padding(24);
        if spike.asking {
            body.push(text("Something is running. Quit anyway?"))
                .push(
                    row![
                        button("Quit").on_press(Message::Quit),
                        button("Cancel").on_press(Message::StayOpen),
                    ]
                    .spacing(12),
                )
                .into()
        } else {
            body.into()
        }
    }

    fn subscription(_: &Spike) -> Subscription<Message> {
        Subscription::batch([
            Subscription::run(dock_events),
            window::close_requests().map(Message::CloseRequested),
            window::close_events().map(Message::Closed),
        ])
    }

    fn dock_events() -> stream::BoxStream<'static, Message> {
        match EVENTS.lock().unwrap().take() {
            Some(receiver) => receiver.map(Message::Dock).boxed(),
            None => stream::empty().boxed(),
        }
    }
}
