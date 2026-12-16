//! Adopting a local stand-in (`world/standins.rs`): the `/standin` chat
//! command, the camera and the network hold that go with it, and the offline
//! scenario `AURORA_DEMO_STANDINS`. Aurora's own.

use glam::Vec3;
use uuid::Uuid;

use super::App;
use crate::agent::MoveInput;
use crate::cmdline::StandInCommand;
use crate::theme::Palette;
use crate::ui::{menu, widgets};
use crate::world::standins::{Change, Refusal, STAND};

/// Dropped by the hold without a word: the viewer sends these by itself.
const QUIET: &[&str] = &[
    "AgentControls",
    "LookAt",
    "PointAt",
    "Beam",
    "SetAlwaysRun",
    "SetFov",
    "SetInterestListMode",
    "SetInterestListRegions",
    "SetHoverHeight",
    "GameControlData",
    "UpdateAgentLanguage",
    "Bridge",
    "BridgeQuery",
];

/// Stand-ins of the `stress` scenario; the capacity is `MAX_STANDINS`.
const DEMO_STRESS: usize = 8;

/// What a row of a stand-in's right click menu does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuAction {
    Adopt,
    Rename,
    Duplicate,
    Release,
    Hide(bool),
    Follow(bool),
    Delete,
}

#[derive(Default)]
pub(super) struct StandInSession {
    /// A right click the scenario asks for (pixels).
    click: Option<(f32, f32)>,
    /// The right click menu: whose, and where the click was (pixels).
    menu: Option<(u32, (f32, f32))>,
    /// The name being typed for one, and whether the field was given the
    /// keyboard.
    rename: Option<(u32, String, bool)>,
    /// Where each drawn stand-in was on screen (pixels), for the scenario.
    screen: Vec<(Uuid, (f32, f32))>,
    /// The camera as it was before adopting.
    pub home: Option<crate::camera::Camera>,
    /// The stand-in the camera is on.
    viewing: Option<u32>,
    /// Each stand-in's camera as last left, and where it stood then.
    views: std::collections::HashMap<u32, (crate::camera::Camera, Vec3)>,
    /// Keys held across a switch do nothing until they are all let go, so
    /// that none goes on driving the other avatar.
    wait_keys: bool,
    demo: Demo,
}

#[derive(Default)]
struct Demo {
    start: Option<u64>,
    ours: Vec3,
    from: Vec3,
    eye: Vec3,
    objects: usize,
    failures: u32,
}

fn refusal(r: Refusal) -> &'static str {
    match r {
        Refusal::NotReady => aurora_i18n::tr!("standin-not-ready"),
        Refusal::Full => aurora_i18n::tr!("standin-full"),
        Refusal::NoSuchStandIn => aurora_i18n::tr!("standin-unknown"),
        Refusal::NotHere => aurora_i18n::tr!("standin-not-here"),
        Refusal::BadName => aurora_i18n::tr!("standin-bad-name"),
        Refusal::NameTaken => aurora_i18n::tr!("standin-name-taken"),
    }
}

impl App {
    fn standin_say(&mut self, text: impl Into<String>) {
        self.world.system_message(text.into());
    }

    /// The demo has no asset server for Linden's stand, walk and hover: the
    /// stand-ins are drawn with its own motions (else they are left in T).
    fn standin_demo_clips(&mut self) {
        if !self.demo || self.scene.anims.get(&crate::own_motion::ANIM_STAND).is_some() {
            return;
        }
        for (id, mut anim) in crate::demo::link::animations() {
            // the demo's flying motion leans back, feet first: a stand-in
            // flies head first
            if id == crate::own_motion::ANIM_FLY {
                for joint in anim.joints.iter_mut().filter(|j| j.joint_name == "mPelvis") {
                    for key in &mut joint.rot_keys {
                        key.rotation = key.rotation.inverse();
                    }
                }
            }
            let bound = crate::scene::anim::BoundAnim::bind(anim, &self.scene.avatar_lib.rig);
            self.scene.anims.insert(id, std::sync::Arc::new(bound));
        }
    }

    pub(super) fn standin_command(&mut self, cmd: StandInCommand) {
        self.standin_demo_clips();
        let result = match cmd {
            StandInCommand::New { follow } => self.world.new_standin(follow).map(|n| {
                self.standin_say(aurora_i18n::tr!("standin-made", number = n));
            }),
            StandInCommand::Adopt(who) => self.standin_named(&who).and_then(|n| self.adopt_standin(n)),
            StandInCommand::Release => {
                self.release_standin();
                Ok(())
            }
            StandInCommand::Delete(who) => self.standin_named(&who).and_then(|n| self.delete_standin(n)),
            StandInCommand::Hide(who) => self.standin_named(&who).and_then(|n| self.hide_standin(n, true)),
            StandInCommand::Reveal(who) => self.standin_named(&who).and_then(|n| self.hide_standin(n, false)),
            StandInCommand::Rename(who, name) => self.standin_named(&who).and_then(|n| {
                self.world.rename_standin(n, &name)?;
                self.standin_say(aurora_i18n::tr!("standin-named", number = n, name = name.as_str()));
                Ok(())
            }),
            StandInCommand::Follow(who, follow) => self.standin_named(&who).and_then(|n| self.world.set_standin_follow(n, follow)),
            StandInCommand::List => {
                let list = self.world.standin_list();
                if list.is_empty() {
                    self.standin_say(aurora_i18n::tr!("standin-none"));
                }
                for (number, follows, adopted, drawn) in list {
                    let line = self.standin_line(number, follows, adopted, drawn);
                    self.standin_say(line);
                }
                Ok(())
            }
            StandInCommand::Usage => {
                self.standin_say(aurora_i18n::tr!("standin-usage"));
                Ok(())
            }
        };
        if let Err(r) = result {
            self.standin_say(refusal(r));
        }
    }

    /// One line of `/standin list`: number, name, then every status.
    fn standin_line(&self, number: u32, follows: bool, adopted: bool, drawn: bool) -> String {
        let hidden = self.world.standin_hidden(number);
        let name = self.world.standin_name(number).unwrap_or_default();
        let (flying, away) = self.world.standin_state(number).unwrap_or_default();
        let mut words = vec![if hidden {
            aurora_i18n::tr!("standin-is-hidden").to_string()
        } else {
            aurora_i18n::tr!("standin-is-shown").to_string()
        }];
        if adopted {
            words.push(aurora_i18n::tr!("standin-is-adopted").to_string());
        }
        words.push(if follows {
            aurora_i18n::tr!("standin-follows").to_string()
        } else {
            aurora_i18n::tr!("standin-stays").to_string()
        });
        if flying {
            words.push(aurora_i18n::tr!("standin-is-flying").to_string());
        }
        match away {
            Some(metres) => {
                let metres = format!("{metres:.0}");
                words.push(aurora_i18n::tr!("standin-away", metres = metres.as_str()).to_string());
            }
            None => words.push(aurora_i18n::tr!("standin-elsewhere").to_string()),
        }
        // (not drawn here though it should be: still arriving)
        if !drawn && !hidden && away.is_some() {
            words.push(aurora_i18n::tr!("standin-not-drawn").to_string());
        }
        format!("#{number} {name} · {}", words.join(" · "))
    }

    fn standin_named(&self, who: &str) -> Result<u32, Refusal> {
        self.world.find_standin(who).ok_or(Refusal::NoSuchStandIn)
    }

    fn delete_standin(&mut self, number: u32) -> Result<(), Refusal> {
        if self.world.adopted_standin() == Some(number) {
            self.release_standin();
        }
        let name = self.world.standin_name(number).unwrap_or_default();
        self.world.remove_standin(number)?;
        self.standins.views.remove(&number);
        self.standin_say(aurora_i18n::tr!("standin-deleted", name = name.as_str()));
        Ok(())
    }

    fn hide_standin(&mut self, number: u32, hidden: bool) -> Result<(), Refusal> {
        if hidden && self.world.adopted_standin() == Some(number) {
            self.release_standin();
        }
        self.world.set_standin_hidden(number, hidden)?;
        let name = self.world.standin_name(number).unwrap_or_default();
        self.standin_say(if hidden {
            aurora_i18n::tr!("standin-hidden", name = name.as_str())
        } else {
            aurora_i18n::tr!("standin-revealed", name = name.as_str())
        });
        Ok(())
    }

    /// What is under a stand-in at `position`, object or land, up to `step`
    /// above its feet.
    pub(super) fn standin_floor(&self, position: Vec3, step: f32) -> Option<f32> {
        self.scene
            .preview_floor(&self.world, position, position.z - STAND + step)
            .or_else(|| self.world.ground_height(position))
    }

    /// A name over each drawn stand-in (not under Hide Name Tags).
    pub(super) fn standin_tags(&mut self, ctx: &egui::Context, p: &Palette, projector: &crate::ui::hud::Projector) {
        let now = std::time::Instant::now();
        let tags: Vec<(Vec3, String, bool)> = self
            .world
            .standin_tags()
            .into_iter()
            .filter_map(|(name, id, flying, adopted)| {
                let index = self.world.objects.index_of_uuid(&id)?;
                let position = crate::scene::Scene::object_transform(&self.world, index, now, 0)?.0;
                // flying, the body lies nearly level
                let lift = if flying { 0.7 } else { 1.1 };
                Some((position + Vec3::Z * lift, name, adopted))
            })
            .collect();
        crate::ui::hud::standin_tags(ctx, p, projector, &tags);
        let ppp = ctx.pixels_per_point();
        self.standins.screen = self
            .world
            .standin_tags()
            .into_iter()
            .filter_map(|(_, id, ..)| {
                let index = self.world.objects.index_of_uuid(&id)?;
                let position = crate::scene::Scene::object_transform(&self.world, index, now, 0)?.0;
                let (point, _) = projector.project(position)?;
                Some((id, (point.x * ppp, point.y * ppp)))
            })
            .collect();
    }

    pub(super) fn standin_demo_click(&mut self) {
        if let Some(at) = self.standins.click.take() {
            self.cursor_pos = at;
            self.open_context_menu();
        }
    }

    /// A right click on `id` (or on what it wears): the stand-in's menu.
    pub(super) fn standin_right_click(&mut self, id: Option<Uuid>) -> bool {
        self.standins.menu = None;
        let Some(number) = id.and_then(|id| self.world.standin_number(&id)) else {
            return false;
        };
        self.context_menu = None;
        self.standins.menu = Some((number, self.cursor_pos));
        true
    }

    fn standin_menu_do(&mut self, number: u32, action: MenuAction) {
        let result = match action {
            MenuAction::Adopt => self.adopt_standin(number),
            MenuAction::Rename => {
                let name = self.world.standin_name(number).unwrap_or_default();
                // (the default "Stand-in 3" has a space: not a name to edit)
                let text = if name.contains(' ') { String::new() } else { name };
                self.standins.rename = Some((number, text, false));
                Ok(())
            }
            MenuAction::Duplicate => self.world.duplicate_standin(number).map(|new| {
                let name = self.world.standin_name(new).unwrap_or_default();
                self.standin_say(aurora_i18n::tr!("standin-duplicated", name = name.as_str()));
            }),
            MenuAction::Release => {
                self.release_standin();
                Ok(())
            }
            MenuAction::Hide(hidden) => self.hide_standin(number, hidden),
            MenuAction::Follow(follow) => self.world.set_standin_follow(number, follow),
            MenuAction::Delete => self.delete_standin(number),
        };
        if let Err(r) = result {
            self.standin_say(refusal(r));
        }
    }

    fn standin_rename(&mut self, number: u32, name: &str) -> bool {
        match self.world.rename_standin(number, name) {
            Ok(()) => {
                self.standin_say(aurora_i18n::tr!("standin-named", number = number, name = name));
                true
            }
            Err(r) => {
                self.standin_say(refusal(r));
                false
            }
        }
    }

    /// The right click menu and the card of its Rename.
    pub(super) fn standin_windows(&mut self, ctx: &egui::Context, p: &Palette) {
        self.standin_menu_window(ctx, p);
        self.standin_rename_window(ctx, p);
    }

    fn standin_menu_window(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((number, at)) = self.standins.menu else {
            return;
        };
        let Some(name) = self.world.standin_name(number) else {
            self.standins.menu = None;
            return;
        };
        let adopted = self.world.adopted_standin() == Some(number);
        let adoptable = !adopted && self.world.can_adopt(number).is_ok();
        let hidden = self.world.standin_hidden(number);
        let follows = self.world.standin_follows(number);
        let pos = egui::pos2(at.0, at.1) / ctx.pixels_per_point();
        let mut open = true;
        let mut chosen = None;
        menu::popup_at(ctx, egui::Id::unique("standin_menu"), pos, &mut open, p, |ui| {
            menu::item_if(ui, p, "user-filled", &name, false);
            menu::separator(ui, p);
            if menu::item_if(ui, p, "user-filled", aurora_i18n::tr!("standin-menu-adopt"), adoptable) {
                chosen = Some(MenuAction::Adopt);
            }
            if menu::item(ui, p, "pencil-filled", aurora_i18n::tr!("standin-menu-rename")) {
                chosen = Some(MenuAction::Rename);
            }
            if menu::item(ui, p, "copy-filled", aurora_i18n::tr!("standin-menu-duplicate")) {
                chosen = Some(MenuAction::Duplicate);
            }
            if menu::item_if(ui, p, "logout", aurora_i18n::tr!("standin-menu-release"), adopted) {
                chosen = Some(MenuAction::Release);
            }
            if menu::check(ui, p, "eye-off", aurora_i18n::tr!("standin-menu-hide"), hidden, true) {
                chosen = Some(MenuAction::Hide(!hidden));
            }
            if menu::check(ui, p, "walk", aurora_i18n::tr!("standin-menu-follow"), follows, true) {
                chosen = Some(MenuAction::Follow(!follows));
            }
            if menu::item(ui, p, "trash-filled", aurora_i18n::tr!("standin-menu-delete")) {
                chosen = Some(MenuAction::Delete);
            }
        });
        if !open || chosen.is_some() {
            self.standins.menu = None;
        }
        if let Some(action) = chosen {
            self.standin_menu_do(number, action);
        }
    }

    fn standin_rename_window(&mut self, ctx: &egui::Context, p: &Palette) {
        let Some((number, mut text, focused)) = self.standins.rename.take() else {
            return;
        };
        if self.world.standin_name(number).is_none() {
            return;
        }
        let (mut save, mut cancel) = (false, ctx.input(|i| i.key_pressed(egui::Key::Escape)));
        egui::Area::new(egui::Id::unique("standin_rename"))
            .order(egui::Order::Foreground)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                widgets::overlay(ui, p, egui::Margin::same(14), |ui| {
                    ui.set_width(260.0);
                    ui.label(aurora_i18n::tr!("standin-menu-rename"));
                    let field = widgets::text_field(ui, true, &mut text, |b, _| {
                        egui::TextEdit::singleline(b).desired_width(f32::INFINITY).char_limit(32)
                    });
                    if !focused {
                        field.request_focus();
                    }
                    save = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.horizontal(|ui| {
                        save |= widgets::flat_button(ui, p, aurora_i18n::tr!("common-save")).clicked();
                        cancel |= widgets::flat_button(ui, p, aurora_i18n::tr!("common-cancel")).clicked();
                    });
                });
            });
        // a refused name stays in the field, to be corrected
        if !cancel && !(save && self.standin_rename(number, text.trim())) {
            self.standins.rename = Some((number, text, !save));
        }
    }

    /// Keep the camera of the stand-in we are leaving.
    fn standin_keep_view(&mut self) {
        if let Some(number) = self.standins.viewing.take()
            && let Some(position) = self.world.standin_place(number)
        {
            self.standins.views.insert(number, (self.camera.clone(), position));
        }
    }

    /// The camera of the stand-in as last left; behind it when it is new, or
    /// when a view fixed on a point was left and it has moved since.
    fn standin_take_view(&mut self, number: u32) {
        let position = self.world.standin_place(number).unwrap_or_default();
        match self.standins.views.get(&number) {
            Some((view, at)) if view.focus_on_avatar() || at.distance(position) < 2.0 => {
                self.camera = view.clone();
                self.camera.snap();
            }
            _ => self.camera.default_view(),
        }
        self.standins.viewing = Some(number);
    }

    pub(super) fn adopt_standin(&mut self, number: u32) -> Result<(), Refusal> {
        if self.world.adopted_standin() == Some(number) {
            return Ok(());
        }
        // checked first: a refusal must leave the hold and the camera alone
        self.world.can_adopt(number)?;
        // the network first: nothing of the switch reaches the region
        self.net.hold();
        if self.standins.home.is_none() {
            self.standins.home = Some(self.camera.clone());
        }
        // where the camera looked before the switch
        let looked = self.camera.forward();
        self.standin_keep_view();
        self.world.adopt_standin(number)?;
        self.standins.wait_keys = true;
        // a turn or a walk begun on one body does not go on with another
        self.selection_turn = None;
        self.autopilot = None;
        // turned to face where we looked only with "Turn toward the object I
        // select"
        if self.settings.turn_to_selected && looked.truncate().length_squared() > 1e-6 {
            self.world.agent.yaw = looked.y.atan2(looked.x);
        }
        self.standin_take_view(number);
        let name = self.world.standin_name(number).unwrap_or_default();
        self.standin_say(aurora_i18n::tr!("standin-adopted", name = name.as_str()));
        Ok(())
    }

    pub(super) fn release_standin(&mut self) {
        if let Some(number) = self.world.release_standin() {
            let name = self.world.standin_name(number).unwrap_or_default();
            self.standin_say(aurora_i18n::tr!("standin-released", name = name.as_str()));
        }
        self.standin_restore();
    }

    /// The camera and the network given back, once none is adopted.
    fn standin_restore(&mut self) {
        if self.world.adopted_standin().is_some() {
            return;
        }
        self.standin_keep_view();
        if let Some(home) = self.standins.home.take() {
            self.selection_turn = None;
            self.autopilot = None;
            self.camera = home;
            self.camera.snap();
            self.standins.wait_keys = true;
        }
        if self.net.held() {
            self.net.release_hold();
        }
    }

    /// After the keys were read, before anything moves.
    pub(super) fn standin_keys(&mut self) {
        if self.standins.wait_keys {
            if self.input == MoveInput::default() {
                self.standins.wait_keys = false;
            } else {
                self.input = MoveInput::default();
            }
        }
        self.standin_demo_input();
    }

    /// Once a frame, after the movement.
    pub(super) fn standin_frame(&mut self, dt: f32) {
        match self.world.update_standins(dt) {
            Some(Change::Released(number)) => {
                let name = self.world.standin_name(number).unwrap_or_default();
                self.standin_say(aurora_i18n::tr!("standin-released", name = name.as_str()));
            }
            Some(Change::Resume(number)) => {
                if let Err(r) = self.adopt_standin(number) {
                    self.standin_say(refusal(r));
                }
            }
            None => {}
        }
        // (a logout or a new world drops the adoption by itself)
        self.standin_restore();
        for (number, position) in self.world.unsettled_standins() {
            let floor = self.standin_floor(position, STAND + 0.5);
            self.world.settle_standin(number, floor);
        }
        for name in self.net.take_dropped() {
            if !QUIET.contains(&name.as_str()) {
                self.standin_say(aurora_i18n::tr!("standin-not-sent", action = name));
            }
        }
        self.standin_demo();
    }

    fn demo_mode() -> Option<String> {
        std::env::var("AURORA_DEMO_STANDINS").ok()
    }

    fn standin_demo_input(&mut self) {
        if !self.demo || Self::demo_mode().is_none() {
            return;
        }
        if let Some(start) = self.standins.demo.start
            && ((start + 60..start + 180).contains(&self.frame_count) || (start + 420..start + 560).contains(&self.frame_count))
            && self.world.adopted_standin().is_some()
        {
            self.input = MoveInput {
                forward: true,
                ..Default::default()
            };
        }
    }

    fn demo_check(&mut self, ok: bool, what: &str) {
        if ok {
            log::info!("demo standins: ok: {what}");
        } else {
            self.standins.demo.failures += 1;
            log::error!("demo standins: FAIL: {what}");
        }
    }

    fn standin_position(&self, number: u32) -> Option<Vec3> {
        let id = self.world.standin_id(number)?;
        let index = self.world.objects.index_of_uuid(&id)?;
        Some(self.world.objects.get(index)?.position)
    }

    /// `AURORA_DEMO_STANDINS=walk`: five are made, one is adopted, walked,
    /// seen to leave us where we are and to send nothing, then released.
    /// `=stress`: eight, adopted and released in turn for 1200 frames, then
    /// removed. Each check is logged; the last line says PASS or FAIL.
    fn standin_demo(&mut self) {
        if !self.demo {
            return;
        }
        let Some(mode) = Self::demo_mode() else {
            return;
        };
        let frame = self.frame_count;
        let stress = mode == "stress";
        let Some(start) = self.standins.demo.start else {
            if frame < 600 {
                return;
            }
            self.standin_demo_clips();
            let ours = self.world.own_agent().position;
            let objects = self.world.objects.iter().count();
            // (tried again next frame while we are not dressed and arrived)
            if self.world.new_standin(false).is_ok() {
                let count = if stress { DEMO_STRESS } else { 5 };
                let made = 1 + (1..count).filter(|_| self.world.new_standin(false).is_ok()).count();
                self.standins.demo = Demo {
                    start: Some(frame),
                    ours,
                    objects,
                    ..Demo::default()
                };
                self.demo_check(made == count, &format!("{made} of {count} stand-ins made"));
            }
            return;
        };
        let step = frame - start;
        if stress {
            self.standin_demo_stress(step);
            return;
        }
        match step {
            30 => {
                let ok = self.adopt_standin(1).is_ok();
                self.demo_check(ok && self.net.held(), "adopted, network held");
                self.standins.demo.from = self.standin_position(1).unwrap_or_default();
            }
            190 => {
                let moved = self.standin_position(1).map_or(0.0, |p| p.distance(self.standins.demo.from));
                self.demo_check(moved > 2.0, &format!("the stand-in walked {moved:.1} m"));
                let stayed = self.world.own_agent().position.distance(self.standins.demo.ours);
                self.demo_check(stayed < 0.1, &format!("our avatar moved {stayed:.2} m"));
                let keys = self.net.current_controls().control_flags & !aurora_net::control::FLY;
                self.demo_check(keys == 0, "no movement key sent");
                let before = self.net.current_controls().camera_center;
                self.demo_check(
                    before.distance(self.camera.position) > 0.5,
                    "the camera sent is not the camera used",
                );
                self.net.send(aurora_net::NetCommand::TeleportHome);
                self.demo_check(self.net.take_dropped().iter().any(|n| n == "TeleportHome"), "an action is refused");
                let at = self.world.agent.position;
                let off = self.standin_floor(at, 0.5).map_or(f32::MAX, |f| (at.z - STAND - f).abs());
                self.demo_check(off < 0.1, &format!("it stands on what is under it ({off:.2} m off)"));
                // a view of its own, to find again
                self.camera.orbit_yaw = 1.0;
            }
            230 => self.standins.demo.eye = self.camera.position,
            240 => {
                self.release_standin();
                self.demo_check(!self.net.held() && self.world.adopted_standin().is_none(), "released");
            }
            270 => {
                let named = self.world.rename_standin(2, "Rose").is_ok();
                self.demo_check(named && self.world.find_standin("rose") == Some(2), "renamed, found by name");
                let turn = std::mem::replace(&mut self.settings.turn_to_selected, false);
                let before = self
                    .world
                    .standin_id(2)
                    .and_then(|id| self.world.objects.index_of_uuid(&id))
                    .and_then(|i| self.world.objects.get(i))
                    .map(|o| o.rotation * Vec3::X);
                let ok = self.adopt_standin(2).is_ok();
                let kept = before.is_some_and(|b| ok && b.distance(self.world.agent.forward()) < 0.01);
                self.demo_check(kept, "not turned when the option is off");
                self.settings.turn_to_selected = turn;
                self.release_standin();
                let hidden = self.hide_standin(3, true).is_ok() && self.standin_position(3).is_none();
                self.demo_check(hidden, "hidden");
                let shown = self.adopt_standin(3).is_ok() && self.standin_position(3).is_some();
                self.demo_check(shown, "a hidden one adopted and shown");
                self.release_standin();
                self.demo_check(self.standin_position(3).is_none(), "hidden again once left");
                let revealed = self.hide_standin(3, false).is_ok() && self.standin_position(3).is_some();
                self.demo_check(revealed, "revealed");
                let deleted = self.delete_standin(4).is_ok() && self.world.find_standin("4").is_none();
                self.demo_check(deleted, "deleted");
                let _ = self.hide_standin(5, true);
                self.standin_command(StandInCommand::List);
            }
            285 => {
                let at = self
                    .world
                    .standin_id(2)
                    .and_then(|id| self.standins.screen.iter().find(|s| s.0 == id))
                    .map(|s| s.1);
                self.demo_check(at.is_some(), "Rose is on screen");
                // made once the frame is done: a click needs the graphics,
                // which the frame holds here
                self.standins.click = at;
            }
            295 => {
                let menu = self.standins.menu.map(|m| m.0);
                self.demo_check(menu == Some(2), &format!("a right click opens its menu ({menu:?})"));
            }
            297 => {
                self.standins.menu = None;
                self.standin_menu_do(2, MenuAction::Duplicate);
                let copy = self.world.find_standin("Rose-2");
                self.demo_check(copy.is_some(), "duplicated");
                if let Some(copy) = copy {
                    let named = self.standin_rename(copy, "Lily") && self.world.find_standin("lily") == Some(copy);
                    self.demo_check(named, "renamed");
                    self.standin_menu_do(copy, MenuAction::Follow(true));
                    self.demo_check(self.world.standin_follows(copy), "follows");
                    self.standin_menu_do(copy, MenuAction::Delete);
                    self.demo_check(self.world.find_standin("Lily").is_none(), "deleted from the menu");
                }
                // left open for a screenshot
                self.standin_menu_do(2, MenuAction::Rename);
            }
            300 => {
                let asked = self.standins.rename.take().is_some_and(|r| r.0 == 2 && r.1 == "Rose");
                self.demo_check(asked, "Rename asks for the name");
                let turn = std::mem::replace(&mut self.settings.turn_to_selected, false);
                let ok = self.adopt_standin(1).is_ok();
                self.settings.turn_to_selected = turn;
                self.demo_check(ok, "adopted again");
            }
            360 => {
                let off = self.camera.position.distance(self.standins.demo.eye);
                self.demo_check(off < 0.5, &format!("its camera view is found again ({off:.2} m off)"));
                // seen from the side, flying forward
                self.camera.orbit_yaw = std::f32::consts::FRAC_PI_2;
                self.world.agent.flying = true;
                self.world.agent.shift(Vec3::Z * 3.0);
            }
            580 => {
                self.release_standin();
                let failures = self.standins.demo.failures;
                let verdict = if failures == 0 { "PASS" } else { "FAIL" };
                log::info!("demo standins: {verdict} ({failures} failures)");
            }
            _ => {}
        }
    }

    fn standin_demo_stress(&mut self, step: u64) {
        let count = DEMO_STRESS as u64;
        if (30..1230).contains(&step) && step.is_multiple_of(8) {
            let number = 1 + (step / 8 % count) as u32;
            if step.is_multiple_of(40) {
                self.release_standin();
            } else {
                let ok = self.adopt_standin(number).is_ok();
                if !ok {
                    self.demo_check(false, &format!("adopting {number}"));
                }
            }
        } else if step == 1240 {
            self.release_standin();
            let stayed = self.world.own_agent().position.distance(self.standins.demo.ours);
            self.demo_check(stayed < 0.1, &format!("our avatar moved {stayed:.2} m"));
            for number in 1..=count as u32 {
                let ok = self.world.remove_standin(number).is_ok();
                if !ok {
                    self.demo_check(false, &format!("removing {number}"));
                }
            }
        } else if step == 1260 {
            let left = self.world.objects.iter().count();
            let before = self.standins.demo.objects;
            self.demo_check(left <= before + 2, &format!("objects: {before} before, {left} after"));
            self.demo_check(!self.net.held(), "network released");
            let failures = self.standins.demo.failures;
            let verdict = if failures == 0 { "PASS" } else { "FAIL" };
            log::info!("demo standins: {verdict} ({failures} failures)");
        }
    }
}
