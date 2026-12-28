// SPDX-License-Identifier: GPL-3.0-only
//! A rig: every display on one bus, and the scene each shows in each mode.
//!
//! Every display names a scene for every mode, and a mode with no scene is an
//! error rather than a fallback. Scene paths are opaque strings the host reads,
//! and the value broadcast for a mode is its index in `modes`.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use cogware_can::bus::BusState;

use crate::asset::Scene;
use crate::gpio::{PinError, Pins};
use crate::menu::Menu;
use crate::render::Transition;
use crate::scene::bind::node_address;
use crate::scene::{BuildError, ParseError, Value};

/// How long a named transition runs when the rig gives no `transition_ms`.
const DEFAULT_TRANSITION_MS: u32 = 250;

/// Why a rig file could not be used.
#[derive(Clone, Debug, PartialEq)]
pub enum RigError {
    /// The text was not a well-formed document.
    Parse(ParseError),
    /// A required field was absent.
    Missing {
        /// Name of the absent field.
        field: &'static str,
    },
    /// `transition` named something that is not a transition.
    BadTransition(String),
    /// A field had the wrong type or an unusable value.
    BadField {
        /// Name of the field that was unusable.
        field: &'static str,
    },
    /// `modes` was empty. A rig with nothing to switch between is a scene.
    NoModes,
    /// `displays` was empty, which leaves nothing to show a scene on.
    NoDisplays,
    /// The same mode was listed twice.
    DuplicateMode(String),
    /// Two displays claimed one node address.
    DuplicateNode(u8),
    /// A display claimed an address the bus reserves.
    ReservedNode(u8),
    /// A display named no scene for one of the modes.
    NoSceneForMode {
        /// The display, by its `name`.
        display: String,
        /// The mode it has nothing for.
        mode: String,
    },
    /// A display named a scene for a mode `modes` does not list.
    UnknownMode {
        /// The display, by its `name`.
        display: String,
        /// The mode that is not in the list.
        mode: String,
    },
    /// Two menus claimed one name.
    DuplicateMenu(String),
    /// A menu's `from` named somewhere its rows cannot come from.
    UnknownMenuSource(String),
    /// A display's `gpio` count or `pins` list could not be used.
    BadPins {
        /// The display, by its `name`.
        display: String,
        /// What was wrong with them.
        why: PinError,
    },
    /// A menu, or an item in one, was unusable.
    BadMenu {
        /// The menu, by its `name`.
        menu: String,
        /// What was wrong with it.
        field: &'static str,
    },
    /// A scene says it is for a different node than the rig placed it on.
    NodeMismatch {
        /// The scene, by the path the rig gave for it.
        path: String,
        /// What the rig says.
        rig: u8,
        /// What the scene says.
        scene: u8,
    },
}

/// One screen on the bus.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// What a person calls it: "cluster", "left gauge".
    pub name: String,
    /// Its CAN node address. Never `0x00` or `0xFF`.
    pub node: u8,
    /// The scene it shows in each mode, indexed like [`Rig::modes`].
    pub scenes: Vec<String>,
    /// Its spare pins, and what each is wired to. Here rather than on a scene
    /// because a wire does not change when the drive mode does.
    pub pins: Pins,
}

/// Every display on the bus and the scene each shows in each mode.
///
/// Not `Eq`: a menu item's value is an `f32`.
#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    /// The mode names, in bus order: the value broadcast for a mode is its
    /// index here.
    pub modes: Vec<String>,
    /// The displays, in file order.
    pub displays: Vec<Display>,
    /// How a mode change moves from one scene to the next.
    pub transition: Transition,
    /// How long that takes, in milliseconds. Zero is a cut.
    pub transition_ms: u32,
    /// The menus, in file order; a scene's `menu` widget names one. Here rather
    /// than in a scene so that a setting survives a mode change.
    pub menus: Vec<Menu>,
}

impl Rig {
    /// The display at `node`, if the rig has one there.
    #[must_use]
    pub fn display(&self, node: u8) -> Option<&Display> {
        self.displays.iter().find(|d| d.node == node)
    }

    /// The menu called `name`, if the rig has one.
    #[must_use]
    pub fn menu(&self, name: &str) -> Option<&Menu> {
        self.menus.iter().find(|m| m.name == name)
    }

    /// The menu called `name`, to press a button into.
    pub fn menu_mut(&mut self, name: &str) -> Option<&mut Menu> {
        self.menus.iter_mut().find(|m| m.name == name)
    }

    /// The scene the display at `node` shows in mode `mode`.
    #[must_use]
    pub fn scene_path(&self, node: u8, mode: usize) -> Option<&str> {
        self.display(node)?.scenes.get(mode).map(String::as_str)
    }

    /// The mode a value off the bus names, or `None` for one past the list. Not
    /// clamped: a display told a mode it does not have should keep showing the
    /// one it has.
    #[must_use]
    pub fn mode_index(&self, bus_value: u8) -> Option<usize> {
        let i = usize::from(bus_value);
        (i < self.modes.len()).then_some(i)
    }

    /// The index of the mode called `name`.
    #[must_use]
    pub fn mode_named(&self, name: &str) -> Option<usize> {
        self.modes.iter().position(|m| m == name)
    }

    /// The mode the master is telling the bus to be in, or `None` for one this
    /// rig does not have.
    #[must_use]
    pub fn mode_for(&self, state: &BusState) -> Option<usize> {
        self.mode_index(state.mode)
    }

    /// The scene path the display at `node` should be showing given the bus, or
    /// `None` if the bus names a mode this rig cannot show.
    #[must_use]
    pub fn scene_for(&self, node: u8, state: &BusState) -> Option<&str> {
        self.scene_path(node, self.mode_for(state)?)
    }

    /// Whether `scene`, loaded from the path the rig gave for `node`, agrees
    /// about which node it is for. A scene that does not say is taken at the
    /// rig's word.
    pub fn check(&self, node: u8, mode: usize, scene: &Scene) -> Result<(), RigError> {
        match scene.node {
            Some(n) if n != node => Err(RigError::NodeMismatch {
                path: self.scene_path(node, mode).unwrap_or("").to_string(),
                rig: node,
                scene: n,
            }),
            _ => Ok(()),
        }
    }
}

/// Read a rig from its text.
pub fn parse(text: &str) -> Result<Rig, RigError> {
    let doc = crate::scene::parse(text).map_err(RigError::Parse)?;

    let modes = string_list(&doc, "modes")?;
    if modes.is_empty() {
        return Err(RigError::NoModes);
    }
    for (i, m) in modes.iter().enumerate() {
        if modes[..i].contains(m) {
            return Err(RigError::DuplicateMode(m.clone()));
        }
    }

    let entries = doc
        .get("displays")
        .ok_or(RigError::Missing { field: "displays" })?
        .as_array()
        .ok_or(RigError::BadField { field: "displays" })?;
    if entries.is_empty() {
        return Err(RigError::NoDisplays);
    }

    let mut displays: Vec<Display> = Vec::with_capacity(entries.len());
    for entry in entries {
        let d = display(entry, &modes)?;
        if displays.iter().any(|x| x.node == d.node) {
            return Err(RigError::DuplicateNode(d.node));
        }
        displays.push(d);
    }

    let mut menus: Vec<Menu> = Vec::new();
    if let Some(entries) = doc.get("menus") {
        let entries = entries
            .as_array()
            .ok_or(RigError::BadField { field: "menus" })?;
        for entry in entries {
            let m = menus::menu(entry)?;
            if menus.iter().any(|x| x.name == m.name) {
                return Err(RigError::DuplicateMenu(m.name.clone()));
            }
            menus.push(m);
        }
    }

    let transition = match present(&doc, "transition") {
        Some(v) => {
            let name = v.as_str().ok_or(RigError::BadField {
                field: "transition",
            })?;
            Transition::parse(name).ok_or_else(|| RigError::BadTransition(name.to_string()))?
        }
        None => Transition::Cut,
    };
    // A cut takes no time, so a rig that names no transition changes mode at
    // once.
    let transition_ms = match present(&doc, "transition_ms") {
        Some(v) => v
            .as_i64()
            .and_then(|ms| u32::try_from(ms).ok())
            .ok_or(RigError::BadField {
                field: "transition_ms",
            })?,
        None => {
            if transition == Transition::Cut {
                0
            } else {
                DEFAULT_TRANSITION_MS
            }
        }
    };

    Ok(Rig {
        modes,
        displays,
        transition,
        transition_ms,
        menus,
    })
}

/// Read one `displays` entry against the mode list.
fn display(val: &Value, modes: &[String]) -> Result<Display, RigError> {
    let name = val
        .get("name")
        .ok_or(RigError::Missing { field: "name" })?
        .as_str()
        .ok_or(RigError::BadField { field: "name" })?
        .to_string();

    let node = val
        .get("node")
        .ok_or(RigError::Missing { field: "node" })
        .and_then(|v| {
            node_address(v).map_err(|e| match e {
                BuildError::ReservedNode(n) => RigError::ReservedNode(n),
                _ => RigError::BadField { field: "node" },
            })
        })?;

    let Value::Object(fields) = val
        .get("scenes")
        .ok_or(RigError::Missing { field: "scenes" })?
    else {
        return Err(RigError::BadField { field: "scenes" });
    };

    // One slot per mode, filled by name, so the file can list them in any
    // order and a missing one is found by the hole it leaves.
    let mut scenes: Vec<Option<String>> = alloc::vec![None; modes.len()];
    for (mode, path) in fields {
        let i = modes
            .iter()
            .position(|m| m == mode)
            .ok_or_else(|| RigError::UnknownMode {
                display: name.clone(),
                mode: mode.clone(),
            })?;
        let path = path
            .as_str()
            .ok_or(RigError::BadField { field: "scenes" })?;
        // Two scenes for one mode is a file contradicting itself, and taking
        // the last would make the answer depend on the order of the keys.
        if scenes[i].replace(path.to_string()).is_some() {
            return Err(RigError::BadField { field: "scenes" });
        }
    }
    let scenes = scenes
        .into_iter()
        .zip(modes)
        .map(|(s, mode)| {
            s.ok_or_else(|| RigError::NoSceneForMode {
                display: name.clone(),
                mode: mode.clone(),
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    let pins = crate::gpio::pins(val).map_err(|why| RigError::BadPins {
        display: name.clone(),
        why,
    })?;

    Ok(Display {
        name,
        node,
        scenes,
        pins,
    })
}

/// The value of an optional `field`, with an explicit `null` read as absent.
fn present<'a>(val: &'a Value, field: &str) -> Option<&'a Value> {
    val.get(field).filter(|v| !matches!(v, Value::Null))
}

/// Read a required array of strings.
fn string_list(doc: &Value, field: &'static str) -> Result<Vec<String>, RigError> {
    let arr = doc
        .get(field)
        .ok_or(RigError::Missing { field })?
        .as_array()
        .ok_or(RigError::BadField { field })?;
    arr.iter()
        .map(|v| {
            v.as_str()
                .map(ToString::to_string)
                .ok_or(RigError::BadField { field })
        })
        .collect()
}

mod menus;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod menu_tests;

#[cfg(test)]
mod transition_tests;

#[cfg(test)]
mod pin_tests;
