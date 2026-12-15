//! Reading the few fields core needs out of macOS's `struct kinfo_proc`, from
//! the process table sysctl `kern.proc.all` returns as raw bytes. The crate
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

/// Where a pid stands in a process table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lookup {
    Found(Kinfo),
    Gone,
}

/// The process table, every `kinfo_proc` sysctl `kern.proc.all` returned.
pub(crate) struct Table<'a> {
    records: &'a [[u8; SIZE]],
}

impl<'a> Table<'a> {
    /// None when `bytes` can't be the whole table: not a whole number of
    /// records, or without a readable record for this process (`own_pid`).
    /// A later macOS that changes the struct's size or layout fails here,
    /// rather than every process reading as gone.
    pub(crate) fn new(bytes: &'a [u8], own_pid: u32) -> Option<Self> {
        let (records, rest) = bytes.as_chunks::<SIZE>();
        if !rest.is_empty() {
            return None;
        }
        let table = Self { records };
        matches!(table.process(own_pid), Some(Lookup::Found(_))).then_some(table)
    }

    /// None when its record can't be read.
    pub(crate) fn process(&self, pid: u32) -> Option<Lookup> {
        let mut rows = self.rows_where(PID, pid);
        let Some(record) = rows.next() else {
            return Some(Lookup::Gone);
        };
        if rows.next().is_some() {
            return None;
        }
        parse(record)
            .filter(|info| info.pid == pid)
            .map(Lookup::Found)
    }

    /// Every process in `group`, zombies included, or None when any of them
    /// can't be read or has a second record anywhere in the table, which
    /// could say it's live in another group.
    pub(crate) fn group(&self, group: u32) -> Option<Vec<Kinfo>> {
        self.rows_where(PGID, group)
            .map(|record| {
                parse(record)
                    .filter(|info| info.group == group)
                    .filter(|info| self.rows_where(PID, info.pid).nth(1).is_none())
            })
            .collect()
    }

    /// Records whose field at `offset` is `value`, matched on the raw bytes
    /// so a record that wouldn't parse (the kernel's pid 0) only matters
    /// when it's the one asked for.
    fn rows_where(&self, offset: usize, value: u32) -> impl Iterator<Item = &'a [u8; SIZE]> {
        let records = self.records;
        records.iter().filter(move |record| {
            record
                .get(offset..offset + 4)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_ne_bytes)
                == Some(value)
        })
    }
}

/// How many times in all a table read that outgrew its buffer is tried.
pub(crate) const READ_TRIES: usize = 4;

/// Runs `read` again when it fails with `ENOMEM`. The kernel sizes the
/// table's buffer with room for only a few more processes, so a burst of
/// new ones between sizing and reading fails a read that fits on a retry.
pub(crate) fn read_retrying<T>(mut read: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut tries = 1;
    loop {
        match read() {
            Err(err)
                if err.raw_os_error() == Some(rustix::io::Errno::NOMEM.raw_os_error())
                    && tries < READ_TRIES =>
            {
                tries += 1;
            }
            other => return other,
        }
    }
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
    fn a_table_finds_a_process_or_says_it_is_gone() {
        let own = Kinfo {
            pid: 77,
            group: 77,
            ..LIVE
        };
        let sibling = Kinfo { pid: 4243, ..LIVE };
        let zombie = Kinfo {
            pid: 4244,
            zombie: true,
            ..LIVE
        };
        let other_group = Kinfo {
            pid: 4245,
            group: 4300,
            ..LIVE
        };
        // The kernel's own record has pid 0, which doesn't parse.
        let kernel = vec![0; SIZE];
        let bytes = [
            kernel,
            encode(own, false),
            encode(LIVE, false),
            encode(sibling, true),
            encode(zombie, false),
            encode(other_group, false),
        ]
        .concat();
        let table = Table::new(&bytes, own.pid).expect("a whole table");
        assert_eq!(table.process(LIVE.pid), Some(Lookup::Found(LIVE)));
        assert_eq!(table.process(zombie.pid), Some(Lookup::Found(zombie)));
        assert_eq!(table.process(9999), Some(Lookup::Gone));
        assert_eq!(table.group(LIVE.group), Some(vec![LIVE, sibling, zombie]));
        assert_eq!(table.group(4300), Some(vec![other_group]));
        assert_eq!(table.group(9999), Some(Vec::new()));
    }

    #[test]
    fn a_table_that_isnt_whole_reads_as_unknown() {
        let own = Kinfo {
            pid: 77,
            group: 77,
            ..LIVE
        };
        let bytes = [encode(own, false), encode(LIVE, false)].concat();
        assert!(Table::new(&bytes, own.pid).is_some());
        assert!(Table::new(&bytes[..2 * SIZE - 1], own.pid).is_none());
        assert!(Table::new(&[bytes.clone(), vec![0]].concat(), own.pid).is_none());
        assert!(Table::new(&bytes[SIZE..], own.pid).is_none());
        assert!(Table::new(&[], own.pid).is_none());
        let mut own_unreadable = bytes.clone();
        own_unreadable[STAT] = 0;
        assert!(Table::new(&own_unreadable, own.pid).is_none());
    }

    #[test]
    fn a_record_that_cant_be_read_is_unknown_not_gone() {
        let own = Kinfo {
            pid: 77,
            group: 77,
            ..LIVE
        };
        let mut bytes = [encode(own, false), encode(LIVE, false)].concat();
        bytes[SIZE + STAT] = 0;
        let table = Table::new(&bytes, own.pid).expect("a whole table");
        assert_eq!(table.process(LIVE.pid), None);
        assert_eq!(table.group(LIVE.group), None);
        // The unreadable record isn't in group 4300, so that group reads.
        assert_eq!(table.group(4300), Some(Vec::new()));
        let doubled = [encode(own, false), encode(LIVE, false), encode(LIVE, false)].concat();
        let table = Table::new(&doubled, own.pid).expect("a whole table");
        assert_eq!(table.process(LIVE.pid), None);
        assert_eq!(table.group(LIVE.group), None);
        // A zombie record in the group can't hide a live one for the same pid
        // elsewhere.
        let zombie = Kinfo {
            zombie: true,
            ..LIVE
        };
        let elsewhere = Kinfo {
            group: 4300,
            ..LIVE
        };
        let split = [
            encode(own, false),
            encode(zombie, false),
            encode(elsewhere, false),
        ]
        .concat();
        let table = Table::new(&split, own.pid).expect("a whole table");
        assert_eq!(table.group(LIVE.group), None);
        assert_eq!(table.group(4300), None);
    }

    #[test]
    fn a_table_read_that_outgrew_its_buffer_is_tried_again() {
        let outgrown = || std::io::Error::from(rustix::io::Errno::NOMEM);
        let mut calls = 0;
        let read = read_retrying(|| {
            calls += 1;
            if calls < READ_TRIES {
                Err(outgrown())
            } else {
                Ok(calls)
            }
        });
        assert_eq!(read.unwrap(), READ_TRIES);

        let mut calls = 0;
        let read: std::io::Result<()> = read_retrying(|| {
            calls += 1;
            Err(outgrown())
        });
        assert!(read.is_err());
        assert_eq!(calls, READ_TRIES);

        let mut calls = 0;
        let read: std::io::Result<()> = read_retrying(|| {
            calls += 1;
            Err(std::io::Error::from(rustix::io::Errno::PERM))
        });
        assert!(read.is_err());
        assert_eq!(calls, 1);
    }
}
