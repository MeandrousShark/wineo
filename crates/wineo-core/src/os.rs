//! The calls that differ between operating systems. Each one has a module
//! that provides the same functions, picked at compile time, so the rest of
//! core never names a call one system lacks.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

/// What core needs from a process's details: its state as `/proc/<pid>/stat`
/// spells it (`Z` for a zombie, `X` or `x` for a dead task), when it started,
/// and its process group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProcStat {
    pub(crate) state: char,
    pub(crate) start_time: u64,
    pub(crate) group: u32,
}

pub(crate) enum ProcRead {
    Found(ProcStat),
    Gone,
    Unknown,
}

/// A birth time as seconds and nanoseconds.
pub(crate) type Birth = (i64, u32);
