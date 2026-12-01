//! Wings: what addons show beside the notch, apart from their page
//! (docs/DECISIONS.md, "Wings"). The manifest declares them, the user places
//! them in slots, and the core decides which ones show.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::tree::ShellNode;

/// Slots on each side of the notch, slot 1 nearest to it.
pub const SLOTS: u8 = 3;
/// Most wings one manifest may declare.
pub const MAX_WINGS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
}

/// A side and the first slot a wing takes, written `left-1` to `right-3`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WingPlace {
    pub side: Side,
    pub slot: u8,
}

impl WingPlace {
    /// Whether a wing of `size` slots fits from here.
    pub fn fits(self, size: u8) -> bool {
        (1..=SLOTS).contains(&self.slot)
            && (1..=SLOTS).contains(&size)
            && self.slot + size - 1 <= SLOTS
    }

    fn covers(self, size: u8) -> std::ops::RangeInclusive<u8> {
        self.slot..=self.slot + size - 1
    }

    fn overlaps(self, size: u8, other: WingPlace, other_size: u8) -> bool {
        self.side == other.side
            && self.slot < other.slot + other_size
            && other.slot < self.slot + size
    }
}

impl fmt::Display for WingPlace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let side = match self.side {
            Side::Left => "left",
            Side::Right => "right",
        };
        write!(f, "{side}-{}", self.slot)
    }
}

impl std::str::FromStr for WingPlace {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        let (side, slot) = s.split_once('-').ok_or(())?;
        let side = match side {
            "left" => Side::Left,
            "right" => Side::Right,
            _ => return Err(()),
        };
        let slot = match slot {
            "1" => 1,
            "2" => 2,
            "3" => 3,
            _ => return Err(()),
        };
        Ok(WingPlace { side, slot })
    }
}

impl Serialize for WingPlace {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for WingPlace {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse()
            .map_err(|()| serde::de::Error::custom(format!("bad wing place {s:?}")))
    }
}

/// One `[[wings]]` entry of a manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WingDecl {
    pub id: String,
    /// Addon string key, shown on the Wings settings page.
    pub name: String,
    /// Slots taken, 1 to 3.
    pub size: u8,
    /// Shown only while in the tree, over the wings it covers.
    pub conditional: bool,
    /// Where the core puts it the first time it sees the addon installed.
    pub place: Option<WingPlace>,
}

/// Where the user put one wing. The list order is the Wings page order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placement {
    pub addon: String,
    pub wing: String,
    pub place: WingPlace,
}

/// A wing to draw, from the core to the shell.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShownWing {
    /// The addon: a click opens its page.
    pub id: String,
    pub wing: String,
    pub size: u8,
    pub children: Vec<ShellNode>,
}

/// What the shell draws on each side, from the notch outward.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ShownWings {
    pub left: Vec<ShownWing>,
    pub right: Vec<ShownWing>,
}

/// A wing the layout can use: its declaration and, if the addon runs and
/// has it in its tree, its nodes.
pub struct Available<'a> {
    pub decl: &'a WingDecl,
    pub nodes: Option<&'a Vec<ShellNode>>,
}

/// Whether `place` can take wing `decl` of `addon` without sharing a slot
/// of a non-conditional wing with another non-conditional one.
pub fn can_place(
    placements: &[Placement],
    decls: &dyn Fn(&str, &str) -> Option<WingDecl>,
    addon: &str,
    decl: &WingDecl,
    place: WingPlace,
) -> bool {
    place.fits(decl.size)
        && (decl.conditional
            || !placements.iter().any(|p| {
                (p.addon != addon || p.wing != decl.id)
                    && decls(&p.addon, &p.wing).is_some_and(|d| {
                        !d.conditional && place.overlaps(decl.size, p.place, d.size)
                    })
            }))
}

/// The wings to show: non-conditional wings in their slots, then each shown
/// conditional wing in page order replaces every wing it covers unless an
/// earlier conditional wing took one of its slots. Gaps close toward the notch.
pub fn layout(
    placements: &[Placement],
    available: &BTreeMap<(String, String), Available>,
) -> ShownWings {
    struct Slot<'a> {
        p: &'a Placement,
        size: u8,
        conditional: bool,
        nodes: &'a Vec<ShellNode>,
    }
    let mut taken: Vec<Slot> = Vec::new();
    fn usable<'m>(
        available: &'m BTreeMap<(String, String), Available<'m>>,
        p: &Placement,
    ) -> Option<&'m Available<'m>> {
        available
            .get(&(p.addon.clone(), p.wing.clone()))
            .filter(|a| p.place.fits(a.decl.size))
    }
    for p in placements {
        if let Some(a) = usable(available, p).filter(|a| !a.decl.conditional)
            && let Some(nodes) = a.nodes
            && !taken
                .iter()
                .any(|t| p.place.overlaps(a.decl.size, t.p.place, t.size))
        {
            taken.push(Slot {
                p,
                size: a.decl.size,
                conditional: false,
                nodes,
            });
        }
    }
    for p in placements {
        if let Some(a) = usable(available, p).filter(|a| a.decl.conditional)
            && let Some(nodes) = a.nodes
        {
            let hit = |t: &Slot| p.place.overlaps(a.decl.size, t.p.place, t.size);
            if taken.iter().any(|t| t.conditional && hit(t)) {
                continue;
            }
            taken.retain(|t| !hit(t));
            taken.push(Slot {
                p,
                size: a.decl.size,
                conditional: true,
                nodes,
            });
        }
    }
    taken.sort_by_key(|t| (t.p.place.side, *t.p.place.covers(t.size).start()));
    let mut shown = ShownWings::default();
    for t in taken {
        let wing = ShownWing {
            id: t.p.addon.clone(),
            wing: t.p.wing.clone(),
            size: t.size,
            children: t.nodes.clone(),
        };
        match t.p.place.side {
            Side::Left => shown.left.push(wing),
            Side::Right => shown.right.push(wing),
        }
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decl(id: &str, size: u8, conditional: bool) -> WingDecl {
        WingDecl {
            id: id.into(),
            name: "n".into(),
            size,
            conditional,
            place: None,
        }
    }

    fn at(addon: &str, wing: &str, place: &str) -> Placement {
        Placement {
            addon: addon.into(),
            wing: wing.into(),
            place: place.parse().unwrap(),
        }
    }

    fn names(w: &[ShownWing]) -> Vec<&str> {
        w.iter().map(|w| w.wing.as_str()).collect()
    }

    #[test]
    fn places_parse_and_fit() {
        let p: WingPlace = "right-2".parse().unwrap();
        assert_eq!(p.to_string(), "right-2");
        assert!(p.fits(2) && !p.fits(3));
        assert!("up-1".parse::<WingPlace>().is_err() && "left-4".parse::<WingPlace>().is_err());
    }

    #[test]
    fn gaps_close_and_conditionals_replace() {
        let decls = [
            decl("a", 1, false),
            decl("b", 1, false),
            decl("c", 1, true),
            decl("d", 2, true),
            decl("e", 1, true),
        ];
        let nodes = vec![ShellNode::Spacer];
        let mut available = BTreeMap::new();
        for d in &decls {
            let shown = d.id != "e";
            available.insert(
                ("x".to_string(), d.id.clone()),
                Available {
                    decl: d,
                    nodes: shown.then_some(&nodes),
                },
            );
        }
        // a in 1 and b in 3: shown side by side.
        let mut placements = vec![at("x", "a", "right-1"), at("x", "b", "right-3")];
        assert_eq!(names(&layout(&placements, &available).right), ["a", "b"]);
        // c on slot 3 replaces b; e, not in the tree, changes nothing.
        placements.push(at("x", "c", "right-3"));
        placements.push(at("x", "e", "right-1"));
        assert_eq!(names(&layout(&placements, &available).right), ["a", "c"]);
        // d on 2 and 3 meets c, earlier in the list: c wins, d waits.
        placements.push(at("x", "d", "right-2"));
        assert_eq!(names(&layout(&placements, &available).right), ["a", "c"]);
        // On the left, d replaces a wing of 1 it covers in full.
        placements[0] = at("x", "a", "left-2");
        placements[4] = at("x", "d", "left-1");
        let shown = layout(&placements, &available);
        assert_eq!(
            (names(&shown.left), names(&shown.right)),
            (vec!["d"], vec!["c"])
        );
    }

    #[test]
    fn non_conditional_wings_never_share_a_slot() {
        let all = [decl("a", 2, false), decl("b", 1, false), decl("c", 3, true)];
        let decls = |_: &str, w: &str| all.iter().find(|d| d.id == w).cloned();
        let placements = vec![at("x", "a", "left-1")];
        let p = |s: &str| s.parse().unwrap();
        assert!(!can_place(&placements, &decls, "x", &all[1], p("left-2")));
        assert!(can_place(&placements, &decls, "x", &all[1], p("left-3")));
        assert!(can_place(&placements, &decls, "x", &all[2], p("left-1")));
        assert!(!can_place(&placements, &decls, "x", &all[2], p("left-2")));
        // Moving a wing over its own old place is fine.
        assert!(can_place(&placements, &decls, "x", &all[0], p("left-2")));
    }
}
