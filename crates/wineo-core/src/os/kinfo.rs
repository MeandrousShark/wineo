//! Reading the few fields core needs out of macOS's `struct kinfo_proc`, the
//! raw bytes sysctl `KERN_PROC_PID` and `KERN_PROC_PGRP` return. The crate
//! forbids `unsafe`, so the struct is never cast: each field is read at its
//! fixed offset in the arm64 layout (LP64, `extern_proc` then `eproc`). A
//! test on macOS checks these against `ps` for a live and a zombie process.
//! Built on Linux for tests only, so the parsing is checked there too.

/// `sizeof(struct kinfo_proc)` on arm64 macOS.
pub(crate) const SIZE: usize = 648;

/// `kp_proc.p_un.p_starttime`: a `timeval`, seconds then microseconds.
const START_SEC: usize = 0;
const START_USEC: usize = 8;
/// `kp_proc.p_stat`, one byte.
const STAT: usize = 36;
/// `kp_proc.p_pid`.
const PID: usize = 40;
/// `kp_eproc.e_pgid`.
const PGID: usize = 564;

/// `p_stat` values from `<sys/proc.h>`.
const SIDL: u8 = 1;
const SZOMB: u8 = 5;

/// The fields of one process's `kinfo_proc`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Kinfo {
    pub(crate) pid: u32,
    /// Microseconds since the epoch, which still reads for a zombie.
    pub(crate) start_time: u64,
    pub(crate) group: u32,
    pub(crate) zombie: bool,
}

/// One `kinfo_proc`, or None when the bytes can't be one: the wrong size, a
/// state outside `SIDL..=SZOMB`, or a time or number out of range. A caller
/// that gets None can't tell anything about the process.
pub(crate) fn parse(bytes: &[u8]) -> Option<Kinfo> {
    if bytes.len() != SIZE {
        return None;
    }
    let sec = i64::from_ne_bytes(bytes[START_SEC..START_SEC + 8].try_into().ok()?);
    let usec = i32::from_ne_bytes(bytes[START_USEC..START_USEC + 4].try_into().ok()?);
    let stat = bytes[STAT];
    let pid = i32::from_ne_bytes(bytes[PID..PID + 4].try_into().ok()?);
    let group = i32::from_ne_bytes(bytes[PGID..PGID + 4].try_into().ok()?);
    if !(SIDL..=SZOMB).contains(&stat) || !(0..1_000_000).contains(&usec) {
        return None;
    }
    let start_time = u64::try_from(sec)
        .ok()?
        .checked_mul(1_000_000)?
        .checked_add(usec as u64)?;
    Some(Kinfo {
        pid: u32::try_from(pid).ok().filter(|pid| *pid > 0)?,
        start_time,
        group: u32::try_from(group).ok()?,
        zombie: stat == SZOMB,
    })
}

/// Every `kinfo_proc` in `bytes`, a whole number of them, or None when any
/// can't be read.
pub(crate) fn parse_all(bytes: &[u8]) -> Option<Vec<Kinfo>> {
    let (records, rest) = bytes.as_chunks::<SIZE>();
    if !rest.is_empty() {
        return None;
    }
    records.iter().map(|record| parse(record)).collect()
}

/// A `kinfo_proc` for tests, stopped (`SSTOP`) or running (`SRUN`) unless
/// it's a zombie. The bytes core doesn't read are filler.
#[cfg(test)]
pub(crate) fn encode(info: Kinfo, stopped: bool) -> Vec<u8> {
    let mut bytes = vec![0xa5; SIZE];
    let sec = (info.start_time / 1_000_000) as i64;
    let usec = (info.start_time % 1_000_000) as i32;
    bytes[START_SEC..START_SEC + 8].copy_from_slice(&sec.to_ne_bytes());
    bytes[START_USEC..START_USEC + 4].copy_from_slice(&usec.to_ne_bytes());
    bytes[STAT] = match (info.zombie, stopped) {
        (true, _) => SZOMB,
        (false, true) => 4,
        (false, false) => 2,
    };
    bytes[PID..PID + 4].copy_from_slice(&(info.pid as i32).to_ne_bytes());
    bytes[PGID..PGID + 4].copy_from_slice(&(info.group as i32).to_ne_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE: Kinfo = Kinfo {
        pid: 4242,
        start_time: 1_765_000_000_123_456,
        group: 4200,
        zombie: false,
    };

    #[test]
    fn fields_are_read_at_their_offsets() {
        assert_eq!(parse(&encode(LIVE, false)), Some(LIVE));
        assert_eq!(parse(&encode(LIVE, true)), Some(LIVE));
        let zombie = Kinfo {
            zombie: true,
            ..LIVE
        };
        assert_eq!(parse(&encode(zombie, false)), Some(zombie));
    }

    #[test]
    fn bytes_that_cant_be_a_kinfo_proc_read_as_nothing() {
        let good = encode(LIVE, false);
        assert_eq!(parse(&good[..SIZE - 1]), None);
        assert_eq!(parse(&[good.clone(), vec![0]].concat()), None);
        for stat in [0, SZOMB + 1, 0xff] {
            let mut bytes = good.clone();
            bytes[STAT] = stat;
            assert_eq!(parse(&bytes), None, "state {stat}");
        }
        let mut bytes = good.clone();
        bytes[START_USEC..START_USEC + 4].copy_from_slice(&1_000_000i32.to_ne_bytes());
        assert_eq!(parse(&bytes), None);
        let mut bytes = good.clone();
        bytes[START_SEC..START_SEC + 8].copy_from_slice(&(-1i64).to_ne_bytes());
        assert_eq!(parse(&bytes), None);
        for pid in [0i32, -1] {
            let mut bytes = good.clone();
            bytes[PID..PID + 4].copy_from_slice(&pid.to_ne_bytes());
            assert_eq!(parse(&bytes), None, "pid {pid}");
        }
        let mut bytes = good;
        bytes[PGID..PGID + 4].copy_from_slice(&(-1i32).to_ne_bytes());
        assert_eq!(parse(&bytes), None);
    }

    #[test]
    fn a_listing_is_read_whole_or_not_at_all() {
        let other = Kinfo { pid: 4243, ..LIVE };
        let both = [encode(LIVE, false), encode(other, false)].concat();
        assert_eq!(parse_all(&both), Some(vec![LIVE, other]));
        assert_eq!(parse_all(&[]), Some(Vec::new()));
        assert_eq!(parse_all(&both[..SIZE + 1]), None);
        let mut broken = both;
        broken[SIZE + STAT] = 0;
        assert_eq!(parse_all(&broken), None);
    }
}
