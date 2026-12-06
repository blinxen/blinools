use std::{
    io,
    os::fd::{AsFd, AsRawFd, BorrowedFd},
};

use anyhow::Context;

pub fn set_raw_mode(fd: BorrowedFd<'_>) -> anyhow::Result<()> {
    make_raw(fd)?;
    Ok(())
}

pub struct RawMode<F: AsFd> {
    fd: F,
    original: libc::termios,
}

impl<F: AsFd> RawMode<F> {
    pub fn enable(fd: F) -> anyhow::Result<Self> {
        let original = make_raw(fd.as_fd())?;
        Ok(Self { fd, original })
    }
}

impl<F: AsFd> Drop for RawMode<F> {
    fn drop(&mut self) {
        unsafe { libc::tcsetattr(self.fd.as_fd().as_raw_fd(), libc::TCSANOW, &self.original) };
    }
}

fn make_raw(fd: BorrowedFd<'_>) -> Result<libc::termios, anyhow::Error> {
    let fd = fd.as_raw_fd();
    let mut original: libc::termios = unsafe { std::mem::zeroed() };
    unsafe {
        if libc::tcgetattr(fd, &mut original) != 0 {
            return Err(io::Error::last_os_error()).context("reading terminal settings");
        }
        let mut settings = original;
        libc::cfmakeraw(&mut settings);
        if libc::tcsetattr(fd, libc::TCSANOW, &settings) != 0 {
            return Err(io::Error::last_os_error()).context("switching the terminal to raw mode");
        }
    }

    Ok(original)
}
