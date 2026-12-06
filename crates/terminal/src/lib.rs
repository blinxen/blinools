use std::os::fd::{AsRawFd, BorrowedFd};

mod buffer;
mod drawing;
mod raw_mode;
mod rect;
mod session;

pub use buffer::Buffer;
pub use drawing::{border, build_line, build_row};
pub use raw_mode::{RawMode, set_raw_mode};
pub use rect::Rect;
pub use session::Session;

pub fn copy_window_size(source: BorrowedFd<'_>, target: BorrowedFd<'_>) {
    unsafe {
        let mut size: libc::winsize = std::mem::zeroed();
        if libc::ioctl(source.as_raw_fd(), libc::TIOCGWINSZ, &mut size) != 0 {
            return;
        }
        libc::ioctl(target.as_raw_fd(), libc::TIOCSWINSZ, &size);
    }
}
