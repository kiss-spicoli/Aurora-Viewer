//! Adopting a local stand-in (`world/standins.rs`): the `/standin` chat
//! command, the camera and the network hold that go with it, and the offline
//! scenario `AURORA_DEMO_STANDINS`. Aurora's own.

use glam::Vec3;

use super::App;
use crate::agent::MoveInput;
use crate::cmdline::StandInCommand;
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

#[derive(Default)]
pub(super) struct StandInSession {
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
        Refusal::Hidden => aurora_i18n::tr!("standin-hidden-refusal"),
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
                    let hidden = self.world.standin_hidden(number);
                    let mut line = format!("{number}: {}", self.world.standin_name(number).unwrap_or_default());
                    for (on, word) in [
                        (adopted, aurora_i18n::tr!("standin-is-adopted")),
                        (follows, aurora_i18n::tr!("standin-follows")),
                        (hidden, aurora_i18n::tr!("standin-is-hidden")),
                        (!drawn && !hidden, aurora_i18n::tr!("standin-elsewhere")),
                    ] {
                        if on {
                            line.push_str(" · ");
                            line.push_str(word);
                        }
                    }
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
    pub(super) fn standin_tags(&self, ctx: &egui::Context, projector: &crate::ui::hud::Projector) {
        let now = std::time::Instant::now();
        let tags: Vec<(Vec3, String)> = self
            .world
            .standin_tags()
            .into_iter()
            .filter_map(|(name, id, flying)| {
                let index = self.world.objects.index_of_uuid(&id)?;
                let position = crate::scene::Scene::object_transform(&self.world, index, now, 0)?.0;
                // flying, the body lies nearly level
                let lift = if flying { 0.7 } else { 1.1 };
                Some((position + Vec3::Z * lift, name))
            })
            .collect();
        crate::ui::hud::standin_tags(ctx, projector, &tags);
    }

    /// Keep the camera of the stand-in we are leaving.
    fn standin_keep_view(&mut self) {
        if let Some(number) = self.standins.viewing.take()
            && let Some(position) = self.standin_position(number)
        {
            self.standins.views.insert(number, (self.camera.clone(), position));
        }
    }

    /// The camera of the stand-in as last left; behind it when it is new, or
    /// when a view fixed on a point was left and it has moved since.
    fn standin_take_view(&mut self, number: u32) {
        let position = self.standin_position(number).unwrap_or_default();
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
        let drawn = self.world.standin_list().into_iter().find(|s| s.0 == number);
        if self.world.standin_hidden(number) {
            return Err(Refusal::Hidden);
        }
        match drawn {
            None => return Err(Refusal::NoSuchStandIn),
            Some((_, _, _, false)) => return Err(Refusal::NotHere),
            Some(_) => {}
        }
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
                let revealed = self.hide_standin(3, false).is_ok() && self.standin_position(3).is_some();
                self.demo_check(revealed, "revealed");
                let deleted = self.delete_standin(4).is_ok() && self.world.find_standin("4").is_none();
                self.demo_check(deleted, "deleted");
            }
            300 => {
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
