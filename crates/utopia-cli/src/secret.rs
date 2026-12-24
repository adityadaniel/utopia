use std::io::Write;

use anyhow::Result;

pub fn prompt_secret(prompt: &str) -> Result<String> {
    eprint!("{prompt}");
    std::io::stderr().flush()?;
    let tty = std::fs::File::open("/dev/tty").ok();
    let hidden = tty
        .as_ref()
        .and_then(|t| echo::Hidden::on(t).ok().flatten());
    let mut line = String::new();
    let read = std::io::stdin().read_line(&mut line);
    drop(hidden);
    eprintln!();
    read?;
    Ok(line.trim_end_matches(['\n', '\r']).to_string())
}

#[cfg(unix)]
pub(crate) mod echo {
    use std::os::fd::{AsRawFd, RawFd};
    use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

    const SIGNALS: [libc::c_int; 4] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT];

    static FD: AtomicI32 = AtomicI32::new(-1);
    static LOCAL_MODES: AtomicU64 = AtomicU64::new(0);

    pub(crate) fn restore_saved_modes() {
        let fd = FD.load(Ordering::SeqCst);
        if fd < 0 {
            return;
        }
        // SAFETY: `termios` is plain data, so all-zero is a valid value to read into.
        let mut modes: libc::termios = unsafe { std::mem::zeroed() };
        // SAFETY: tcgetattr and tcsetattr are async-signal-safe and only read or write
        // `modes`, a live local; a closed or foreign `fd` makes them fail, not misbehave.
        unsafe {
            if libc::tcgetattr(fd, &mut modes) == 0 {
                modes.c_lflag = LOCAL_MODES.load(Ordering::SeqCst) as libc::tcflag_t;
                libc::tcsetattr(fd, libc::TCSANOW, &modes);
            }
        }
    }

    extern "C" fn restore_and_reraise(signal: libc::c_int) {
        restore_saved_modes();
        // SAFETY: signal and raise are async-signal-safe; the default action ends the
        // process the way the signal would have without this handler.
        unsafe {
            libc::signal(signal, libc::SIG_DFL);
            libc::raise(signal);
        }
    }

    pub(crate) struct Hidden {
        fd: RawFd,
        saved: libc::termios,
        previous: [Option<libc::sigaction>; SIGNALS.len()],
    }

    impl Hidden {
        pub(crate) fn on(tty: &impl AsRawFd) -> std::io::Result<Option<Self>> {
            Self::on_fd(tty.as_raw_fd())
        }

        pub(crate) fn on_fd(fd: RawFd) -> std::io::Result<Option<Self>> {
            // SAFETY: `termios` is plain data, so all-zero is a valid value to read into.
            let mut saved: libc::termios = unsafe { std::mem::zeroed() };
            // SAFETY: tcgetattr writes only into `saved`, a live local.
            if unsafe { libc::tcgetattr(fd, &mut saved) } != 0 {
                return Ok(None);
            }
            LOCAL_MODES.store(saved.c_lflag as u64, Ordering::SeqCst);
            FD.store(fd, Ordering::SeqCst);
            let mut hidden = Self {
                fd,
                saved,
                previous: [None; SIGNALS.len()],
            };
            for (slot, signal) in hidden.previous.iter_mut().zip(SIGNALS) {
                *slot = install(signal)?;
            }
            let mut quiet = saved;
            quiet.c_lflag &= !libc::ECHO;
            // SAFETY: tcsetattr reads `quiet`, a live local copy of the terminal's modes.
            if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &quiet) } != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(Some(hidden))
        }
    }

    fn install(signal: libc::c_int) -> std::io::Result<Option<libc::sigaction>> {
        // SAFETY: `sigaction` is plain data, so all-zero is a valid value to read into.
        let mut previous: libc::sigaction = unsafe { std::mem::zeroed() };
        // SAFETY: a null new action only reads the current one into `previous`.
        if unsafe { libc::sigaction(signal, std::ptr::null(), &mut previous) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        if previous.sa_sigaction == libc::SIG_IGN {
            return Ok(None);
        }
        // SAFETY: as above, all-zero is a valid `sigaction` to fill in.
        let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
        action.sa_sigaction = restore_and_reraise as *const () as libc::sighandler_t;
        // SAFETY: `restore_and_reraise` only makes async-signal-safe calls, and both
        // pointers are live locals.
        if unsafe { libc::sigaction(signal, &action, &mut previous) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Some(previous))
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            // SAFETY: tcsetattr reads `self.saved`, the modes this guard took over.
            unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &self.saved) };
            FD.store(-1, Ordering::SeqCst);
            for (previous, signal) in self.previous.iter().zip(SIGNALS) {
                if let Some(previous) = previous {
                    // SAFETY: `previous` is the action `install` read for this signal.
                    unsafe { libc::sigaction(signal, previous, std::ptr::null_mut()) };
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        struct Pty {
            controller: RawFd,
            terminal: RawFd,
        }

        impl Pty {
            fn open() -> Self {
                let (mut controller, mut terminal) = (-1, -1);
                // SAFETY: openpty writes two descriptors into the live locals; the name,
                // modes and size arguments may be null.
                let r = unsafe {
                    libc::openpty(
                        &mut controller,
                        &mut terminal,
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                        std::ptr::null_mut(),
                    )
                };
                assert_eq!(r, 0, "openpty: {}", std::io::Error::last_os_error());
                Self {
                    controller,
                    terminal,
                }
            }

            fn echoes(&self) -> bool {
                // SAFETY: as in `restore_saved_modes`.
                let mut modes: libc::termios = unsafe { std::mem::zeroed() };
                // SAFETY: tcgetattr writes only into `modes`, a live local.
                assert_eq!(unsafe { libc::tcgetattr(self.terminal, &mut modes) }, 0);
                modes.c_lflag & libc::ECHO != 0
            }
        }

        impl Drop for Pty {
            fn drop(&mut self) {
                // SAFETY: both descriptors came from openpty and are closed once.
                unsafe {
                    libc::close(self.terminal);
                    libc::close(self.controller);
                }
            }
        }

        #[test]
        fn p0_8_echo_is_off_while_reading_and_back_after() {
            let pty = Pty::open();
            assert!(pty.echoes());
            let hidden = Hidden::on_fd(pty.terminal).unwrap().expect("a terminal");
            assert!(!pty.echoes());
            drop(hidden);
            assert!(pty.echoes());
        }

        #[test]
        fn p0_8_a_descriptor_that_is_not_a_terminal_is_read_as_it_is() {
            let file = tempfile::tempfile().unwrap();
            assert!(Hidden::on(&file).unwrap().is_none());
        }

        const CTRL_C_CHILD: &str = "UTOPIA_TEST_CTRL_C_CHILD";

        #[test]
        fn p0_8_child_that_gets_ctrl_c_while_reading() {
            if std::env::var_os(CTRL_C_CHILD).is_none() {
                return;
            }
            let _hidden = Hidden::on_fd(libc::STDIN_FILENO)
                .unwrap()
                .expect("a terminal");
            // SAFETY: raise takes any signal number and SIGINT is one.
            unsafe { libc::raise(libc::SIGINT) };
        }

        #[test]
        fn p0_8_ctrl_c_while_reading_gives_the_echo_back() {
            use std::os::fd::BorrowedFd;
            use std::os::unix::process::ExitStatusExt;
            let pty = Pty::open();
            // SAFETY: `pty` owns the descriptor and lives past this borrow.
            let terminal = unsafe { BorrowedFd::borrow_raw(pty.terminal) };
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("secret::echo::tests::p0_8_child_that_gets_ctrl_c_while_reading")
                .env(CTRL_C_CHILD, "1")
                .stdin(terminal.try_clone_to_owned().unwrap())
                .output()
                .unwrap();
            assert_eq!(
                child.status.signal(),
                Some(libc::SIGINT),
                "Ctrl-C still ends the process: {child:?}"
            );
            assert!(pty.echoes(), "the terminal echoes again after Ctrl-C");
        }
    }
}

#[cfg(not(unix))]
pub(crate) mod echo {
    pub(crate) struct Hidden;

    impl Hidden {
        pub(crate) fn on<T>(_tty: &T) -> std::io::Result<Option<Self>> {
            Ok(None)
        }
    }
}
