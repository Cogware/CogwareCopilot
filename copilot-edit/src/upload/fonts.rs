// SPDX-License-Identifier: GPL-3.0-only
//! The fonts a scene lists, sent to a display ahead of the scene.
//!
//! A display is first asked whether it already holds each atlas, byte for
//! byte, so a scene pushed twice costs its fonts once. The answer is how the
//! question ends: a display holding everything asked about ends the transfer
//! itself, and one that lets it finish wants the font.

use std::collections::VecDeque;

use cogware_can::xfer::font::{self, Ask};
use cogware_can::xfer::kind;

use super::{Error, Push, State, Transport};

/// The reason a display gives for ending a question: it holds what was asked
/// about. `xfer::Status::Aborted`, relayed by the server.
const HELD: u8 = 0x07;

/// The reason a display gives for refusing a kind of image outright, which
/// for a question means it does not keep fonts at all.
const NO_SUCH_KIND: u8 = 0x06;

/// One font atlas and the name its scene lists it under.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Font {
    /// The name in the scene's `fonts` list.
    pub name: String,
    /// The `.cpfn` file's bytes.
    pub atlas: Vec<u8>,
}

impl Font {
    fn ask(&self) -> Ask<'_> {
        Ask {
            size: self.atlas.len() as u32,
            crc: cogware_can::crc::crc32(&self.atlas),
            name: &self.name,
        }
    }

    /// Whether the bus can carry it: a display takes a name only so long.
    fn carried(&self) -> bool {
        !self.name.is_empty() && self.name.len() <= font::NAME_MAX && !self.atlas.is_empty()
    }
}

/// The `kind::FONT_ASK` image asking about every one of `fonts`.
pub(super) fn question(fonts: &[&Font]) -> Vec<u8> {
    let mut image = vec![0u8; fonts.iter().map(|f| 9 + f.name.len()).sum()];
    let mut at = 0;
    for f in fonts {
        // Sized for exactly these entries just above, and `carried` has
        // bounded every name, so each one fits.
        at = f.ask().encode(&mut image, at).unwrap_or(at);
    }
    image.truncate(at);
    image
}

/// The `kind::FONT` image carrying `f`.
pub(super) fn image(f: &Font) -> Vec<u8> {
    let mut image = vec![0u8; 1 + f.name.len()];
    let used = font::header(&f.name, &mut image).unwrap_or(0);
    image.truncate(used);
    image.extend_from_slice(&f.atlas);
    image
}

/// What is on the link now.
enum Doing {
    /// Asking about every font still waiting, in one question.
    AskingAll,
    /// Asking about the font at the head of the queue.
    Asking,
    /// Sending the font at the head of the queue.
    Sending,
}

/// A scene's fonts on their way to one display, a step at a time.
pub(super) struct Fonts {
    node: u8,
    waiting: VecDeque<Font>,
    doing: Option<(Doing, Box<Push>, u64)>,
    asked_all: bool,
    /// Numbers each transfer, so the server's report of one is not taken for
    /// the next when two questions are the same length.
    count: u8,
    /// Atlas bytes in every font this began with, and in those dealt with.
    total: u64,
    done: u64,
    heard: usize,
    notes: Vec<String>,
}

impl Fonts {
    /// Queue `fonts` for the display at `node`. One the bus cannot carry is
    /// left out and said so.
    pub fn new(node: u8, fonts: Vec<Font>) -> Fonts {
        let mut notes = Vec::new();
        let waiting: VecDeque<Font> = fonts
            .into_iter()
            .filter(|f| {
                if !f.carried() {
                    notes.push(format!("{}: not sent, the bus cannot carry it", f.name));
                }
                f.carried()
            })
            .collect();
        let total = waiting.iter().map(|f| f.atlas.len() as u64).sum();
        Fonts {
            node,
            waiting,
            doing: None,
            asked_all: false,
            count: 0,
            total,
            done: 0,
            heard: 0,
            notes,
        }
    }

    /// The fonts still to deal with, for a new connection after this one's
    /// link was lost, keeping count of what has already gone.
    pub fn again(&self) -> Fonts {
        Fonts {
            node: self.node,
            waiting: self.waiting.clone(),
            doing: None,
            asked_all: false,
            count: self.count,
            total: self.total,
            done: self.done,
            heard: 0,
            notes: Vec::new(),
        }
    }

    /// Whether every font has been dealt with.
    pub fn finished(&self) -> bool {
        self.waiting.is_empty() && self.doing.is_none()
    }

    /// Atlas bytes dealt with so far, the part of one in flight included,
    /// and the bytes there were to begin with.
    pub fn progress(&self) -> (u64, u64) {
        let flying = match (&self.doing, self.waiting.front()) {
            (Some((Doing::Sending, push, _)), Some(f)) => {
                f.atlas.len() as u64 * u64::from(push.percent()) / 100
            }
            _ => 0,
        };
        (self.done + flying, self.total)
    }

    /// Bytes the car has said back on this connection.
    pub fn heard(&self) -> usize {
        self.heard + self.doing.as_ref().map_or(0, |(_, push, _)| push.heard())
    }

    /// Where the transfer in flight carried on from, if the car already held
    /// the start of it.
    pub fn resumed(&self) -> Option<u32> {
        self.doing.as_ref().and_then(|(_, push, _)| push.resumed())
    }

    /// What has happened since this was last asked, a line each.
    pub fn notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    fn begin(&mut self, doing: Doing, kind: u8, image: Vec<u8>, now_ms: u64) {
        self.count = self.count.wrapping_add(1);
        let push = Push::new(self.node, kind, self.count, image);
        self.doing = Some((doing, Box::new(push), now_ms));
    }

    /// The font at the head of the queue has been dealt with.
    fn next(&mut self, said: &str, since_ms: u64) {
        if let Some(f) = self.waiting.pop_front() {
            self.done += f.atlas.len() as u64;
            self.notes.push(format!(
                "{}: {} bytes {said} ({:.1}s)",
                f.name,
                f.atlas.len(),
                since_ms as f32 / 1000.0
            ));
        }
    }

    /// Do whatever can be done now, without blocking. Call it until
    /// [`Fonts::finished`].
    pub fn step(&mut self, link: &mut dyn Transport, now_ms: u64) -> Result<(), Error> {
        if self.doing.is_none() {
            // Several are asked about at once first: a scene pushed a second
            // time is the common case, and then one question settles it.
            if !self.asked_all && self.waiting.len() > 1 {
                self.asked_all = true;
                let all: Vec<&Font> = self.waiting.iter().collect();
                let image = question(&all);
                self.begin(Doing::AskingAll, kind::FONT_ASK, image, now_ms);
            } else if let Some(f) = self.waiting.front() {
                let image = question(&[f]);
                self.begin(Doing::Asking, kind::FONT_ASK, image, now_ms);
            }
        }
        let Some((doing, push, began_ms)) = self.doing.as_mut() else {
            return Ok(());
        };
        // Each transfer counts its own time from nought, as a push does.
        let since_ms = now_ms.saturating_sub(*began_ms);
        let ended = match (push.step(link, since_ms), &*doing) {
            (Ok(State::Done), _) => Ok(()),
            (Ok(_), _) => return Ok(()),
            (Err(Error::Refused(HELD)), Doing::AskingAll | Doing::Asking) => Err(HELD),
            (Err(Error::Refused(NO_SUCH_KIND)), Doing::AskingAll | Doing::Asking) => {
                Err(NO_SUCH_KIND)
            }
            (Err(error), _) => {
                // The queue is left as it was, so a new connection takes up
                // the same font.
                self.heard += push.heard();
                self.doing = None;
                return Err(error);
            }
        };
        self.heard += push.heard();
        let doing = self.doing.take().map(|(doing, _, _)| doing);
        match (doing, ended) {
            (Some(Doing::AskingAll), Err(HELD)) => {
                self.notes.push(format!(
                    "{} fonts: already on the display",
                    self.waiting.len()
                ));
                self.done += self
                    .waiting
                    .drain(..)
                    .map(|f| f.atlas.len() as u64)
                    .sum::<u64>();
            }
            (Some(Doing::Asking), Err(HELD)) => self.next("already on the display", since_ms),
            (Some(Doing::AskingAll | Doing::Asking), Err(_)) => {
                self.notes.push(
                    "this display takes no fonts over the bus; its lettering stays as it is".into(),
                );
                self.waiting.clear();
            }
            // Wanted: some of them, so each is asked about in turn.
            (Some(Doing::AskingAll), Ok(())) => {}
            (Some(Doing::Asking), Ok(())) => {
                if let Some(f) = self.waiting.front() {
                    let image = image(f);
                    self.begin(Doing::Sending, kind::FONT, image, now_ms);
                }
            }
            (Some(Doing::Sending), _) => self.next("sent", since_ms),
            (None, _) => {}
        }
        Ok(())
    }
}

/// The fonts `scene` lists, read from beside it: `folder` is the scene
/// file's own. One that is missing or is not an atlas is left out and named
/// in the second list, as the display will draw it in its built-in face.
pub fn beside(scene: &str, folder: &std::path::Path) -> (Vec<Font>, Vec<String>) {
    let listed = copilot::scene::parse(scene)
        .ok()
        .and_then(|doc| copilot::scene::build_scene(&doc).ok())
        .map(|scene| scene.font_requests)
        .unwrap_or_default();
    let (mut fonts, mut missing) = (Vec::<Font>::new(), Vec::new());
    for name in listed {
        if fonts.iter().any(|f| font::same_name(&f.name, &name)) {
            continue;
        }
        match std::fs::read(folder.join(&name)) {
            Ok(atlas) if copilot::font::Font::parse(&atlas).is_ok() => {
                fonts.push(Font { name, atlas })
            }
            _ => missing.push(name),
        }
    }
    (fonts, missing)
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
