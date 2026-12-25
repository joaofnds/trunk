use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::mem::MaybeUninit;
use std::os::fd::AsRawFd;
use std::os::unix::fs::MetadataExt;
use std::ptr::NonNull;

// Darwin represents the full, ordered ACL (including inherited flags) through
// these functions in <sys/acl.h>. A null result with ENOENT means no ACL.
unsafe extern "C" {
    fn acl_get_fd(fd: libc::c_int) -> *mut c_void;
    fn acl_init(count: libc::c_int) -> *mut c_void;
    fn acl_set_fd(fd: libc::c_int, acl: *mut c_void) -> libc::c_int;
    fn acl_free(acl: *mut c_void) -> libc::c_int;
    fn acl_size(acl: *mut c_void) -> libc::ssize_t;
    fn acl_copy_ext(buf: *mut c_void, acl: *mut c_void, size: libc::ssize_t) -> libc::ssize_t;
}

struct Acl(NonNull<c_void>);

impl Drop for Acl {
    fn drop(&mut self) {
        unsafe { acl_free(self.0.as_ptr()) };
    }
}

impl Acl {
    fn read(file: &File) -> io::Result<Option<Self>> {
        let Some(ptr) = NonNull::new(unsafe { acl_get_fd(file.as_raw_fd()) }) else {
            let error = io::Error::last_os_error();
            if error.kind() == io::ErrorKind::NotFound {
                return Ok(None);
            }

            return Err(error);
        };

        Ok(Some(Self(ptr)))
    }

    fn empty() -> io::Result<Self> {
        NonNull::new(unsafe { acl_init(0) })
            .map(Self)
            .ok_or_else(io::Error::last_os_error)
    }

    fn apply(&self, file: &File) -> io::Result<()> {
        if unsafe { acl_set_fd(file.as_raw_fd(), self.0.as_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(())
    }

    fn bytes(&self) -> io::Result<Vec<u8>> {
        let size = unsafe { acl_size(self.0.as_ptr()) };
        let mut data = vec![0; usize::try_from(size).map_err(|_| io::Error::last_os_error())?];
        if unsafe { acl_copy_ext(data.as_mut_ptr().cast(), self.0.as_ptr(), size) } != size {
            return Err(io::Error::last_os_error());
        }

        Ok(data)
    }
}

// Darwin's extended stat captures the mode, ownership and ACL together. Its
// extended chmod installs the same security descriptor with one kernel request.
unsafe extern "C" {
    fn filesec_init() -> *mut c_void;
    fn filesec_free(sec: *mut c_void);
    fn filesec_get_property(
        sec: *mut c_void,
        property: libc::c_int,
        value: *mut c_void,
    ) -> libc::c_int;
    fn filesec_set_property(
        sec: *mut c_void,
        property: libc::c_int,
        value: *const c_void,
    ) -> libc::c_int;
    #[cfg_attr(target_arch = "x86_64", link_name = "fstatx_np$INODE64")]
    fn fstatx_np(fd: libc::c_int, stat: *mut libc::stat, sec: *mut c_void) -> libc::c_int;
    fn fchmodx_np(fd: libc::c_int, sec: *mut c_void) -> libc::c_int;
}

struct SecurityDescriptor(NonNull<c_void>);

impl Drop for SecurityDescriptor {
    fn drop(&mut self) {
        unsafe { filesec_free(self.0.as_ptr()) };
    }
}

struct FileAccess {
    descriptor: SecurityDescriptor,
    uid: libc::uid_t,
    gid: libc::gid_t,
    mode: libc::mode_t,
    acl: Option<Vec<u8>>,
}

impl FileAccess {
    fn capture(file: &File) -> io::Result<Self> {
        // FILESEC_ACL is defined in Darwin's <sys/fcntl.h>.
        const FILESEC_ACL: libc::c_int = 5;
        let descriptor = SecurityDescriptor(
            NonNull::new(unsafe { filesec_init() }).ok_or_else(io::Error::last_os_error)?,
        );
        let sec = descriptor.0.as_ptr();
        let mut stat = MaybeUninit::uninit();
        if unsafe { fstatx_np(file.as_raw_fd(), stat.as_mut_ptr(), sec) } != 0 {
            return Err(io::Error::last_os_error());
        }

        let stat = unsafe { stat.assume_init() };
        let mut raw_acl: *mut c_void = std::ptr::null_mut();
        let acl = if unsafe { filesec_get_property(sec, FILESEC_ACL, (&raw mut raw_acl).cast()) }
            == 0
        {
            let acl =
                Acl(NonNull::new(raw_acl).ok_or_else(|| io::Error::other("Invalid file ACL."))?);
            Some(acl.bytes()?)
        } else {
            let error = io::Error::last_os_error();
            if error.kind() != io::ErrorKind::NotFound {
                return Err(error);
            }

            // An omitted ACL leaves the destination's ACL intact. Supply an
            // explicit empty ACL so applying this snapshot also clears one.
            let empty = Acl::empty()?;
            let ptr = empty.0.as_ptr();
            if unsafe { filesec_set_property(sec, FILESEC_ACL, (&raw const ptr).cast()) } != 0 {
                return Err(io::Error::last_os_error());
            }

            None
        };
        Ok(Self {
            descriptor,
            uid: stat.st_uid,
            gid: stat.st_gid,
            mode: stat.st_mode,
            acl,
        })
    }

    fn matches(&self, file: &File) -> io::Result<bool> {
        let target = Self::capture(file)?;
        Ok((self.uid, self.gid, self.mode, &self.acl)
            == (target.uid, target.gid, target.mode, &target.acl))
    }

    fn apply(&self, file: &File) -> io::Result<()> {
        if unsafe { fchmodx_np(file.as_raw_fd(), self.descriptor.0.as_ptr()) } != 0 {
            return Err(io::Error::last_os_error());
        }

        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct AccessCopy<'a> {
    pub(crate) from: &'a File,
    pub(crate) to: &'a File,
}

pub(crate) fn copy_file_access(AccessCopy { from, to }: AccessCopy<'_>) -> io::Result<()> {
    let access = FileAccess::capture(from)?;
    access.apply(to)?;
    if !access.matches(from)? || !access.matches(to)? {
        return Err(io::Error::other(
            "Could not preserve file ownership, permissions and access control list.",
        ));
    }

    Ok(())
}

pub(crate) fn privatize_new_directory(dir: &File) -> io::Result<()> {
    let meta = dir.metadata()?;
    if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o777 != 0o700 {
        return Err(io::Error::other(
            "Private directories must belong to you and have mode 0700.",
        ));
    }

    if Acl::read(dir)?.is_some() {
        Acl::empty()?.apply(dir)?;
    }

    Ok(())
}
