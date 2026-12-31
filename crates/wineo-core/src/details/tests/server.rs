//! A server standing in for every source, which records when each request
//! arrived and when its answer was over.

use std::io::{ErrorKind, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use wineo_gog::fake;

#[derive(Debug, Clone)]
pub struct Seen {
    pub target: String,
    pub head: String,
    pub arrived: Instant,
    /// None while the answer is being sent.
    pub over: Option<Instant>,
}

#[derive(Clone)]
pub struct Reply {
    bytes: Vec<u8>,
    before: Duration,
    /// How much is sent at a time, and the pause after each.
    drip: Option<(usize, Duration)>,
}

impl Reply {
    pub fn new(status: u16, headers: &[(&str, &str)], body: &[u8]) -> Self {
        let headers: Vec<(&str, String)> = headers
            .iter()
            .map(|(name, value)| (*name, (*value).to_owned()))
            .collect();
        Self::raw(fake::response(status, &headers, body))
    }

    pub fn raw(bytes: Vec<u8>) -> Self {
        Self {
            bytes,
            before: Duration::ZERO,
            drip: None,
        }
    }

    pub fn after(mut self, wait: Duration) -> Self {
        self.before = wait;
        self
    }

    pub fn drip(mut self, size: usize, pause: Duration) -> Self {
        self.drip = Some((size, pause));
        self
    }
}

pub struct Server {
    pub base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
    stop: Arc<AtomicBool>,
}

impl Server {
    /// `reply` gets the target and how many requests came before.
    pub fn start(reply: impl Fn(&str, usize) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::<Seen>::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let reply = Arc::new(reply);
        let (all, stopped) = (seen.clone(), stop.clone());
        thread::spawn(move || {
            while !stopped.load(Ordering::Relaxed) {
                let mut stream = match listener.accept() {
                    Ok((stream, _)) => stream,
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(1));
                        continue;
                    }
                    Err(_) => return,
                };
                let (all, reply, stopped) = (all.clone(), reply.clone(), stopped.clone());
                thread::spawn(move || {
                    stream.set_nonblocking(false).unwrap();
                    let mut head = Vec::new();
                    let mut byte = [0];
                    while !head.ends_with(b"\r\n\r\n") {
                        match stream.read(&mut byte) {
                            Ok(1) => head.push(byte[0]),
                            _ => return,
                        }
                    }
                    let head = String::from_utf8(head).unwrap();
                    let target = head.split(' ').nth(1).unwrap().to_owned();
                    let index = {
                        let mut all = all.lock().unwrap();
                        all.push(Seen {
                            target: target.clone(),
                            head,
                            arrived: Instant::now(),
                            over: None,
                        });
                        all.len() - 1
                    };
                    let reply = reply(&target, index);
                    thread::sleep(reply.before);
                    let (size, pause) = reply.drip.unwrap_or((usize::MAX, Duration::ZERO));
                    let mut pieces = reply.bytes.chunks(size).peekable();
                    while let Some(piece) = pieces.next() {
                        // Before the last write, so never after the client's
                        // own idea of the end.
                        if pieces.peek().is_none() {
                            all.lock().unwrap()[index].over = Some(Instant::now());
                        }
                        if stream.write_all(piece).is_err() || stopped.load(Ordering::Relaxed) {
                            break;
                        }
                        thread::sleep(pause);
                    }
                    all.lock().unwrap()[index]
                        .over
                        .get_or_insert_with(Instant::now);
                });
            }
        });
        Self { base, seen, stop }
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub fn count(&self) -> usize {
        self.seen.lock().unwrap().len()
    }

    /// Waits until `count` requests have arrived.
    pub fn wait_for(&self, count: usize) {
        let deadline = Instant::now() + Duration::from_secs(20);
        while self.count() < count {
            assert!(Instant::now() < deadline, "only {} arrived", self.count());
            thread::sleep(Duration::from_millis(2));
        }
    }

    /// Every request came at least `gap` after the one before it was over.
    #[track_caller]
    pub fn assert_spaced(&self, gap: Duration) {
        for pair in self.seen().windows(2) {
            let over = pair[0].over.expect("two requests were out at once");
            let between = pair[1].arrived.checked_duration_since(over);
            assert!(
                between.is_some_and(|between| between >= gap),
                "{between:?} between {} and {}",
                pair[0].target,
                pair[1].target
            );
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
