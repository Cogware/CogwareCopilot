// SPDX-License-Identifier: GPL-3.0-only
//! A scripted car for the upload tests: it takes every frame and replies as told.

use super::*;

/// A car that takes everything and says what a real one would.
#[derive(Default)]
pub(crate) struct Fake {
    pub sent: Vec<Vec<u8>>,
    pub replies: Vec<u8>,
    pub free: u32,
    pub taken: u32,
    /// The image its reports are about, when one is said before any was
    /// opened: node, kind, slot.
    pub about: Option<[u8; 3]>,
}

impl Fake {
    pub fn with_room(free: u32) -> Self {
        Self {
            free,
            ..Self::default()
        }
    }
    /// How many opening frames it has been sent.
    pub fn opens(&self) -> usize {
        self.sent
            .iter()
            .filter(|f| f.get(2) == Some(&KIND_XFER_BEGIN))
            .count()
    }

    /// How many data frames carried image starting at `offset`.
    pub fn at_offset(&self, offset: u32) -> usize {
        self.sent
            .iter()
            .filter(|f| {
                f.get(2) == Some(&KIND_XFER_DATA)
                    && f.get(5..9).is_some_and(|b| b == offset.to_le_bytes())
            })
            .count()
    }
    pub fn report(&mut self, phase: u8, reason: u8, size: u32, percent: u8) {
        let mut payload = [0u8; wire::REPORT_LEN];
        payload[0] = phase;
        payload[1] = reason;
        // About the image last opened, as the car's are: node, kind, slot.
        let opened = self
            .sent
            .iter()
            .rev()
            .find(|f| f.get(2) == Some(&KIND_XFER_BEGIN))
            .and_then(|begin| <[u8; 3]>::try_from(&begin[5..8]).ok());
        if let Some(about) = opened.or(self.about) {
            payload[2..5].copy_from_slice(&about);
        }
        payload[5..9].copy_from_slice(&self.taken.to_le_bytes());
        payload[9..13].copy_from_slice(&size.to_le_bytes());
        payload[13] = percent;
        payload[14..18].copy_from_slice(&self.free.to_le_bytes());
        let mut frame = [0u8; wire::MAX_FRAME];
        let n = wire::encode(KIND_XFER_REPORT, &payload, &mut frame).expect("a report frames");
        self.replies.extend_from_slice(&frame[..n]);
    }
}

impl Transport for Fake {
    fn send(&mut self, frame: &[u8]) -> Result<bool, Error> {
        self.sent.push(frame.to_vec());
        Ok(true)
    }
    fn poll(&mut self, out: &mut Vec<u8>) -> Result<(), Error> {
        out.append(&mut self.replies);
        Ok(())
    }
    fn describe(&self) -> String {
        "a fake".into()
    }
}
