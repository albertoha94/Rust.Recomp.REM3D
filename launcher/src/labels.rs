//! What's printed on the player's controller (docs/DESIGN-CONTROLLERS.md, "Labels"): every screen
//! that names a controller button asks here, so none can show another device's label.
//!
//! The code names a controller's buttons as the Xbox controller's: "A" "B" "X" "Y" "LB" "RB" "LT"
//! "RT" "View" "Menu" "LS" "RS". Such a name is either a place (the bottom button) or what a button
//! does (A selects). They differ on the Switch's alone, where A, on the right, selects.

use zakuro::PadKind;

/// what's printed on the button at the place where the Xbox controller has `place`
pub fn at(kind: PadKind, place: &'static str) -> &'static str {
    match (kind, place) {
        (PadKind::Switch, "A") => "B",
        (PadKind::Switch, "B") => "A",
        (PadKind::Switch, "X") => "Y",
        (PadKind::Switch, "Y") => "X",
        (PadKind::Switch, "LB") => "L",
        (PadKind::Switch, "RB") => "R",
        (PadKind::Switch, "LT") => "ZL",
        (PadKind::Switch, "RT") => "ZR",
        (PadKind::Switch, "View") => "Minus",
        (PadKind::Switch, "Menu") => "Plus",
        (PadKind::Ps5, "A") => "Cross",
        (PadKind::Ps5, "B") => "Circle",
        (PadKind::Ps5, "X") => "Square",
        (PadKind::Ps5, "Y") => "Triangle",
        (PadKind::Ps5, "View") => "Create",
        (PadKind::Ps5, "Menu") => "Options",
        (PadKind::Ps5 | PadKind::Deck, "LB") => "L1",
        (PadKind::Ps5 | PadKind::Deck, "RB") => "R1",
        (PadKind::Ps5 | PadKind::Deck, "LT") => "L2",
        (PadKind::Ps5 | PadKind::Deck, "RT") => "R2",
        (PadKind::Ps5 | PadKind::Deck, "LS") => "L3",
        (PadKind::Ps5 | PadKind::Deck, "RS") => "R3",
        _ => place,
    }
}

/// the place of the button that does what the Xbox controller's `does` does
pub fn place(kind: PadKind, does: &'static str) -> &'static str {
    match (kind, does) {
        (PadKind::Switch, "A") => "B",
        (PadKind::Switch, "B") => "A",
        _ => does,
    }
}

/// what's printed on the button of the controller used last that does what the Xbox controller's
/// `does` does
pub fn doing(does: &'static str) -> &'static str {
    let kind = zakuro::pad_kind();
    at(kind, place(kind, does))
}

/// how a label is drawn
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// a letter in a disc
    Letter,
    /// a drawn sign in a disc, by its place in art/signs.png; View's and Menu's are drawn
    Sign(usize),
    System,
    /// a trigger's shape
    Trigger,
    /// a shoulder's pill, and a stick click's
    Pill,
}

pub fn look(label: &str) -> Look {
    match label {
        "Cross" => Look::Sign(0),
        "Circle" => Look::Sign(1),
        "Square" => Look::Sign(2),
        "Triangle" => Look::Sign(3),
        "Create" => Look::Sign(4),
        "Options" => Look::Sign(5),
        "Minus" => Look::Sign(6),
        "Plus" => Look::Sign(7),
        "View" | "Menu" => Look::System,
        "LT" | "RT" | "L2" | "R2" | "ZL" | "ZR" => Look::Trigger,
        "L" | "R" => Look::Pill,
        _ if label.chars().count() > 1 => Look::Pill,
        _ => Look::Letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use PadKind::*;

    const NAMES: [&str; 12] = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "LS", "RS"];

    /// docs/DESIGN-CONTROLLERS.md's table of labels
    #[test]
    fn each_place_has_its_controllers_label() {
        for (kind, labels) in [
            (Xbox, NAMES),
            (Ps5, ["Cross", "Circle", "Square", "Triangle", "L1", "R1", "L2", "R2", "Create", "Options", "L3", "R3"]),
            (Switch, ["B", "A", "Y", "X", "L", "R", "ZL", "ZR", "Minus", "Plus", "LS", "RS"]),
            (Deck, ["A", "B", "X", "Y", "L1", "R1", "L2", "R2", "View", "Menu", "L3", "R3"]),
        ] {
            assert_eq!(NAMES.map(|name| at(kind, name)), labels, "{kind:?}");
        }
    }

    /// A selects and B goes back by the letter on the Switch's too; reload and the grid go by place
    #[test]
    fn what_a_button_does_has_the_label_of_the_one_that_does_it() {
        let labels = |kind| ["A", "B", "X", "Y"].map(|does| at(kind, place(kind, does)));
        assert_eq!(labels(Xbox), ["A", "B", "X", "Y"]);
        assert_eq!(labels(Deck), ["A", "B", "X", "Y"]);
        assert_eq!(labels(Switch), ["A", "B", "Y", "X"]);
        assert_eq!(labels(Ps5), ["Cross", "Circle", "Square", "Triangle"]);
        // the same as zakuro reads them
        for (name, button) in [("A", zakuro::PadButton::South), ("B", zakuro::PadButton::East), ("X", zakuro::PadButton::West), ("Y", zakuro::PadButton::North)] {
            for kind in [Xbox, Ps5, Switch, Deck] {
                let at = NAMES.iter().zip([zakuro::PadButton::South, zakuro::PadButton::East, zakuro::PadButton::West, zakuro::PadButton::North]).find(|&(_, at)| at == kind.meaning(button)).unwrap().0;
                assert_eq!(*at, place(kind, name), "{kind:?} {name}");
            }
        }
    }

    #[test]
    fn every_label_has_a_look() {
        assert_eq!(["A", "L", "LB", "L3", "ZL", "L2", "LT", "Menu", "Plus", "Cross"].map(look), [
            Look::Letter, Look::Pill, Look::Pill, Look::Pill, Look::Trigger, Look::Trigger, Look::Trigger, Look::System, Look::Sign(7), Look::Sign(0),
        ]);
    }
}
