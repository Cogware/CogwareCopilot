// SPDX-License-Identifier: GPL-3.0-only
//! Pushing a scene, a rig or a firmware image to the car from the editor.
//!
//! The frames are `cogware_can::wire`'s whatever carries them, so a link only
//! has to move bytes, and that is the whole of [`Transport`]. The server
//! streams an image through a buffer far smaller than the image, so [`Push`]
//! sends only as much as the last report said there was room for. A failed
//! push is reported with its reason and never retried whole.

use cogware_can::wire::{
    self, KIND_XFER_ABORT, KIND_XFER_BEGIN, KIND_XFER_DATA, KIND_XFER_REPORT, MAX_PAYLOAD,
    PHASE_DONE, Report, Target,
};

pub mod bluetooth;
mod cancel;
pub mod cli;
mod connection;
mod destination;
mod diagnostics;
mod fonts;
pub(crate) mod job;
mod monitor;
mod recover;
mod send;
pub mod ui;
pub mod watch;
pub mod wifi;

pub use fonts::Font;
pub use send::*;

/// Whether to print what a push is deciding: sent, staged and free, the three
/// numbers a stalled transfer disagrees about. Off unless `COGWARE_PUSH_DEBUG`
/// is set.
fn tracing() -> bool {
    std::env::var_os("COGWARE_PUSH_DEBUG").is_some()
}

/// Bytes of image in one data frame: the payload less the offset in front of
/// it, so a slow link spends as little as it can on headers.
pub const CHUNK: usize = MAX_PAYLOAD - wire::DATA_HEADER_LEN;

/// How a host's bytes reach the car: whole frames out, raw bytes back, and
/// nothing about what either means.
pub trait Transport: Send {
    /// Offer one encoded frame to the link, without blocking.
    ///
    /// `Ok(false)` means the link is full and has not taken it: offer the same
    /// frame again later. A send that waited instead would stop the caller
    /// reading the reports that say when to send more.
    fn send(&mut self, frame: &[u8]) -> Result<bool, Error>;

    /// Append whatever has arrived to `out`, without waiting. Nothing is the
    /// ordinary case.
    fn poll(&mut self, out: &mut Vec<u8>) -> Result<(), Error>;

    /// A name for the link, for putting in front of a person.
    fn describe(&self) -> String;

    /// Let go of the link and wait, briefly, until it has gone.
    ///
    /// For a caller about to exit. Dropping a link leaves the letting go to
    /// a thread of its own, which a process that is ending does not outlive.
    fn close(&mut self) {}
}

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The link itself failed.
    Link(String),
    /// Nothing was found to connect to.
    NotFound(String),
    /// The server said no, and this is its reason code.
    Refused(u8),
    /// The server stopped saying anything.
    Silent,
}

/// A failure that is only a sentence is a link failure.
impl From<String> for Error {
    fn from(why: String) -> Self {
        Error::Link(why)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Link(why) => write!(f, "the link failed: {why}"),
            Error::NotFound(what) => write!(f, "nothing to connect to: {what}"),
            Error::Refused(code) => write!(f, "the car refused it ({})", reason(*code)),
            Error::Silent => write!(f, "the car stopped answering"),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    /// Whether the link was lost, as opposed to the car giving an answer.
    /// Only this is worth connecting again for.
    pub fn lost_link(&self) -> bool {
        matches!(self, Error::Link(_) | Error::Silent)
    }
}

/// The first refusal code that is the server's own and not a display's.
const SERVER_REASONS: u8 = 0x80;

/// The refusal code the server gives a push its host cancelled.
pub(super) const REASON_CANCELLED: u8 = 0x83;

/// What a server's refusal code means, in words.
///
/// Codes below `0x80` are the display's own answer relayed by the server;
/// the rest are the server speaking for itself.
pub fn reason(code: u8) -> &'static str {
    match code {
        0x01 => "the display was still waiting to start",
        0x02 => "the display was still taking it",
        0x03 => "the display never got part of it",
        0x04 => "the display had already finished",
        0x05 => "the image failed its checksum at the display",
        0x06 => "the display has nowhere to put it",
        0x07 => "the display gave up",
        0x80 => "the car had nowhere to put it",
        0x81 => "it was sent out of order",
        0x82 => "no display answered",
        REASON_CANCELLED => "it was cancelled",
        0x84 => "that address is the server itself",
        0x85 => "one display at a time",
        0x86 => "the editor stopped feeding it",
        _ => "no reason given",
    }
}

/// Where a push has got to, for the editor to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// Waiting for the server to admit the push has begun.
    Starting,
    /// Feeding it.
    Sending,
    /// It landed.
    Done,
}

/// One image on its way to the car, driven a step at a time so an editor can
/// keep drawing. Nothing here blocks.
pub struct Push {
    target: Target,
    image: Vec<u8>,
    sent: usize,
    /// What the server last said it had taken and had room for.
    staged: u32,
    free: u32,
    state: State,
    /// Whether the last batch of reports showed the car taking more.
    moved: bool,
    /// Attempts at the opening frame, which is re-sent until acknowledged: a
    /// server with no push under way discards the data that follows it.
    opens: u32,
    /// When the next attempt is due. Paced so that a reply has time to cross
    /// the link before the attempts run out.
    next_open_ms: u64,
    percent: u8,
    /// When the car last said it had taken more than before. A dropped write
    /// leaves this still, which is the only evidence of one, so a rewind is
    /// timed from it.
    moved_ms: u64,
    incoming: Vec<u8>,
    decoder: wire::Decoder,
    /// Bytes the car has said back, for telling a silent link from a
    /// misunderstood one.
    heard: usize,
    /// Times this has gone back to what the car said it had.
    rewinds: u32,
    /// When the car last said anything about this push.
    answered_ms: u64,
    /// Where the car said to carry on from, when it already held part of
    /// this image from a connection that dropped.
    resumed: Option<u32>,
    /// The fonts that go ahead of a scene, if it lists any.
    fonts: Option<Box<fonts::Fonts>>,
    /// When this image's own turn came, which every time above counts from.
    began_ms: Option<u64>,
}

/// Times the opening frame is offered before the car is taken to be absent.
const OPENS: u32 = 8;

/// How long to leave between those attempts: long enough for one to be
/// written, carried, answered and read back.
const OPEN_EVERY_MS: u64 = 400;

/// How long the car may take nothing new before what was written is assumed
/// lost. Generous, because a pause of a second is ordinary on the bus and a
/// short figure would resend image that had arrived.
const REWIND_AFTER_MS: u64 = 3_000;

/// Rewinds in a row, with the car taking nothing between them, before the
/// link is called hopeless.
const REWINDS: u32 = 8;

/// How long a push the car has admitted may hear nothing at all. The car
/// reports several times a second while it works, so a silence this long is
/// a link that has stopped carrying them. Leaving early costs little: the car
/// keeps the push for a minute and a new connection carries on with it.
const SILENT_AFTER_MS: u64 = 10_000;

impl Push {
    /// Prepare to send `image` to slot `slot` of `node`. The checksum is taken
    /// here because the server never holds the whole image.
    pub fn new(node: u8, kind: u8, slot: u8, image: Vec<u8>) -> Self {
        let crc = cogware_can::crc::crc32(&image);
        Self {
            target: Target {
                node,
                kind,
                slot,
                size: image.len() as u32,
                crc,
            },
            image,
            sent: 0,
            staged: 0,
            free: CHUNK as u32,
            state: State::Starting,
            moved: false,
            opens: 0,
            next_open_ms: 0,
            percent: 0,
            moved_ms: 0,
            incoming: Vec::new(),
            decoder: wire::Decoder::new(),
            heard: 0,
            rewinds: 0,
            answered_ms: 0,
            resumed: None,
            fonts: None,
            began_ms: None,
        }
    }

    /// Send `fonts` to the same display first, each only if the display does
    /// not already hold it. For a scene, which is built once its fonts are in.
    pub fn with_fonts(mut self, fonts: Vec<Font>) -> Self {
        if !fonts.is_empty() {
            self.fonts = Some(Box::new(fonts::Fonts::new(self.target.node, fonts)));
        }
        self
    }

    /// The same image to the same place, for a new connection after this
    /// one's link was lost. The car says how much of it it still holds.
    pub fn again(&self) -> Push {
        let Target {
            node, kind, slot, ..
        } = self.target;
        let mut push = Push::new(node, kind, slot, self.image.clone());
        push.fonts = self.fonts.as_ref().map(|fonts| Box::new(fonts.again()));
        push
    }

    /// Bytes the car has said it holds, fonts dealt with included.
    pub fn confirmed(&self) -> u32 {
        let fonts = self.fonts.as_ref().map_or(0, |fonts| fonts.progress().0);
        self.staged
            .saturating_add(fonts.min(u64::from(u32::MAX)) as u32)
    }

    /// The byte the transfer in hand carried on from, if the car already
    /// held the start of it.
    pub fn resumed(&self) -> Option<u32> {
        match self.fonts.as_ref().filter(|fonts| !fonts.finished()) {
            Some(fonts) => fonts.resumed(),
            None => self.resumed,
        }
    }

    /// Bytes the car has said back. Zero after a failed push means the link
    /// never carried anything in that direction.
    pub fn heard(&self) -> usize {
        self.heard + self.fonts.as_ref().map_or(0, |fonts| fonts.heard())
    }

    /// How far the display has confirmed, which trails what this has written
    /// by most of a transfer. Of the image and its fonts together.
    pub fn percent(&self) -> u8 {
        let Some(fonts) = self.fonts.as_ref() else {
            return self.percent;
        };
        let (done, total) = fonts.progress();
        let image = self.image.len() as u64;
        let done = done + image * u64::from(self.percent) / 100;
        (done * 100 / (total + image).max(1)).min(100) as u8
    }

    /// What has happened to the fonts since this was last asked, a line each.
    pub fn notes(&mut self) -> Vec<String> {
        self.fonts
            .as_mut()
            .map_or_else(Vec::new, |fonts| fonts.notes())
    }

    /// Do whatever can be done now. Call it often; it never blocks.
    pub fn step(&mut self, link: &mut dyn Transport, now_ms: u64) -> Result<State, Error> {
        if let Some(fonts) = self.fonts.as_mut().filter(|fonts| !fonts.finished()) {
            fonts.step(link, now_ms)?;
            return Ok(match fonts.heard() {
                0 => State::Starting,
                _ => State::Sending,
            });
        }
        let now_ms = now_ms - *self.began_ms.get_or_insert(now_ms);
        link.poll(&mut self.incoming)?;
        self.heard += self.incoming.len();
        for byte in std::mem::take(&mut self.incoming) {
            let Some((kind, len)) = self.decoder.push(byte) else {
                continue;
            };
            if kind != KIND_XFER_REPORT {
                continue;
            }
            let Some(report) = Report::decode(&self.decoder.payload()[..len]) else {
                continue;
            };
            if tracing() {
                eprintln!(
                    "    report phase {} filled {} size {} free {} pct {}",
                    report.phase, report.filled, report.target.size, report.free, report.percent
                );
            }
            self.answered_ms = now_ms;
            if let Some(state) = self.take(report)? {
                return Ok(state);
            }
        }
        if self.state == State::Sending && now_ms >= self.answered_ms + SILENT_AFTER_MS {
            return Err(Error::Silent);
        }
        if core::mem::take(&mut self.moved) {
            self.moved_ms = now_ms;
            // Counted consecutively, not cumulatively: a long image over a
            // lossy radio rewinds many times and still finishes.
            self.rewinds = 0;
        } else if self.sent as u32 > self.staged && now_ms >= self.moved_ms + REWIND_AFTER_MS {
            // The car is behind what this has written and has stopped
            // moving, so the difference was lost on the way.
            self.sent = self.staged as usize;
            self.moved_ms = now_ms;
            self.rewinds += 1;
            if self.rewinds > REWINDS {
                return Err(Error::Silent);
            }
        }
        if self.state == State::Starting {
            self.open(link, now_ms)?;
        }
        self.feed(link)?;
        Ok(self.state)
    }

    /// Act on one report from the server.
    fn take(&mut self, report: Report) -> Result<Option<State>, Error> {
        // Whether the report is about this image. The car keeps a result it
        // could not deliver, and the one it holds may be an earlier push's.
        let mine = (report.target.kind, report.target.slot, report.target.size)
            == (self.target.kind, self.target.slot, self.target.size);
        if report.phase == PHASE_DONE {
            if !mine {
                return Ok(None);
            }
            self.percent = 100;
            self.state = State::Done;
            return Ok(Some(State::Done));
        }
        // A display's own answer names the image it was about. The server's
        // refusals do not: it turns an image away before recording it.
        if report.finished() && (mine || report.reason >= SERVER_REASONS) {
            return Err(Error::Refused(report.reason));
        }
        // A report about somebody else's push, or about one from before this
        // editor connected, says nothing about this image.
        if !mine {
            return Ok(None);
        }
        if report.filled != self.staged {
            self.staged = report.filled;
            self.moved = true;
        }
        // The car holds more than this has written: it kept the push from a
        // connection that dropped, and what it has need not be sent again.
        if (self.sent as u32) < self.staged && self.staged <= self.target.size {
            self.sent = self.staged as usize;
            self.resumed = Some(self.staged);
        }
        self.free = report.free;
        self.percent = report.percent;
        self.state = State::Sending;
        Ok(None)
    }

    /// Offer the frame that starts the push, until it is acknowledged.
    fn open(&mut self, link: &mut dyn Transport, now_ms: u64) -> Result<(), Error> {
        if now_ms < self.next_open_ms {
            return Ok(());
        }
        if self.opens >= OPENS {
            return Err(Error::Silent);
        }
        self.opens += 1;
        self.next_open_ms = now_ms + OPEN_EVERY_MS;
        let mut frame = [0u8; wire::MAX_FRAME];
        let payload = self.target.encode();
        let n = wire::encode(KIND_XFER_BEGIN, &payload, &mut frame)
            .ok_or_else(|| Error::Link("the opening frame would not encode".into()))?;
        // A link too busy to take it is asked again on the next attempt, and
        // that attempt must not be spent: the car has not been asked yet.
        if !link.send(&frame[..n])? {
            self.opens -= 1;
            self.next_open_ms = now_ms;
        }
        Ok(())
    }

    /// Send as much image as the server has said it has room for.
    fn feed(&mut self, link: &mut dyn Transport) -> Result<(), Error> {
        let mut frame = [0u8; wire::MAX_FRAME];
        let mut payload = Vec::with_capacity(MAX_PAYLOAD);
        while self.sent < self.image.len() {
            // Saturating, because an interrupted transfer leaves its staging
            // on the server and the first report can count more than this
            // push has sent.
            let outstanding = (self.sent as u32).saturating_sub(self.staged);
            if outstanding + CHUNK as u32 > self.free {
                if tracing() {
                    eprintln!(
                        "    held: sent {} staged {} outstanding {outstanding} free {}",
                        self.sent, self.staged, self.free
                    );
                }
                return Ok(());
            }
            let end = (self.sent + CHUNK).min(self.image.len());
            payload.clear();
            payload.extend_from_slice(&(self.sent as u32).to_le_bytes());
            payload.extend_from_slice(&self.image[self.sent..end]);
            let n = wire::encode(KIND_XFER_DATA, &payload, &mut frame)
                .ok_or_else(|| Error::Link("a data frame would not encode".into()))?;
            // Counted only once the link has taken it, or a refused frame
            // would leave a hole the car waits on.
            if !link.send(&frame[..n])? {
                return Ok(());
            }
            self.sent = end;
        }
        Ok(())
    }

    /// Ask the server to abandon the push. `Ok(false)` means the link was full
    /// and the request must be offered again.
    pub fn cancel(&mut self, link: &mut dyn Transport) -> Result<bool, Error> {
        let mut frame = [0u8; wire::MAX_FRAME];
        let n = wire::encode(KIND_XFER_ABORT, &[], &mut frame)
            .ok_or_else(|| Error::Link("the cancel frame would not encode".into()))?;
        link.send(&frame[..n])
    }
}

#[cfg(test)]
mod network_tests;
#[cfg(test)]
mod pacing_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod tests_support;
