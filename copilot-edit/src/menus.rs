// SPDX-License-Identifier: GPL-3.0-only
//! The rig's menus as the editor holds them while they are being changed.
//!
//! A draft is read from the rig file's own text, not from the parsed menu:
//! only the text says whether a row is the bus spec's or the rig's, and a
//! menu that asks for every setting says so in one word.

use copilot::scene::{Step, Value};

use crate::App;
use crate::pins::quoted;

/// What a row is, which decides the fields it has.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    /// One of the bus spec's settings, kept on the display with the rest.
    Setting,
    /// A number of the rig's own.
    Number,
    /// One of a list.
    Choice,
    /// Asks for a drive mode.
    Mode,
    /// Puts every setting back to its default.
    Reset,
    /// A press the display's firmware gives its own meaning to.
    Action,
}

impl Kind {
    pub(crate) const ALL: [Kind; 6] = [
        Kind::Setting,
        Kind::Number,
        Kind::Choice,
        Kind::Mode,
        Kind::Reset,
        Kind::Action,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Kind::Setting => "Display setting",
            Kind::Number => "Number",
            Kind::Choice => "Choice",
            Kind::Mode => "Drive mode",
            Kind::Reset => "Reset settings",
            Kind::Action => "Action",
        }
    }
}

/// One row being edited. Every field is kept whatever the kind, so changing
/// the kind and changing it back loses nothing typed.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct ItemDraft {
    pub kind: Kind,
    /// The name a host reads the row by. A setting's is its key.
    pub name: String,
    pub label: String,
    /// The setting's key, for [`Kind::Setting`].
    pub setting: String,
    /// The mode asked for, for [`Kind::Mode`].
    pub mode: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    /// Zero leaves a setting's step to the spec.
    pub step: f64,
    pub unit: String,
    /// A choice's options, one a line.
    pub options: String,
}

impl ItemDraft {
    /// A new row of `kind`, filled in far enough to save.
    pub(crate) fn fresh(kind: Kind, modes: &[String]) -> Self {
        Self {
            kind,
            name: "new item".into(),
            // A setting's label is the spec's unless one is typed.
            label: if kind == Kind::Setting {
                String::new()
            } else {
                "New item".into()
            },
            setting: "brightness".into(),
            mode: modes.first().cloned().unwrap_or_default(),
            value: 0.0,
            min: 0.0,
            max: 100.0,
            step: if kind == Kind::Setting { 0.0 } else { 1.0 },
            unit: String::new(),
            options: "off\non".into(),
        }
    }

    /// Read one entry of a menu's `items`.
    fn of(val: &Value, modes: &[String]) -> Self {
        let text = |key: &str| val.get(key).and_then(Value::as_str).map(String::from);
        let number = |key: &str| val.get(key).and_then(Value::as_f64);
        let name = text("name").unwrap_or_default();
        let mode = name.strip_prefix(copilot::menu::MODE).map(String::from);
        let kind = if val.get("setting").is_some() {
            Kind::Setting
        } else if val.get("options").is_some() {
            Kind::Choice
        } else if val.get("max").is_some() {
            Kind::Number
        } else if mode.as_ref().is_some_and(|m| modes.contains(m)) {
            Kind::Mode
        } else if name == copilot::menu::RESET {
            Kind::Reset
        } else {
            Kind::Action
        };
        let options = val.get("options").and_then(Value::as_array).map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        });
        let fresh = Self::fresh(kind, modes);
        Self {
            kind,
            label: text("label").unwrap_or_else(|| match kind {
                Kind::Setting => String::new(),
                _ => name.clone(),
            }),
            setting: text("setting").unwrap_or(fresh.setting),
            mode: mode.unwrap_or(fresh.mode),
            value: number("value").unwrap_or(0.0),
            min: number("min").unwrap_or(0.0),
            max: number("max").unwrap_or(100.0),
            step: number("step").unwrap_or(fresh.step),
            unit: text("unit").unwrap_or_default(),
            options: options.unwrap_or(fresh.options),
            name,
        }
    }

    /// The options, as the list the file holds.
    pub(crate) fn option_list(&self) -> Vec<&str> {
        self.options
            .lines()
            .map(str::trim)
            .filter(|o| !o.is_empty())
            .collect()
    }

    /// This row as an entry of a rig's `items`.
    fn to_rig(&self) -> String {
        let label = match self.label.trim() {
            "" => String::new(),
            label => format!(", \"label\": {}", quoted(label)),
        };
        let named = |name: &str| format!("{{ \"name\": {}{label}", quoted(name));
        match self.kind {
            Kind::Setting => {
                let step = if self.step > 0.0 {
                    format!(", \"step\": {}", self.step)
                } else {
                    String::new()
                };
                format!("{{ \"setting\": {}{label}{step} }}", quoted(&self.setting))
            }
            Kind::Number => {
                let unit = match self.unit.trim() {
                    "" => String::new(),
                    unit => format!(", \"unit\": {}", quoted(unit)),
                };
                format!(
                    "{}, \"value\": {}, \"min\": {}, \"max\": {}, \"step\": {}{unit} }}",
                    named(self.name.trim()),
                    self.value,
                    self.min,
                    self.max,
                    self.step
                )
            }
            Kind::Choice => {
                let options: Vec<String> = self.option_list().into_iter().map(quoted).collect();
                format!(
                    "{}, \"options\": [{}], \"value\": {} }}",
                    named(self.name.trim()),
                    options.join(", "),
                    self.value.max(0.0) as u32
                )
            }
            Kind::Mode => format!(
                "{} }}",
                named(&format!("{}{}", copilot::menu::MODE, self.mode))
            ),
            Kind::Reset => format!("{} }}", named(copilot::menu::RESET)),
            Kind::Action => format!("{} }}", named(self.name.trim())),
        }
    }
}

/// One menu being edited.
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct MenuDraft {
    pub name: String,
    pub title: String,
    /// Whether the menu is every setting the bus spec has, in its order,
    /// with no rows of its own.
    pub every_setting: bool,
    pub items: Vec<ItemDraft>,
}

impl MenuDraft {
    /// A new menu with one row, named apart from those in `taken`.
    pub(crate) fn fresh(taken: &[String], modes: &[String]) -> Self {
        let name = (1..)
            .map(|n| format!("menu {n}"))
            .find(|name| !taken.contains(name))
            .unwrap_or_default();
        Self {
            title: name.to_uppercase(),
            name,
            every_setting: false,
            items: vec![ItemDraft::fresh(Kind::Setting, modes)],
        }
    }

    /// Read menu `index` out of a rig's text.
    pub(crate) fn of(rig_text: &str, index: usize, modes: &[String]) -> Option<Self> {
        let doc = copilot::scene::parse(rig_text).ok()?;
        let val = doc.get("menus")?.as_array()?.get(index)?;
        let name = val.get("name")?.as_str()?.to_string();
        let items = val.get("items").and_then(Value::as_array).unwrap_or(&[]);
        Some(Self {
            title: val
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or(&name)
                .to_string(),
            name,
            every_setting: val.get("from").is_some(),
            items: items.iter().map(|v| ItemDraft::of(v, modes)).collect(),
        })
    }

    /// The menu's `items`, as the rig holds them.
    fn items_to_rig(&self) -> String {
        let rows: Vec<String> = self
            .items
            .iter()
            .map(|item| format!("        {}", item.to_rig()))
            .collect();
        format!("[\n{},\n      ]", rows.join(",\n"))
    }

    /// The whole menu as an entry of a rig's `menus`.
    pub(crate) fn to_rig(&self) -> String {
        let head = format!(
            "{{ \"name\": {}, \"title\": {}",
            quoted(self.name.trim()),
            quoted(self.title.trim())
        );
        if self.every_setting {
            format!("{head}, \"from\": \"config\" }}")
        } else {
            format!("{head},\n      \"items\": {} }}", self.items_to_rig())
        }
    }

    /// What stops this draft being saved, if anything does.
    pub(crate) fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("The menu needs a name: a scene's menu widget finds it by one.".into());
        }
        if self.every_setting {
            return None;
        }
        if self.items.is_empty() {
            return Some("A menu needs at least one row.".into());
        }
        for (i, item) in self.items.iter().enumerate() {
            let row = i + 1;
            let named = matches!(item.kind, Kind::Number | Kind::Choice | Kind::Action);
            if named && item.name.trim().is_empty() {
                return Some(format!("Row {row} needs a name."));
            }
            match item.kind {
                Kind::Number if item.max <= item.min => {
                    return Some(format!("Row {row}: the maximum must be above the minimum."));
                }
                Kind::Number if item.step <= 0.0 => {
                    return Some(format!("Row {row}: the step must be above zero."));
                }
                Kind::Choice if item.option_list().is_empty() => {
                    return Some(format!("Row {row} needs at least one option."));
                }
                Kind::Mode if item.mode.is_empty() => {
                    return Some(format!("Row {row} needs a mode."));
                }
                _ => {}
            }
        }
        None
    }

    /// This draft as the menu a display would show, for the preview. `None`
    /// while the draft is one the rig would refuse.
    pub(crate) fn built(&self, modes: &[String]) -> Option<copilot::menu::Menu> {
        let modes: Vec<String> = modes.iter().map(|m| quoted(m)).collect();
        let scenes: Vec<String> = modes.iter().map(|m| format!("{m}: \"x.scene\"")).collect();
        let rig = format!(
            "{{ \"modes\": [{}], \"displays\": [{{ \"name\": \"d\", \"node\": \"0x01\", \
             \"scenes\": {{ {} }} }}], \"menus\": [{}] }}",
            modes.join(", "),
            scenes.join(", "),
            self.to_rig()
        );
        copilot::rig::parse(&rig).ok()?.menus.into_iter().next()
    }
}

impl App {
    /// Write `draft` to the rig as menu `index`, or as a new menu at the end.
    pub(crate) fn save_menu(
        &mut self,
        index: Option<usize>,
        draft: &MenuDraft,
    ) -> Result<(), String> {
        if let Some(problem) = draft.problem() {
            return Err(problem);
        }
        let mut text = self.rig_text()?;
        match index {
            // Key by key, so a comment beside the menu stays where it was.
            Some(i) => {
                let at = [Step::Key("menus"), Step::Index(i)];
                let put = |text: &str, key: &str, value: &str| {
                    copilot::scene::set(text, &at, key, value)
                        .ok_or_else(|| format!("could not write the menu's {key}"))
                };
                let drop = |text: String, key: &str| {
                    copilot::scene::unset(&text, &at, key).unwrap_or(text)
                };
                text = put(&text, "name", &quoted(draft.name.trim()))?;
                text = put(&text, "title", &quoted(draft.title.trim()))?;
                text = if draft.every_setting {
                    put(&drop(text, "items"), "from", "\"config\"")?
                } else {
                    put(&drop(text, "from"), "items", &draft.items_to_rig())?
                };
            }
            None => {
                let body = draft.to_rig();
                text = match copilot::scene::append(&text, &[Step::Key("menus")], &body) {
                    Some(text) => text,
                    // The rig has no `menus` key yet.
                    None => {
                        copilot::scene::set(&text, &[], "menus", &format!("[\n    {body},\n  ]"))
                            .ok_or("could not start the rig's menu list")?
                    }
                };
            }
        }
        self.commit_rig_menus(text)?;
        self.status = format!("Menu “{}” saved to the rig", draft.name.trim());
        Ok(())
    }

    /// Take menu `index` out of the rig.
    pub(crate) fn delete_menu(&mut self, index: usize) -> Result<(), String> {
        let text =
            copilot::scene::remove(&self.rig_text()?, &[Step::Key("menus"), Step::Index(index)])
                .ok_or("could not take that menu off the rig")?;
        self.commit_rig_menus(text)?;
        self.status = "Menu removed from the rig".into();
        Ok(())
    }

    /// Write `text` as the rig, refusing it with the file untouched if it no
    /// longer parses.
    fn commit_rig_menus(&mut self, text: String) -> Result<(), String> {
        let rig =
            copilot::rig::parse(&text).map_err(|e| format!("that would break the rig: {e:?}"))?;
        let session = self.rig.as_mut().ok_or("no rig is open")?;
        std::fs::write(&session.path, &text)
            .map_err(|e| format!("cannot write {}: {e}", session.path.display()))?;
        session.text = text;
        session.rig = rig;
        Ok(())
    }
}

pub(crate) mod phone;
#[cfg(test)]
mod tests;
