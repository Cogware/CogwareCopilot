// SPDX-License-Identifier: GPL-3.0-only
//! A short string formatted on the stack, for the paths that run every frame
//! and so may not allocate.

/// The most bytes a [`TextBuf`] holds: enough for any `f32` with no fraction.
const TEXT_BUF_LEN: usize = 48;

/// A short formatted string held on the stack, so a frame need not allocate
/// to draw a number.
///
/// Formatting past the capacity fails and keeps what was written before it.
pub(crate) struct TextBuf {
    buf: [u8; TEXT_BUF_LEN],
    len: usize,
}

impl TextBuf {
    /// An empty buffer.
    pub(crate) const fn new() -> Self {
        Self {
            buf: [0; TEXT_BUF_LEN],
            len: 0,
        }
    }

    /// What has been written so far.
    pub(crate) fn as_str(&self) -> &str {
        // Only whole `&str`s are ever copied in, so the bytes are always
        // valid UTF-8 and the fallback is never taken.
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl core::fmt::Write for TextBuf {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let end = self.len + s.len();
        let dst = self.buf.get_mut(self.len..end).ok_or(core::fmt::Error)?;
        dst.copy_from_slice(s.as_bytes());
        self.len = end;
        Ok(())
    }
}
