//! What a Steam game's reaper is recorded as, shared by every system's
//! process module.

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Reaper {
    pub pid: u32,
    pub start_time: u64,
    pub boot_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
pub struct Baseline {
    pub boot_id: String,
    pub start_ticks: u64,
    pub existing: Vec<Reaper>,
}

/// Whether a launch sent now would reach a Steam client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClientState {
    /// No client of this install is running.
    Absent,
    /// A client process is up but can't take a launch yet: it's verifying,
    /// updating, or a bootstrap about to restart itself.
    Starting,
    /// `steam` hands a launch to the running client.
    Ready,
}
