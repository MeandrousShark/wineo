//! The calls that differ between operating systems. Each one has a module
//! that provides the same functions, picked at compile time, so the rest of
//! core never names a call one system lacks.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(any(target_os = "macos", test))]
mod kinfo;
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

pub(crate) enum ProcRead {
    Found(ProcStat),
    Gone,
    Unknown,
}

/// One look at the clocks a kill's cutoff after its leader's signal comes
/// from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ClockRead {
    /// A clock that only moves forward and keeps counting through sleep,
    /// for how long passed between two looks.
    pub(crate) elapsed: u64,
    /// The clock processes' start times are stamped from.
    pub(crate) start: u64,
}

/// A birth time as seconds and nanoseconds.
pub(crate) type Birth = (i64, u32);
