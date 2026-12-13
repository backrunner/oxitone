//! Control-side process ownership. Only the session socket may cross a concurrent helper launch.
use std::{io, os::unix::net::UnixStream, path::Path};

pub(super) struct ChildGuard(libc::pid_t);

impl ChildGuard {
    pub(super) fn id(&self) -> u32 {
        self.0 as u32
    }

    #[cfg(target_os = "macos")]
    pub(super) fn spawn(path: &Path, socket: UnixStream) -> io::Result<Self> {
        macos::launch(path, socket).map(Self)
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn spawn(_: &Path, _: UnixStream) -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }

    #[cfg(target_os = "macos")]
    pub(super) fn running(&self) -> bool {
        // Keep the PID reserved until Drop can signal the entire private process group.
        // SAFETY: waitid writes a siginfo_t for our child only. Zero means no change.
        unsafe {
            let mut info: libc::siginfo_t = std::mem::zeroed();
            loop {
                let flags = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
                if libc::waitid(libc::P_PID, self.0 as _, &mut info, flags) == 0 {
                    return info.si_pid == 0;
                }
                if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    return false;
                }
            }
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn running(&self) -> bool {
        false
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        // SAFETY: only a successful spawn constructs a guard. It owns the child and its group.
        unsafe {
            libc::kill(-self.0, libc::SIGKILL);
            libc::kill(self.0, libc::SIGKILL);
            while libc::waitpid(self.0, std::ptr::null_mut(), 0) == -1 {
                if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                    break;
                }
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::{
        ffi::CString,
        os::unix::{ffi::OsStrExt, io::AsRawFd},
        ptr,
    };

    fn check(code: libc::c_int) -> io::Result<()> {
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code))
        }
    }

    pub(super) fn launch(path: &Path, socket: UnixStream) -> io::Result<libc::pid_t> {
        let path = CString::new(path.as_os_str().as_bytes())?;
        let argv = [
            path.as_ptr().cast_mut(),
            c"--stream".as_ptr().cast_mut(),
            ptr::null_mut(),
        ];
        let environment = std::env::vars_os()
            .map(|(mut key, value)| {
                key.push("=");
                key.push(value);
                CString::new(key.as_bytes())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut envp: Vec<_> = environment.iter().map(|s| s.as_ptr().cast_mut()).collect();
        envp.push(ptr::null_mut());

        // macOS fork/exec can inherit another thread's temporary exec-status pipe before
        // it sets CLOEXEC. Its parent then waits for this unrelated, long-lived helper.
        // SAFETY: both lists are null-terminated and backed by live CStrings. The socket
        // remains owned until spawn returns. Each initialized object is destroyed once.
        unsafe {
            let mut attr = ptr::null_mut();
            let mut actions = ptr::null_mut();
            check(libc::posix_spawnattr_init(&mut attr))?;
            if let Err(e) = check(libc::posix_spawn_file_actions_init(&mut actions)) {
                libc::posix_spawnattr_destroy(&mut attr);
                return Err(e);
            }
            let result = (|| {
                let flags = libc::POSIX_SPAWN_CLOEXEC_DEFAULT | libc::POSIX_SPAWN_SETPGROUP;
                check(libc::posix_spawnattr_setflags(&mut attr, flags as _))?;
                check(libc::posix_spawnattr_setpgroup(&mut attr, 0))?;
                check(libc::posix_spawn_file_actions_adddup2(
                    &mut actions,
                    socket.as_raw_fd(),
                    3,
                ))?;
                for fd in 0..=2 {
                    check(libc::posix_spawn_file_actions_addopen(
                        &mut actions,
                        fd,
                        c"/dev/null".as_ptr(),
                        libc::O_RDWR,
                        0,
                    ))?;
                }
                let mut pid = 0;
                check(libc::posix_spawn(
                    &mut pid,
                    path.as_ptr(),
                    &actions,
                    &attr,
                    argv.as_ptr(),
                    envp.as_ptr(),
                ))?;
                Ok(pid)
            })();
            libc::posix_spawn_file_actions_destroy(&mut actions);
            libc::posix_spawnattr_destroy(&mut attr);
            result
        }
    }
}
