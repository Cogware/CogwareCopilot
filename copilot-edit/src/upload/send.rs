// SPDX-License-Identifier: GPL-3.0-only
//! Single frames for the master that are no part of a push: a set of
//! readings, and the network it should join.

use cogware_can::wire;

use super::{Error, Transport};

/// The kind that carries gauge readings to the master, matching its `host.rs`.
pub const KIND_GAUGE: u8 = 0x01;

/// Bytes one reading takes: a two-byte id then a four-byte value.
pub(super) const GAUGE_ENTRY: usize = 6;

/// Send a set of `(gauge id, raw value)` readings to the master. A set the
/// link has no room for is dropped, since the next one is newer.
pub fn feed_readings(link: &mut dyn Transport, readings: &[(u16, i32)]) -> Result<(), Error> {
    let mut payload = Vec::with_capacity(readings.len() * GAUGE_ENTRY);
    for (id, value) in readings {
        payload.extend_from_slice(&id.to_le_bytes());
        payload.extend_from_slice(&value.to_le_bytes());
    }
    if payload.is_empty() {
        return Ok(());
    }
    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(KIND_GAUGE, &payload, &mut frame)
        .ok_or_else(|| Error::Link("the readings would not encode".into()))?;
    // A full link drops the set rather than queueing it: the next is along in
    // a tenth of a second and is newer, so a backlog would only show the car
    // where it used to be.
    link.send(&frame[..n])?;
    Ok(())
}

/// The kind that carries a network to the master.
pub const KIND_NETWORK: u8 = wire::KIND_NETWORK;

/// Longest network name the master will take, in bytes.
pub const SSID_MAX: usize = wire::SSID_MAX;
/// Longest passphrase the master will take, in bytes.
pub const PASS_MAX: usize = wire::PASSPHRASE_MAX;

/// Tell the master which network to join. It joins as soon as the radio
/// allows and keeps the network in its flash for every start after.
pub fn set_network(link: &mut dyn Transport, ssid: &str, password: &str) -> Result<(), Error> {
    // Checked here as well as on the board, which ignores a bad frame
    // without saying which field was wrong.
    if ssid.is_empty() || ssid.len() > SSID_MAX {
        return Err(Error::Link(format!("a name is 1 to {SSID_MAX} bytes")));
    }
    if password.len() > PASS_MAX {
        return Err(Error::Link(format!(
            "a passphrase is at most {PASS_MAX} bytes"
        )));
    }
    let mut payload = [0u8; SSID_MAX + 1 + PASS_MAX];
    // The zero separates the two, so neither may contain one.
    let len = wire::encode_network(ssid, password, &mut payload)
        .ok_or_else(|| Error::Link("neither may contain a zero".into()))?;
    let payload = &payload[..len];

    let mut frame = [0u8; wire::MAX_FRAME];
    let n = wire::encode(KIND_NETWORK, payload, &mut frame)
        .ok_or_else(|| Error::Link("the network frame would not encode".into()))?;
    if !link.send(&frame[..n])? {
        return Err(Error::Link(
            "The connection is busy. Wi-Fi settings were not sent; please try again.".into(),
        ));
    }
    Ok(())
}
