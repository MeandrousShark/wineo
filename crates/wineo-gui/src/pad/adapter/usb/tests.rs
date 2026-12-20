//! The sysfs check on made-up trees, the transfer errors, and one
//! `--ignored` test that takes a real adapter with someone at the pad.

#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::os::unix::fs::symlink;

use super::*;

/// An interface folder bound to `driver`, if any.
#[cfg(target_os = "linux")]
fn interface(driver: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let interface = root.path().join("devices/1-4/1-4:1.0");
    fs::create_dir_all(&interface).unwrap();
    if let Some(driver) = driver {
        symlink(
            format!("../../../bus/usb/drivers/{driver}"),
            interface.join("driver"),
        )
        .unwrap();
    }
    // What `usbhid` makes for the adapter: a hidraw node and no input device.
    fs::create_dir_all(interface.join("0003:057E:0337.0001/hidraw/hidraw3")).unwrap();
    (root, interface)
}

#[cfg(target_os = "linux")]
#[test]
fn usbhid_or_no_driver_with_no_input_device_is_free() {
    let (_root, dir) = interface(Some("usbhid"));
    assert_eq!(check(&dir), Sysfs::Free);
    // After Dolphin, or a take that died with wineo, no driver is bound.
    let (_root, dir) = interface(None);
    assert_eq!(check(&dir), Sysfs::Free);
}

#[cfg(target_os = "linux")]
#[test]
fn a_programs_claim_shows_as_usbfs() {
    let (_root, dir) = interface(Some("usbfs"));
    assert_eq!(check(&dir), Sysfs::Program);
}

#[cfg(target_os = "linux")]
#[test]
fn another_driver_or_an_input_device_is_the_kernels() {
    let (_root, dir) = interface(Some("gcadapter_oc"));
    assert_eq!(check(&dir), Sysfs::Kernel);

    // `usbhid` making gamepads from it, as a later kernel might.
    let (_root, dir) = interface(Some("usbhid"));
    fs::create_dir_all(dir.join("0003:057E:0337.0001/input/input23")).unwrap();
    assert_eq!(check(&dir), Sysfs::Kernel);
    let (_root, dir) = interface(None);
    fs::create_dir_all(dir.join("0003:057E:0337.0001/input/input23/event5")).unwrap();
    assert_eq!(check(&dir), Sysfs::Kernel);
}

#[cfg(target_os = "linux")]
#[test]
fn a_driver_name_that_isnt_utf8_is_the_kernels() {
    use std::os::unix::ffi::OsStrExt;
    let (_root, dir) = interface(None);
    let name = OsStr::from_bytes(b"../../../bus/usb/drivers/usb\xffhid");
    symlink(name, dir.join("driver")).unwrap();
    assert_eq!(check(&dir), Sysfs::Kernel);
}

#[cfg(target_os = "linux")]
#[test]
fn links_under_the_interface_are_not_followed() {
    let (root, dir) = interface(Some("usbhid"));
    // A link that leads to an input device elsewhere, like `subsystem`.
    let elsewhere = root.path().join("class/input/input9");
    fs::create_dir_all(&elsewhere).unwrap();
    symlink(root.path().join("class"), dir.join("subsystem")).unwrap();
    symlink(&elsewhere, dir.join("input9")).unwrap();
    assert_eq!(check(&dir), Sysfs::Free);
}

#[cfg(target_os = "linux")]
#[test]
fn the_interface_is_under_the_devices_folder() {
    assert_eq!(
        interface_dir(Path::new("/sys/bus/usb/devices/1-4")),
        Path::new("/sys/bus/usb/devices/1-4/1-4:1.0")
    );
}

#[test]
fn only_an_unplug_is_an_unplug() {
    assert_eq!(lost(TransferError::Disconnected), Lost::Unplugged);
    for error in [
        TransferError::Cancelled,
        TransferError::Stall,
        TransferError::Fault,
        TransferError::Unknown(5),
    ] {
        assert_eq!(lost(error), Lost::Failed, "{error:?}");
    }
}

/// How long each prompt waits before giving up.
#[cfg(target_os = "linux")]
const PROMPT: Duration = Duration::from_secs(20);
/// How long a read may take before the adapter counts as silent.
#[cfg(target_os = "linux")]
const READ: Duration = Duration::from_secs(2);
#[cfg(target_os = "linux")]
const PORT: usize = 0;
/// How many reports a take may open with before port 1 has to show its
/// controller.
#[cfg(target_os = "linux")]
const LEAD: usize = 100;

/// What one prompt saw of port 1.
#[cfg(target_os = "linux")]
#[derive(Debug, Default)]
struct Ranges {
    min: [u8; 6],
    max: [u8; 6],
}

#[cfg(target_os = "linux")]
impl Ranges {
    fn new() -> Self {
        Self {
            min: [u8::MAX; 6],
            max: [0; 6],
        }
    }

    fn add(&mut self, bytes: &[u8]) {
        for (index, byte) in bytes.iter().enumerate() {
            self.min[index] = self.min[index].min(*byte);
            self.max[index] = self.max[index].max(*byte);
        }
    }
}

#[cfg(target_os = "linux")]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Port 1's nine bytes, or `None` for a report that isn't one.
#[cfg(target_os = "linux")]
fn port(report: &[u8]) -> Option<&[u8]> {
    (report.len() >= 37 && report[0] == 0x21).then(|| &report[1 + 9 * PORT..10 + 9 * PORT])
}

#[cfg(target_os = "linux")]
fn controller(bytes: &[u8]) -> bool {
    bytes[0] & 0x30 != 0
}

#[cfg(target_os = "linux")]
async fn next(held: &mut Held) -> Vec<u8> {
    match tokio::time::timeout(READ, held.read()).await {
        Ok(Ok(report)) => report,
        Ok(Err(lost)) => panic!("the read failed: {lost:?}"),
        Err(_) => panic!("no report for {READ:?}"),
    }
}

#[cfg(target_os = "linux")]
fn say(prompt: &str) {
    println!();
    println!(
        ">>> {prompt} (ends after {} s, or when the reads stop)",
        PROMPT.as_secs()
    );
}

/// Reads until `done` says so or the prompt gives up, and returns whether
/// it finished.
#[cfg(target_os = "linux")]
async fn until(held: &mut Held, mut done: impl FnMut(&[u8]) -> bool) -> bool {
    let deadline = tokio::time::Instant::now() + PROMPT;
    while tokio::time::Instant::now() < deadline {
        if done(&next(held).await) {
            return true;
        }
    }
    println!("    (gave up)");
    false
}

/// One trigger: its rest, the byte the click bit sets at, and the most a
/// full press reaches. `at` is 7 for L and 8 for R in the port's bytes.
#[cfg(target_os = "linux")]
async fn trigger(held: &mut Held, name: &str, at: usize, click: u8) {
    say(&format!(
        "Press {name} slowly all the way to the click, hold it a moment, then let go"
    ));
    let mut rest = None;
    let mut clicked_at = None;
    let mut most = 0u8;
    let mut released = false;
    let finished = until(held, |report| {
        let Some(bytes) = port(report) else {
            return false;
        };
        let byte = bytes[at];
        rest.get_or_insert(byte);
        most = most.max(byte);
        let click_down = bytes[2] & click != 0;
        if click_down && clicked_at.is_none() {
            clicked_at = Some(byte);
        }
        released |= clicked_at.is_some() && !click_down;
        released && byte <= rest.unwrap_or(0).saturating_add(10)
    })
    .await;
    println!(
        "- {name}: rest {rest:?}, click bit set at {clicked_at:?}, most on a full press {most}{}",
        if finished { "" } else { " (prompt gave up)" }
    );
}

/// A stick's reach each way from its first report. `x` is 0 for the main
/// stick and 2 for the C-stick, from the port's first stick byte.
#[cfg(target_os = "linux")]
async fn stick(held: &mut Held, name: &str, x: usize, center: [u8; 2]) {
    say(&format!(
        "Push the {name} all the way left, right, up, and down, then around the rim twice, then let go"
    ));
    let mut ranges = Ranges::new();
    let deadline = tokio::time::Instant::now() + PROMPT;
    while tokio::time::Instant::now() < deadline {
        if let Some(bytes) = port(&next(held).await) {
            ranges.add(&bytes[3..9]);
        }
    }
    let y = x + 1;
    println!(
        "- {name}: center {},{}; x {}..{} (left {}, right {}); y {}..{} (down {}, up {})",
        center[0],
        center[1],
        ranges.min[x],
        ranges.max[x],
        center[0].saturating_sub(ranges.min[x]),
        ranges.max[x].saturating_sub(center[0]),
        ranges.min[y],
        ranges.max[y],
        center[1].saturating_sub(ranges.min[y]),
        ranges.max[y].saturating_sub(center[1]),
    );
}

/// The four ports' status bytes, in report order.
#[cfg(target_os = "linux")]
fn statuses(report: &[u8]) -> Option<[u8; 4]> {
    (report.len() >= 37 && report[0] == 0x21)
        .then(|| [report[1], report[10], report[19], report[28]])
}

/// What the status bytes do when the grey plug, which powers rumble, comes
/// out. Doing nothing is a fine answer: the prompt then runs out.
#[cfg(target_os = "linux")]
async fn grey_plug(held: &mut Held) {
    say("Unplug the adapter's grey USB plug if it has two, or wait");
    let mut seen: Vec<[u8; 4]> = Vec::new();
    let mut ended = None;
    let deadline = tokio::time::Instant::now() + PROMPT;
    while tokio::time::Instant::now() < deadline {
        // A read that stops here is recorded, not a failure: the plug may
        // take the reports with it.
        match tokio::time::timeout(READ, held.read()).await {
            Ok(Ok(report)) => {
                if let Some(status) = statuses(&report)
                    && seen.last() != Some(&status)
                {
                    seen.push(status);
                }
            }
            Ok(Err(lost)) => {
                ended = Some(format!("the read failed: {lost:?}"));
                break;
            }
            Err(_) => {
                ended = Some(format!("no report for {READ:?}"));
                break;
            }
        }
    }
    println!("- the four status bytes, each change in order:");
    for status in &seen {
        println!("  {}", hex(status));
    }
    if let Some(ended) = ended {
        println!("- the reads stopped: {ended}");
    }
}

#[cfg(target_os = "linux")]
async fn record() {
    let info = Usb::find().expect("no GameCube adapter (057e:0337) is plugged in");
    let dir = interface_dir(info.sysfs_path());
    let driver = fs::read_link(dir.join("driver")).ok();
    println!("GameCube adapter recording, plan 0072 step 3");
    println!("- interface {}, driver {driver:?}", dir.display());
    assert_eq!(
        check(&dir),
        Sysfs::Free,
        "the adapter is in use by a program or a kernel driver; not taking it"
    );
    println!();
    println!(">>> Hands off the controller in port 1 until the next prompt");
    std::thread::sleep(Duration::from_secs(3));
    let mut held = Held::claim(&info).expect("the claim failed");
    println!("- control request: {:?}", held.control().await);
    match tokio::time::timeout(READ, held.start()).await {
        Ok(result) => println!("- start byte: {result:?}"),
        Err(_) => panic!("the start byte wasn't taken in {READ:?}"),
    }

    // A real adapter says every port is empty for its first few reports
    // after a take, so the controller's first report isn't the take's.
    let mut before = Vec::new();
    let mut first = Vec::new();
    while first.is_empty() && before.len() < LEAD {
        let report = next(&mut held).await;
        if port(&report).is_some_and(controller) {
            first.push(report);
        } else {
            before.push(report);
        }
    }
    println!("- reports before port 1 showed a controller:");
    for report in &before {
        println!("  `{}`", hex(report));
    }
    assert!(
        !first.is_empty(),
        "no controller in port 1 after {LEAD} reports; plug one in and run again"
    );
    for _ in 0..9 {
        first.push(next(&mut held).await);
    }
    println!("- first reports with the controller:");
    for report in &first {
        println!("  `{}`", hex(report));
    }
    let rest = port(&first[0]).expect("checked above");
    let main_center = [rest[3], rest[4]];
    let c_center = [rest[5], rest[6]];

    trigger(&mut held, "L", 7, 0x08).await;
    trigger(&mut held, "R", 8, 0x04).await;
    stick(&mut held, "C-stick", 2, c_center).await;
    stick(&mut held, "main stick", 0, main_center).await;

    say("Unplug the controller from port 1, wait a second, and plug it back in");
    let mut empty_status = None;
    let mut back = None;
    until(&mut held, |report| {
        let Some(bytes) = port(report) else {
            return false;
        };
        if !controller(bytes) {
            empty_status.get_or_insert(bytes[0]);
        }
        let done = empty_status.is_some() && controller(bytes);
        if done {
            back = Some(report.to_vec());
        }
        done
    })
    .await;
    if let Some(back) = back {
        // The report that showed it back is the one the reader takes its
        // centers and rests from, so it comes first.
        let mut after = vec![back];
        for _ in 0..9 {
            after.push(next(&mut held).await);
        }
        println!("- port 1's status while empty: {empty_status:02x?}");
        println!("- first reports after the controller came back:");
        for report in &after {
            println!("  `{}`", hex(report));
        }
    } else {
        println!("- unplug and replug: not seen");
    }

    grey_plug(&mut held).await;

    drop(held);
    println!();
    println!("Let go of the adapter.");
    std::thread::sleep(Duration::from_millis(1500));
    println!(
        "- driver 1.5 s later: {:?}",
        fs::read_link(dir.join("driver")).ok()
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "takes a real GameCube adapter; needs WINEO_TEST_GC_ADAPTER=1 and someone at the pad"]
fn a_real_adapter_records_its_reports_and_ranges() {
    if std::env::var_os("WINEO_TEST_GC_ADAPTER").as_deref() != Some(OsStr::new("1")) {
        eprintln!("WINEO_TEST_GC_ADAPTER=1 isn't set, so the adapter is left alone");
        return;
    }
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(record());
}
