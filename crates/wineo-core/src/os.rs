//! The calls that differ between operating systems. Each one has a module
//! that provides the same functions, picked at compile time, so the rest of
//! core never names a call one system lacks.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub(crate) use macos::*;

/// What core needs from a process's details: when it started and its
/// process group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProcStat {
    pub(crate) start_time: u64,
    pub(crate) group: u32,
}

// macOS reports every process as unknown until it reads process details.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub(crate) enum ProcRead {
    Found(ProcStat),
    Gone,
    Unknown,
}

/// A birth time as seconds and nanoseconds.
pub(crate) type Birth = (i64, u32);
