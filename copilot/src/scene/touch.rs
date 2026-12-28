// SPDX-License-Identifier: GPL-3.0-only
//! What a widget does when it is touched.
//!
//! A scene says `"touch": { "action": "page", "to": "gps" }` beside a widget's
//! geometry, and the widget becomes something a finger can press. The
//! [`Hotspot`]s live on the [`Scene`], not on the tree, as
//! [`Binding`](crate::scene::Binding)s do: the tree is what gets drawn. Turning a
//! page is entirely inside the scene, so [`Scene::touch`](crate::asset::Scene::touch) does it; everything
//! else names something the host owns and comes back as an [`Event`].

use alloc::string::{String, ToString};

use crate::Point;
use crate::asset::Scene;
use crate::font::Font;
use crate::input::Gesture;
use crate::menu::rows::{Part, Rows};
use crate::menu::{Button, Menu};
use crate::widget::{Kind, NodeId, Tree, hit_test};

use super::build::BuildError;
use super::value::Value;

/// Which page a [`Action::Page`] means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    /// The page whose widget carries this `name`. The form to prefer:
    /// inserting a page in front of another does not re-point it.
    Named(String),
    /// The page at this index.
    Index(u32),
    /// One page further along.
    Next,
    /// One page back.
    Prev,
}

/// What touching a widget asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Turn a pager.
    Page {
        /// Which pager, by the `name` its widget carries. `None` is the
        /// nearest one enclosing the widget that was touched, which is what a
        /// button sitting inside the page it turns almost always wants.
        pager: Option<String>,
        /// Where to turn it to.
        to: Page,
    },
    /// Press a button on one of the rig's menus, which the host does: the
    /// menus live on the rig so that a setting survives a mode change.
    Menu {
        /// The menu, by its `name` in the rig.
        menu: String,
        /// The button to press.
        button: Button,
    },
    /// Ask the bus for a drive mode, by the name the rig lists it under.
    /// See [`cogware_can::bus::BusView::request_mode`].
    Mode {
        /// The mode, by its name in the rig's `modes`.
        mode: String,
    },
    /// A name the host attaches its own meaning to: resetting a trip, arming
    /// a launch, sounding a horn.
    Emit {
        /// Whatever the host and the scene agreed it means.
        name: String,
    },
}

/// One widget a finger can press, and what it asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hotspot {
    /// The widget, whose rectangle is the area that answers.
    pub node: NodeId,
    /// What pressing it asks for.
    pub action: Action,
}

/// What a touch turned out to mean, once the scene has done its half.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// A pager turned. Already done; reported so the host can redraw.
    Paged {
        /// The pager that moved.
        pager: NodeId,
        /// The page it is now showing.
        page: u32,
        /// The page it was showing.
        from: u32,
    },
    /// A finger landed on a `menu` widget. The host hands it, and the menu
    /// the widget shows, to [`tap_menu`].
    MenuTap {
        /// The menu, by its `name` in the rig.
        menu: String,
        /// The widget showing it.
        node: NodeId,
        /// Where the finger landed.
        at: Point,
        /// Whether this is a finger resting there, not one that tapped.
        held: bool,
    },
    /// The host should press `button` on the rig's menu called `menu`.
    Menu {
        /// The menu, by its `name` in the rig.
        menu: String,
        /// The button to press.
        button: Button,
    },
    /// The host should ask the bus for the mode called `mode`.
    Mode {
        /// The mode, by its name in the rig's `modes`.
        mode: String,
    },
    /// The host should do whatever it decided this name means.
    Emit {
        /// The name the scene gave.
        name: String,
    },
}

/// The hotspot a point lands on, if any.
///
/// The nearest one at or above the topmost widget under `point`, so a label
/// inside a button still presses the button.
#[must_use]
pub fn hotspot_at<'a>(tree: &Tree, hotspots: &'a [Hotspot], point: Point) -> Option<&'a Hotspot> {
    let mut cursor = hit_test(tree, point);
    // Bounded by the node count: the walk is strictly towards the root, but a
    // corrupt tree must not hang the display.
    for _ in 0..=tree.len() {
        let id = cursor?;
        if let Some(h) = hotspots.iter().find(|h| h.node == id) {
            return Some(h);
        }
        cursor = tree.get(id)?.parent;
    }
    None
}

/// Feed a gesture in, and get back what the host has to do about it.
///
/// A tap fires the hotspot under it and a swipe turns the pager it started
/// over; `None` means nothing there answered.
pub fn dispatch(tree: &mut Tree, hotspots: &[Hotspot], gesture: Gesture) -> Option<Event> {
    // Lit from the moment the finger lands until the gesture ends, whichever
    // way it ends.
    match gesture {
        Gesture::Press(point) => {
            let under = hotspot_at(tree, hotspots, point).map(|h| h.node);
            tree.set_pressed(under);
        }
        // Still down, and still on what it landed on.
        Gesture::Hold(_) => {}
        _ => tree.set_pressed(None),
    }
    let event = respond(tree, hotspots, gesture);
    if matches!(event, Some(Event::Paged { .. })) {
        mark_current(tree, hotspots);
    }
    event
}

/// Light the tab of every page now on show: each widget whose touch turns a
/// pager to a named page, while that page is the one up.
pub fn mark_current(tree: &mut Tree, hotspots: &[Hotspot]) {
    let mut current = alloc::vec::Vec::new();
    for h in hotspots {
        let Action::Page {
            pager,
            to: Page::Named(name),
        } = &h.action
        else {
            continue;
        };
        let pager = match pager {
            Some(name) => tree.find(name),
            None => tree.enclosing_pager(h.node),
        };
        let shown = pager.and_then(|p| tree.get(p)).and_then(|n| n.kind.page());
        if shown.is_some() && shown == pager.and_then(|p| tree.page_named(p, name)) {
            current.push(h.node);
        }
    }
    tree.set_current(&current);
}

/// Act on a finger landing on a `menu` widget, as [`Event::MenuTap`] reports
/// one: the row under it is selected, a stepper moves its value and an action
/// fires. A finger that is `held` only steps: an action fires once, however
/// long it is leant on. Returns whether a row answered.
pub fn tap_menu(
    tree: &Tree,
    node: NodeId,
    at: Point,
    held: bool,
    menu: &mut Menu,
    font: &Font,
) -> bool {
    let (Some(rect), Some(widget)) = (tree.absolute_rect(node), tree.get(node)) else {
        return false;
    };
    let Kind::Menu {
        scale,
        row,
        steppers,
        ..
    } = widget.kind
    else {
        return false;
    };
    let rows = Rows::of(menu, rect, font, scale, row, steppers);
    match rows.hit(menu, at) {
        Some((_, Part::Label)) if held => false,
        Some((index, part)) => menu.tap(index, part),
        None => false,
    }
}

/// A finger on a `menu` widget, as the event the host resolves. A menu
/// answers for itself: which row was meant depends on the menu, which is the
/// host's.
fn on_menu(tree: &Tree, at: Point, held: bool) -> Option<Event> {
    let node = hit_test(tree, at)?;
    match &tree.get(node)?.kind {
        Kind::Menu { menu, .. } => Some(Event::MenuTap {
            menu: menu.clone(),
            node,
            at,
            held,
        }),
        _ => None,
    }
}

fn respond(tree: &mut Tree, hotspots: &[Hotspot], gesture: Gesture) -> Option<Event> {
    match gesture {
        // Only a menu's steppers repeat; a button leant on fires once, on
        // the way up, or not at all.
        Gesture::Hold(point) => on_menu(tree, point, true),
        Gesture::Tap(point) => {
            if let Some(event) = on_menu(tree, point, false) {
                return Some(event);
            }
            // Cloned out before the tree is touched: running the action needs
            // the tree mutably and the hotspot is borrowed from the list.
            let h = hotspot_at(tree, hotspots, point)?;
            let (node, action) = (h.node, h.action.clone());
            run(tree, node, &action)
        }
        Gesture::Swipe { from, dir, .. } => {
            let pager = tree.pager_at(from, dir.axis())?;
            let from = tree.get(pager)?.kind.page()?;
            let page = tree.step_page(pager, dir.advances())?;
            Some(Event::Paged { pager, page, from })
        }
        // A press has not committed to anything yet; a host that draws a
        // pressed state has `hotspot_at` for it.
        Gesture::Press(_) | Gesture::Release(_) => None,
    }
}

/// Carry out `action` as though the widget at `from` had been touched, for
/// a host driving one from a hard button rather than a finger.
pub fn run(tree: &mut Tree, from: NodeId, action: &Action) -> Option<Event> {
    match action {
        Action::Page { pager, to } => {
            let pager = match pager {
                Some(name) => tree.find(name)?,
                None => tree.enclosing_pager(from)?,
            };
            let was = tree.get(pager)?.kind.page()?;
            let page = match to {
                Page::Named(name) => tree
                    .page_named(pager, name)
                    .and_then(|p| tree.set_page(pager, p))?,
                Page::Index(i) => tree.set_page(pager, *i)?,
                Page::Next => tree.step_page(pager, true)?,
                Page::Prev => tree.step_page(pager, false)?,
            };
            Some(Event::Paged {
                pager,
                page,
                from: was,
            })
        }
        Action::Menu { menu, button } => Some(Event::Menu {
            menu: menu.clone(),
            button: *button,
        }),
        Action::Mode { mode } => Some(Event::Mode { mode: mode.clone() }),
        Action::Emit { name } => Some(Event::Emit { name: name.clone() }),
    }
}

impl Scene {
    /// The hotspot a point lands on, if any. See [`hotspot_at`].
    #[must_use]
    pub fn hotspot_at(&self, point: Point) -> Option<&Hotspot> {
        hotspot_at(&self.tree, &self.hotspots, point)
    }

    /// Feed a gesture in, and get back what the host has to do about it.
    /// See [`dispatch`].
    pub fn touch(&mut self, gesture: Gesture) -> Option<Event> {
        let event = dispatch(&mut self.tree, &self.hotspots, gesture);
        if let Some(event) = &event {
            super::slide::slide(&mut self.tree, &mut self.anims, event);
        }
        event
    }

    /// Carry out `action` as though the widget at `from` had been touched.
    /// See [`run`].
    pub fn run(&mut self, from: NodeId, action: &Action) -> Option<Event> {
        let event = run(&mut self.tree, from, action);
        mark_current(&mut self.tree, &self.hotspots);
        if let Some(event) = &event {
            super::slide::slide(&mut self.tree, &mut self.anims, event);
        }
        event
    }
}

/// The button a `"button"` field names.
fn button(name: &str) -> Option<Button> {
    Some(match name {
        "up" => Button::Up,
        "down" => Button::Down,
        "left" => Button::Left,
        "right" => Button::Right,
        // Both spellings, because the enum is spelt one way and half the
        // keyboards in the world are set up the other.
        "centre" | "center" => Button::Centre,
        _ => return None,
    })
}

/// The name a button is written by, for an editor writing one back out.
#[must_use]
pub fn button_name(b: Button) -> &'static str {
    match b {
        Button::Up => "up",
        Button::Down => "down",
        Button::Left => "left",
        Button::Right => "right",
        Button::Centre => "centre",
    }
}

/// Read a widget's `touch` block.
pub(super) fn hotspot(node: NodeId, spec: &Value) -> Result<Hotspot, BuildError> {
    Ok(Hotspot {
        node,
        action: action(spec)?,
    })
}

/// Read an `action` and whatever fields it needs, from the object holding it.
///
/// Takes the whole object rather than a widget because a [`crate::gpio`] pin
/// fires the same actions from the same field names.
pub fn action(spec: &Value) -> Result<Action, BuildError> {
    let name = spec
        .get("action")
        .and_then(Value::as_str)
        .ok_or(BuildError::Missing { field: "action" })?;

    let action = match name {
        "page" => {
            let pager = match spec.get("pager") {
                None | Some(Value::Null) => None,
                Some(v) => Some(
                    v.as_str()
                        .ok_or(BuildError::BadField { field: "pager" })?
                        .to_string(),
                ),
            };
            Action::Page {
                pager,
                to: page(spec)?,
            }
        }
        "menu" => Action::Menu {
            menu: spec
                .get("menu")
                .and_then(Value::as_str)
                .ok_or(BuildError::Missing { field: "menu" })?
                .to_string(),
            button: spec
                .get("button")
                .and_then(Value::as_str)
                .and_then(button)
                .ok_or(BuildError::BadField { field: "button" })?,
        },
        "mode" => Action::Mode {
            mode: spec
                .get("mode")
                .and_then(Value::as_str)
                .ok_or(BuildError::Missing { field: "mode" })?
                .to_string(),
        },
        "emit" => Action::Emit {
            name: spec
                .get("name")
                .and_then(Value::as_str)
                .ok_or(BuildError::Missing { field: "name" })?
                .to_string(),
        },
        other => return Err(BuildError::UnknownAction(other.to_string())),
    };
    Ok(action)
}

/// Read a `page` action's `to`: a name, an index, or a step, defaulting to
/// `next`.
fn page(spec: &Value) -> Result<Page, BuildError> {
    match spec.get("to") {
        None | Some(Value::Null) => Ok(Page::Next),
        Some(Value::Int(i)) => u32::try_from(*i)
            .map(Page::Index)
            .map_err(|_| BuildError::BadField { field: "to" }),
        Some(Value::Str(s)) => Ok(match s.as_str() {
            "next" => Page::Next,
            "prev" | "previous" => Page::Prev,
            name => Page::Named(name.to_string()),
        }),
        Some(_) => Err(BuildError::BadField { field: "to" }),
    }
}

#[cfg(test)]
mod feedback_tests;
#[cfg(test)]
mod tests;
