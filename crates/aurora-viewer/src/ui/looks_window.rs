//! The Looks window: the Aurora reference look on or off, the balance of
//! sunlight against ambient light, and the user's saved looks (looks.rs).

use super::widgets;
use crate::settings::Settings;
use crate::theme::Palette;

const WINDOW_SIZE: egui::Vec2 = egui::vec2(340.0, 460.0);

/// What the window keeps between frames.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// The name being typed for a new saved look.
    name: String,
    /// The saved look whose delete button was pressed once.
    deleting: Option<String>,
}

/// Draw the window. True: a setting changed.
pub fn show(ctx: &egui::Context, p: &Palette, s: &mut Settings, state: &mut State, open: &mut bool) -> bool {
    if !*open {
        return false;
    }
    let pos = egui::pos2(ctx.content_rect().left() + 40.0, ctx.content_rect().top() + 90.0);
    widgets::Floater::new("aurora_looks", aurora_i18n::tr!("looks-title"), pos, WINDOW_SIZE)
        .show(ctx, p, open, |ui| body(ui, p, s, state))
        .unwrap_or(false)
}

fn body(ui: &mut egui::Ui, p: &Palette, s: &mut Settings, state: &mut State) -> bool {
    let mut changed = false;
    // the reference first, at the very top
    let mut on = crate::looks::reference_on(s);
    if widgets::switch_labeled(ui, p, &mut on, aurora_i18n::tr!("looks-reference")).changed() {
        crate::looks::set_reference(s, on);
        changed = true;
    }
    ui.weak(aurora_i18n::tr!("looks-reference-hint"));
    ui.add_space(8.0);
    widgets::divider(ui, p);

    ui.strong(aurora_i18n::tr!("looks-balance"));
    for (label, value) in [
        (aurora_i18n::tr!("looks-sun-gain"), &mut s.sun_gain),
        (aurora_i18n::tr!("looks-ambient-gain"), &mut s.ambient_gain),
        (aurora_i18n::tr!("looks-reflection-gain"), &mut s.reflection_gain),
    ] {
        ui.label(label);
        changed |= ui
            .add(egui::Slider::new(value, crate::looks::GAIN_RANGE).step_by(0.05).fixed_decimals(2))
            .changed();
    }
    ui.horizontal(|ui| {
        if let Some(stops) = crate::looks::contrast_stops(s.sun_gain, s.ambient_gain) {
            ui.weak(aurora_i18n::tr!("looks-contrast", stops = format!("{stops:+.1}")));
        }
        if ui.button(aurora_i18n::tr!("looks-reset")).clicked() {
            (s.sun_gain, s.ambient_gain, s.reflection_gain) = (1.0, 1.0, 1.0);
            changed = true;
        }
    });
    ui.add_space(8.0);
    widgets::divider(ui, p);

    ui.strong(aurora_i18n::tr!("looks-saved"));
    ui.horizontal(|ui| {
        widgets::text_field(ui, true, &mut state.name, |b, _| {
            egui::TextEdit::singleline(b)
                .hint_text(aurora_i18n::tr!("looks-name-hint"))
                .desired_width(200.0)
        });
        let name = state.name.trim().to_owned();
        let label = if s.looks.contains_key(&name) {
            aurora_i18n::tr!("looks-replace")
        } else {
            aurora_i18n::tr!("looks-save")
        };
        if ui.add_enabled(!name.is_empty(), egui::Button::new(label)).clicked() {
            crate::looks::save(s, &name);
            state.name.clear();
            changed = true;
        }
    });
    if s.looks.is_empty() {
        ui.weak(aurora_i18n::tr!("looks-none"));
    }
    let names: Vec<String> = s.looks.keys().cloned().collect();
    egui::ScrollArea::vertical().auto_shrink([false, true]).show(ui, |ui| {
        for name in names {
            ui.horizontal(|ui| {
                if ui.button(aurora_i18n::tr!("looks-apply")).clicked() {
                    crate::looks::apply(s, &name);
                    changed = true;
                }
                // a second press deletes
                let asked = state.deleting.as_deref() == Some(name.as_str());
                let label = if asked {
                    aurora_i18n::tr!("looks-delete-confirm")
                } else {
                    aurora_i18n::tr!("looks-delete")
                };
                if ui.button(label).clicked() {
                    if asked {
                        s.looks.remove(&name);
                        state.deleting = None;
                        changed = true;
                    } else {
                        state.deleting = Some(name.clone());
                    }
                }
                ui.label(&name);
            });
        }
    });
    changed
}
