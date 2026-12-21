//! Darwin's packed directory metadata. No name is used until the record
//! bounds, name offset and single-component constraint have been checked.
use super::{Meter, Progress};
use std::{
    ffi::OsStr,
    io,
    mem::{offset_of, size_of},
    os::{
        fd::{AsRawFd, OwnedFd},
        unix::ffi::OsStrExt,
    },
    path::{Path, PathBuf},
};
const COMMON: u32 = libc::ATTR_CMN_RETURNED_ATTRS
    | libc::ATTR_CMN_NAME
    | libc::ATTR_CMN_DEVID
    | libc::ATTR_CMN_OBJTYPE
    | libc::ATTR_CMN_MODTIME
    | libc::ATTR_CMN_FILEID;
const FILE: u32 = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE;
const VREG: u32 = 1;
const VDIR: u32 = 2;

// attr.h specifies four-byte field alignment in ascending attribute order.
// Directories omit the file-only fields between this header and the name.
#[repr(C, packed(4))]
struct Record {
    len: u32,
    returned: libc::attribute_set_t,
    name: libc::attrreference_t,
    device: libc::dev_t,
    kind: u32,
    modified: libc::timespec,
    inode: u64,
}

fn next<'a>(buf: &mut &'a [u8]) -> Option<(Record, &'a OsStr, u32, u64)> {
    let header = buf.get(..size_of::<Record>())?;
    // SAFETY: Record consists exclusively of integer fields, with no invalid
    // bit patterns. The checked slice covers the entire unaligned header.
    let r = unsafe { header.as_ptr().cast::<Record>().read_unaligned() };
    let (record, tail) = buf.split_at_checked(r.len as usize)?;
    let start = offset_of!(Record, name).checked_add_signed(r.name.attr_dataoffset as isize)?;
    if start < size_of::<Record>() || r.returned.commonattr & COMMON != COMMON {
        return None;
    }
    let bytes = record
        .get(start..)?
        .get(..r.name.attr_length as usize)?
        .strip_suffix(&[0])?;
    if matches!(bytes, b"" | b"." | b"..") || bytes.contains(&b'/') || bytes.contains(&0) {
        return None;
    }
    let (links, allocated) = if r.kind == VREG {
        if r.returned.fileattr & FILE != FILE {
            return None;
        }
        let extra = record.get(size_of::<Record>()..start)?;
        let links = u32::from_ne_bytes(extra.get(..4)?.try_into().ok()?);
        let allocated = i64::from_ne_bytes(extra.get(4..12)?.try_into().ok()?);
        (links, u64::try_from(allocated).ok()?)
    } else {
        (0, 0)
    };
    *buf = tail;
    Some((r, OsStr::from_bytes(bytes), links, allocated))
}

/// Fall back to statat on filesystems without a usable first batch. After
/// committing any batch, report failures as incomplete rather than counting twice.
pub(super) fn read(
    m: &mut Meter,
    fd: &OwnedFd,
    path: &Path,
    pending: &mut Vec<PathBuf>,
    progress: &Progress,
) -> io::Result<Option<u64>> {
    let mut attrs = libc::attrlist {
        bitmapcount: libc::ATTR_BIT_MAP_COUNT,
        reserved: 0,
        commonattr: COMMON,
        volattr: 0,
        dirattr: 0,
        fileattr: FILE,
        forkattr: 0,
    };
    let mut total = 0;
    let mut started = false;
    m.buffer.resize(32768, 0);
    loop {
        progress.check()?;
        // SAFETY: fd is open throughout, attrs is a valid Darwin attrlist,
        // and the writable, initialized buffer has the exact supplied length.
        let n = unsafe {
            libc::getattrlistbulk(
                fd.as_raw_fd(),
                std::ptr::from_mut(&mut attrs).cast(),
                m.buffer.as_mut_ptr().cast(),
                m.buffer.len(),
                libc::FSOPT_PACK_INVAL_ATTRS.into(),
            )
        };
        if n == 0 {
            return Ok(Some(total));
        }
        if n < 0 {
            if !started {
                return Ok(None);
            }
            m.errors += 1;
            return Ok(Some(total));
        }
        let mut bytes = m.buffer.as_slice();
        for _ in 0..n {
            let Some((r, name, links, allocated)) = next(&mut bytes) else {
                if !started {
                    return Ok(None);
                }
                m.errors += 1;
                return Ok(Some(total));
            };
            started = true;
            match r.kind {
                VDIR => pending.push(path.join(name)),
                VREG => {
                    m.updated = m.updated.max(r.modified.tv_sec.max(0) as u64);
                    if links <= 1 || m.seen.insert((r.device as u64, r.inode)) {
                        total += allocated
                    }
                }
                _ => {}
            }
        }
    }
}
