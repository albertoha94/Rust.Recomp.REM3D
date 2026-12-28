//! RECOMP SETTINGS' pages CONTROLLER and KEYBOARD AND MOUSE (approved mock screenshots/mock/m7/28_controls_pages.html):
//! every control of the control type in use in two columns, named by what it does, w/ the sign of what it's on. What
//! can't be moved is dimmed and the box skips it. Moving one is recomp.rs's (RecompPage::waiting), the tables are
//! crate::controls'.

use zakuro::egui::{self, CornerRadius, Stroke};
use zakuro::{Bind, MouseButton, Scheme};

use super::options::{draw_glyph_low, draw_sign, Glyph};
use super::recomp::{words, At, Line, Model, Tab, QUIET};
use super::{rgba, Align, Canvas, Textures, ACCENT, ACCENT_HI, BLACK, WHITE};
use crate::controls::{Act, Far, On, Own, Slot};
use crate::labels;

// mock 28's PN and RS28: the panel, its rows' first line, the pages' RESET
const PANEL: [f32; 4] = [80.0, 200.0, 1760.0, 616.0];
const ROWS_Y: f32 = 262.0;
const ROW_H: f32 = 47.0;
const ROW_STEP: f32 = 55.0;
pub(super) const RESET: [f32; 4] = [80.0, 832.0, 1760.0, 66.0];
/// what can't be moved
const DIM: f32 = 0.42;

/// what a row is of: a control that can be moved, or one that stays, w/ its sign
#[derive(Clone, Copy, Debug, PartialEq)]
enum What {
    Moves(Slot),
    Stays(Glyph),
}

type Row = (What, &'static str);

const PREVIOUS: &str = "Previous Weapon";
const NEXT: &str = "Next Weapon";
const DASH: &str = "Dash (Wesker)";
const HERB: &str = "Use Herb";
const WALK: &str = "Walk (hold)";

/// TYPE A's own buttons: not w/ a layout from an earlier version, which goes by the 3DS's as TYPE D
fn own_table(model: &Model) -> bool {
    model.control_type == 0 && !model.controls.old_layout
}

/// the page's two columns
fn columns(tab: Tab, model: &Model) -> [Vec<Row>; 2] {
    let stays = |glyph, name| (What::Stays(glyph), name);
    let pause = stays(Glyph::Key("Menu"), "Pause");
    let help = stays(Glyph::Key("View"), "Help");
    let left_stick = Glyph::Circle("");
    if tab == Tab::Keys {
        return key_columns(model.control_type);
    }
    if own_table(model) {
        let a = |act, name| (What::Moves(Slot::A(act)), name);
        return [
            vec![
                a(Act::Aim, "Aim"),
                a(Act::Shoot, "Shoot"),
                a(Act::Action, "Action"),
                a(Act::Reload, "Reload"),
                a(Act::Herb, HERB),
                a(Act::Strafe, "Strafe"),
                a(Act::Signals, "Signals (hold)"),
                a(Act::Taunt, "Taunt"),
                stays(left_stick, "Move"),
            ],
            vec![
                a(Act::Inventory, "Inventory"),
                a(Act::Grenade, "Grenade"),
                a(Act::Previous, PREVIOUS),
                a(Act::Next, NEXT),
                a(Act::Dash, DASH),
                stays(Glyph::RightStick, "Move the Aim"),
                pause,
                help,
            ],
        ];
    }
    let b = |button, name| (What::Moves(Slot::Pad(button)), name);
    if model.control_type == 2 {
        let far = |far, name| (What::Moves(Slot::Far(far)), name);
        return [
            vec![
                b("L", "Aim"),
                b("R", "Shoot / Action"),
                b("D-pad left", "Reload"),
                far(Far::Herb, HERB),
                far(Far::Previous, PREVIOUS),
                far(Far::Next, NEXT),
                b("D-pad up", "Quick Turn"),
                b("D-pad down", "Signals (hold)"),
            ],
            vec![b("X", "Look Up"), b("B", "Look Down"), b("Y", "Look Left"), b("A", "Look Right"), b("D-pad right", DASH), stays(left_stick, "Move"), pause, help],
        ];
    }
    [
        vec![
            b("R", "Aim"),
            b("Y", "Shoot / Action"),
            b("B", "Reload"),
            b("A", HERB),
            b("L", if model.control_type == 1 { "Move (aiming)" } else { "Strafe" }),
            b("X", "Signals / Taunt"),
            stays(left_stick, "Move"),
        ],
        // there the left stick aims
        vec![b("D-pad up", PREVIOUS), b("D-pad down", NEXT), b("D-pad right", DASH), stays(left_stick, "Move the Aim"), pause, help],
    ]
}

fn key_columns(control_type: u8) -> [Vec<Row>; 2] {
    let k = |button, name| (What::Moves(Slot::Key(button)), name);
    let own = |own, name| (What::Moves(Slot::Own(own)), name);
    let mut left = vec![k("Circle pad up", "Move Forward"), k("Circle pad down", "Move Back"), k("Circle pad left", "Move Left"), k("Circle pad right", "Move Right")];
    let mut right;
    if control_type == 2 {
        left.extend([
            k("L", "Aim"),
            k("R", "Shoot"),
            own(Own::Action, "Action"),
            k("D-pad left", "Reload"),
            own(Own::Herb, HERB),
            k("D-pad up", "Quick Turn"),
            k("D-pad down", "Signals (hold)"),
        ]);
        right = vec![k("X", "Look Up / Signal"), k("B", "Look Down / Signal"), k("Y", "Look Left / Signal"), k("A", "Look Right / Signal"), k("D-pad right", DASH)];
    } else {
        left.extend([
            k("R", "Aim"),
            k("Y", "Shoot"),
            own(Own::Action, "Action"),
            k("B", "Reload"),
            k("A", HERB),
            k("L", if control_type == 1 { "Move (aiming)" } else { "Strafe (hold)" }),
        ]);
        right = vec![
            k("X", "Signals / Taunt"),
            k("D-pad up", "Previous Weapon / Signal 1"),
            k("D-pad right", "Dash (Wesker) / Signal 2"),
            k("D-pad down", "Next Weapon / Signal 3"),
            k("D-pad left", "Signal 4"),
        ];
    }
    // TYPE D walks, and its reload key runs
    if control_type != 3 {
        left.push(own(Own::Walk, WALK));
    }
    right.extend([
        own(Own::Inventory, "Inventory"),
        k("Start", "Pause"),
        (What::Stays(Glyph::Key("F1")), "Help"),
        (What::Stays(Glyph::Wheel), "Weapons / Scope Zoom"),
        (What::Stays(Glyph::MouseMove), "Move the Aim"),
    ]);
    [left, right]
}

/// the rows' distance and height, closer w/ many
fn row_step(columns: &[Vec<Row>; 2]) -> (f32, f32) {
    let many = columns[0].len().max(columns[1].len()) as f32;
    let step = ROW_STEP.min(if many > 10.0 { 542.0 } else { 550.0 } / many);
    (step, ROW_H.min(step - 5.0))
}

/// each row and where it is, x y w h
fn places(tab: Tab, model: &Model) -> Vec<(Row, [f32; 4])> {
    let columns = columns(tab, model);
    let (step, height) = row_step(&columns);
    let widths = if tab == Tab::Keys { [690.0, 1002.0] } else { [846.0, 846.0] };
    let mut x = PANEL[0] + 24.0;
    let mut all = Vec::new();
    for (column, width) in columns.into_iter().zip(widths) {
        all.extend(column.into_iter().enumerate().map(|(i, row)| (row, [x, ROWS_Y + i as f32 * step, width, height])));
        x += width + 20.0;
    }
    all
}

/// the controls that can be moved, and where
pub(super) fn areas(tab: Tab, model: &Model) -> Vec<(Slot, [f32; 4])> {
    places(tab, model).into_iter().filter_map(|((what, _), area)| if let What::Moves(slot) = what { Some((slot, area)) } else { None }).collect()
}

/// a control by what it does in the type in use; one of another type's w/ its type
pub(super) fn name(tab: Tab, model: &Model, slot: Slot) -> String {
    let named = |model: &Model| columns(tab, model).into_iter().flatten().find(|(what, _)| *what == What::Moves(slot)).map(|(_, name)| said(name, model));
    if let Some(name) = named(model) {
        return name;
    }
    if slot == Slot::Own(Own::Walk) {
        return "Walk".to_owned();
    }
    let other = |control_type| Model { control_type, ..model.clone() };
    match named(&other(2)) {
        Some(name) => format!("TYPE C's {name}"),
        None => named(&other(1)).map_or_else(|| "Another control".to_owned(), |name| format!("TYPE B's {name}")),
    }
}

/// the walk key's row says how it works
fn said(name: &str, model: &Model) -> String {
    if name == WALK && model.controls.walk_toggle { "Walk (toggle)".to_owned() } else { name.to_owned() }
}

/// the line for the row the box is on
pub(super) fn help(tab: Tab, model: &Model, slot: Slot) -> Line {
    let controls = &model.controls;
    let what = if tab == Tab::Keys { "key" } else { "button" };
    let on = controls.get(slot);
    if on == On::Nothing {
        return words(&format!("{} has no {what} yet.", name(tab, model, slot)));
    }
    let seen: Vec<Slot> = areas(tab, model).into_iter().map(|(slot, _)| slot).collect();
    if let Some(other) = controls.also(slot, &seen) {
        return words(&format!("Also on {}.", name(tab, model, other)));
    }
    let key = |button| match controls.get(Slot::Key(button)) {
        On::Bind(bind) => super::bind_name(bind),
        _ => "-".to_owned(),
    };
    let aims = |line: &'static str| if controls.aim_toggle[(tab == Tab::Pad) as usize] { "Press once to aim, once more to stop." } else { line };
    let line = match slot {
        Slot::A(Act::Aim) => aims("The right stick aims while this is held."),
        Slot::A(Act::Shoot) => "Only while you aim.",
        Slot::A(Act::Action) | Slot::Own(Own::Action) => "Pick up, open, jump down, melee.",
        Slot::A(Act::Reload) => "With the left stick down it turns you around.",
        Slot::A(Act::Signals) => "Hold it and press the D-pad.",
        Slot::A(Act::Inventory) | Slot::Own(Own::Inventory) => "Opens the inventory, and closes it.",
        Slot::A(Act::Grenade) => "Press it again for the other kind.",
        Slot::A(Act::Previous) => "In a sniper scope it zooms in.",
        Slot::A(Act::Next) => "In a sniper scope it zooms out.",
        Slot::A(Act::Dash) | Slot::Pad("D-pad right") => "Wesker only.",
        Slot::Key("D-pad right") => "The dash is Wesker's only.",
        Slot::Key("R") if model.control_type != 2 => aims("The mouse aims while this is held."),
        Slot::Key("L") if model.control_type == 2 => aims("The mouse aims while this is held."),
        // pressed twice only in TYPE A (overrides/keyboard.c)
        Slot::Key("Circle pad down") if model.control_type == 0 => "Press it twice to turn around.",
        Slot::Key("Start") => "Esc always pauses too.",
        Slot::Key("B") if model.control_type == 3 => {
            if controls.walk_toggle {
                "Press once to run, once more to walk."
            } else {
                "Hold it to run."
            }
        }
        Slot::Key("B") if model.control_type != 2 => "Reloads only. It no longer slows you down.",
        Slot::Key("X") if model.control_type != 2 => {
            let [one, two, three, four] = ["D-pad up", "D-pad right", "D-pad down", "D-pad left"].map(key);
            return words(&format!("Hold it with {one}, {two}, {three} or {four} for a signal. Alone it taunts."));
        }
        Slot::Own(Own::Walk) => {
            let moves = ["Circle pad up", "Circle pad left", "Circle pad down", "Circle pad right"].map(key);
            return words(&format!("{} run without it.", moves.join(" ")));
        }
        _ => return words(&format!("Select it to change its {what}.")),
    };
    words(line)
}

/// a control's sign at x, its middle at yc, this much of the help screen's size; its width
pub(super) fn sign(canvas: &Canvas, textures: &Textures, on: On, by_meaning: bool, x: f32, yc: f32, k: f32) -> f32 {
    let small = canvas.scaled(x, yc, k);
    k * match on {
        On::Bind(bind) if !matches!(bind, Bind::Mouse(MouseButton::Left | MouseButton::Right)) => small.keycap_sized(&textures.eng, &super::bind_name(bind), 0.0, -26.0, 52.0, 2.7),
        on => draw_sign(&small, textures, on, by_meaning, 0.0, 0.0, 54.0),
    }
}

fn fixed_sign(canvas: &Canvas, textures: &Textures, glyph: Glyph, x: f32, yc: f32, k: f32) -> f32 {
    let small = canvas.scaled(x, yc, k);
    k * match glyph {
        Glyph::Key("F1") => small.keycap_sized(&textures.eng, "F1", 0.0, -26.0, 52.0, 2.7),
        Glyph::Key(name) => small.prompt_sized(textures, labels::at(zakuro::pad_kind(), name), 0.0, -27.0, 54.0),
        glyph => draw_glyph_low(&small, textures, glyph, 0.0, 0.0, Scheme::Controller, 34.0, 54.0),
    }
}

/// the panel and its rows
pub(super) fn draw(canvas: &Canvas, textures: &Textures, model: &Model, at: &At) {
    let [x, y, w, h] = PANEL;
    let keys = at.tab == Tab::Keys;
    let round = |r: f32| (r * canvas.k).round().clamp(0.0, 255.0) as u8;
    let rim = Stroke::new(4.0 * canvas.k, rgba(ACCENT, 1.0));
    canvas.painter.rect(canvas.rect(x, y, w, h), round(26.0), egui::Color32::from_rgba_unmultiplied(8, 4, 1, 219), rim, egui::StrokeKind::Inside);
    // whose they are
    let corner = CornerRadius { nw: 0, ne: round(26.0), sw: round(26.0), se: 0 };
    canvas.painter.rect(canvas.rect(x + w - 230.0, y, 230.0, 56.0), corner, rgba(ACCENT, 0.34), rim, egui::StrokeKind::Inside);
    let kind = ["TYPE A", "TYPE B", "TYPE C", "TYPE D"][model.control_type.min(3) as usize];
    canvas.text(&textures.eng, kind, x + w - 115.0, y + 5.0, 3.0, rgba(WHITE, 1.0), Align::Center, true, false);
    let (top, colour) = if keys {
        ("All control types share these keys.", QUIET)
    } else if !model.now.pads {
        ("No controller connected.", ACCENT_HI)
    } else if model.control_type == 0 && model.controls.old_layout {
        ("Your layout from an earlier version. RESET gives TYPE A's own.", ACCENT_HI)
    } else if model.control_type == 0 {
        ("TYPE A's own buttons, the same on every controller.", QUIET)
    } else {
        ("TYPE B, C and D share these buttons, on every controller.", QUIET)
    };
    canvas.text(&textures.eng, top, x + 36.0, y + 10.0, 2.5, rgba(colour, 1.0), Align::Left, true, false);
    let small = keys && columns(at.tab, model).iter().any(|column| column.len() > 10);
    for (row, area) in places(at.tab, model) {
        let on = at.row.is_some_and(|box_on| What::Moves(slot_of(box_on)) == row.0);
        draw_row(canvas, textures, model, at.tab, row, area, on, None, if small { 2.7 } else { 3.0 });
    }
}

fn slot_of(row: super::recomp::Row) -> Slot {
    match row {
        super::recomp::Row::Control(slot) => slot,
        // no row's
        _ => Slot::Key(""),
    }
}

/// over the dimmed page, the row that waits
pub(super) fn draw_waiting(canvas: &Canvas, textures: &Textures, model: &Model, at: &At) {
    let Some(wait) = &at.wait else { return };
    canvas.fill(0.0, 121.0, 1920.0, 799.0, rgba(BLACK, 0.66));
    let small = at.tab == Tab::Keys && columns(at.tab, model).iter().any(|column| column.len() > 10);
    if let Some((row, area)) = places(at.tab, model).into_iter().find(|(row, _)| row.0 == What::Moves(wait.slot)) {
        draw_row(canvas, textures, model, at.tab, row, area, true, Some(wait.left), if small { 2.7 } else { 3.0 });
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_row(canvas: &Canvas, textures: &Textures, model: &Model, tab: Tab, (what, name): Row, [x, y, w, h]: [f32; 4], on: bool, wait: Option<u32>, scale: f32) {
    let keys = tab == Tab::Keys;
    let dim = matches!(what, What::Stays(_)) || (!keys && !model.now.pads);
    let fw = if keys { 352.0 } else { 408.0 };
    let fx = x + w - fw;
    let plate = if wait.is_some() { egui::Color32::from_rgba_unmultiplied(20, 9, 2, 245) } else { rgba(BLACK, if dim { 0.25 } else { 0.55 }) };
    canvas.fill(x, y, w, h, plate);
    if on {
        let r = (16.0 * canvas.k).round().clamp(0.0, 255.0) as u8;
        let radius = CornerRadius { nw: r, ne: 0, sw: 0, se: 0 };
        let fill = rgba(ACCENT, if wait.is_some() { 0.5 } else { 0.34 });
        canvas.painter.rect(canvas.rect(fx, y, fw, h), radius, fill, Stroke::new(3.0 * canvas.k, rgba(ACCENT, 1.0)), egui::StrokeKind::Inside);
        canvas.fill(x, y + h - 3.0, w, 3.0, rgba(ACCENT, 1.0));
    }
    let faded = canvas.faded(if dim { DIM } else { 1.0 });
    faded.text(&textures.eng, &said(name, model), x + 16.0, y + (h - 16.0 * scale) / 2.0 - 1.0, scale, rgba(WHITE, 1.0), Align::Left, true, false);
    let (middle, yc, k) = (fx + fw / 2.0, y + h / 2.0, h / ROW_H * 0.78);
    if let Some(left) = wait {
        let text = format!("Press a {}... {left}", if keys { "key" } else { "button" });
        canvas.text(&textures.eng, &text, middle, yc - 19.0, 2.5, rgba(WHITE, 1.0), Align::Center, true, false);
    } else {
        let put = |canvas: &Canvas, x: f32| match what {
            What::Stays(glyph) => fixed_sign(canvas, textures, glyph, x, yc, k),
            What::Moves(slot) => sign(canvas, textures, model.controls.get(slot), matches!(slot, Slot::A(_)), x, yc, k),
        };
        if matches!(what, What::Moves(slot) if model.controls.get(slot) == On::Nothing) {
            canvas.text(&textures.eng, super::NOT_SET, middle, yc - 24.0, 3.0, rgba(if on { ACCENT_HI } else { ACCENT }, 1.0), Align::Center, true, false);
        } else {
            let width = put(&canvas.unseen(), 0.0);
            put(&faded, middle - width / 2.0);
        }
    }
    if on {
        canvas.selbox(x, y, w, h);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::controls::Controls;

    #[test]
    fn every_control_has_one_row() {
        for control_type in 0..4 {
            for (tab, old_layout) in [(Tab::Pad, false), (Tab::Pad, true), (Tab::Keys, false)] {
                let mut model = Model::for_test();
                model.control_type = control_type;
                model.controls.old_layout = old_layout;
                let all = areas(tab, &model);
                for (i, (slot, area)) in all.iter().enumerate() {
                    assert!(!all[..i].iter().any(|(other, _)| other == slot), "{slot:?} twice");
                    assert!(area[1] + area[3] < PANEL[1] + PANEL[3] - 6.0);
                }
                // on the page or named by its type
                for slot in Controls::set_of(all[0].0) {
                    assert_ne!(name(tab, &model, slot), "Another control", "{slot:?}");
                }
                assert!(all.iter().all(|&(slot, _)| Controls::set_of(all[0].0).contains(&slot)), "one set a page");
            }
        }
    }

    #[test]
    fn a_line_says_what_else_is_true_of_a_control() {
        let model = Model::for_test();
        let line = |model: &Model, slot| match &help(if matches!(slot, Slot::A(_)) { Tab::Pad } else { Tab::Keys }, model, slot)[0] {
            super::super::recomp::Piece::Words(text) => text.clone(),
            piece => panic!("{piece:?}"),
        };
        assert_eq!(line(&model, Slot::Key("X")), "Hold it with 1, 2, 3 or 4 for a signal. Alone it taunts.");
        assert_eq!(line(&model, Slot::Own(Own::Walk)), "W A S D run without it.");
        assert_eq!(line(&model, Slot::A(Act::Strafe)), "Select it to change its button.");
        let mut moved = model.clone();
        moved.controls.aim_toggle[1] = true;
        assert_eq!(line(&moved, Slot::A(Act::Aim)), "Press once to aim, once more to stop.");
        assert_eq!(line(&moved, Slot::Key("R")), "The mouse aims while this is held.");
    }
}
