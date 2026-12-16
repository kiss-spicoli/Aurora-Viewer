//! Local stand-ins: client-only copies of our avatar that the user can
//! "adopt", after which the movement keys and the camera act on the copy.
//! Aurora's own.
//!
//! A stand-in is made like a Fit lab mannequin (`mannequins.rs`): a copy in
//! `objects::PREVIEW_REGION` of our avatar and of what it wears at that
//! moment, with our shape and bakes. Nothing about it is sent to the region.
//!
//! Adopting swaps its movement state into `World::agent`, so that the input,
//! camera and interface drive it with their ordinary code. The logged-in
//! avatar's state is held aside, given back to the region's events while they
//! are applied ([`World::with_real_agent`]) and read by what draws our own
//! avatar ([`World::own_agent`]). The app holds the network while one is
//! adopted (`aurora_net::hold`).
//!
//! Each keeps its own place, heading and flight as long as the viewer runs.
//! One adopted at most; up to [`MAX_STANDINS`] present.

use std::time::Instant;

use glam::{Quat, Vec3};
use uuid::Uuid;

use super::objects::{ObjKey, PREVIEW_REGION};
use super::{PlayingAnimation, RegionHandle, World};
use crate::agent::{AgentState, MoveInput};
use crate::own_motion::{ANIM_FLY, ANIM_HOVER, ANIM_RUN, ANIM_STAND, ANIM_WALK};

pub const MAX_STANDINS: usize = 40;
/// Local ids: above the mirror's (0xFFF0_0000), the mannequins'
/// (0xFFF1_0000…) and the AO preview's (0xFFF3_0000).
const FIRST_LOCAL: u32 = 0xFFF4_0000;
const LOCALS_EACH: u32 = 0x1000;
/// Half the default body height, as `AgentState`'s own simulation.
const STAND: f32 = 0.84;
/// Higher than this over the land, it was made on a floor: it walks on that
/// height (objects are not collided with).
const PLATFORM: f32 = 1.0;

#[derive(Debug)]
pub struct StandIn {
    pub number: u32,
    pub id: Uuid,
    slot: u32,
    /// Comes with us when we teleport, else waits where it is.
    pub follows_teleport: bool,
    /// Its movement state; stale while adopted (then `World::agent`).
    agent: AgentState,
    /// The region its place is in.
    region: RegionHandle,
    /// The floor it walks on when made above the land.
    floor: Option<f32>,
    drawn: bool,
    playing: Vec<PlayingAnimation>,
    /// Where it was from us when we left, to arrive the same way.
    offset: Option<Vec3>,
}

#[derive(Debug, Default)]
pub struct StandIns {
    list: Vec<StandIn>,
    adopted: Option<u32>,
    /// The logged-in avatar's movement state, while one is adopted.
    real: Option<AgentState>,
    /// Adopted when we left on a teleport: adopted again on arrival.
    resume: Option<u32>,
    last_number: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not arrived in the world, or our avatar is not drawn yet.
    NotReady,
    Full,
    NoSuchStandIn,
    /// It waits in another region, or is not drawn yet.
    NotHere,
}

/// What [`World::update_standins`] changed that the app follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Released(u32),
    /// A follower we had adopted arrived with us.
    Resume(u32),
}

impl StandIns {
    fn position_of(&self, number: u32) -> Option<usize> {
        self.list.iter().position(|s| s.number == number)
    }

    fn by_id(&self, id: &Uuid) -> Option<&StandIn> {
        self.list.iter().find(|s| s.id == *id)
    }
}

impl World {
    pub fn is_standin(&self, id: &Uuid) -> bool {
        self.standins.by_id(id).is_some()
    }

    pub fn standin_id(&self, number: u32) -> Option<Uuid> {
        self.standins.position_of(number).map(|i| self.standins.list[i].id)
    }

    pub fn adopted_standin(&self) -> Option<u32> {
        self.standins.adopted
    }

    /// The avatar the camera and the controls are on.
    pub fn driven_id(&self) -> Uuid {
        self.standins
            .adopted
            .and_then(|n| self.standins.position_of(n))
            .map_or(self.agent_id, |i| self.standins.list[i].id)
    }

    /// The logged-in avatar's movement state, whoever is driven.
    pub fn own_agent(&self) -> &AgentState {
        self.standins.real.as_ref().unwrap_or(&self.agent)
    }

    /// Run `f` with the logged-in avatar's state in `self.agent`, for what is
    /// about it whoever is driven: the region's events and its own motion.
    pub(super) fn with_real_agent<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let Some(mut real) = self.standins.real.take() else {
            return f(self);
        };
        std::mem::swap(&mut self.agent, &mut real);
        let out = f(self);
        // (a logout inside `f` starts a new world: nothing to give back)
        if self.standins.adopted.is_some() {
            std::mem::swap(&mut self.agent, &mut real);
            self.standins.real = Some(real);
        }
        out
    }

    /// (number, follows our teleports, adopted, drawn) of each stand-in.
    pub fn standin_list(&self) -> Vec<(u32, bool, bool, bool)> {
        self.standins
            .list
            .iter()
            .map(|s| (s.number, s.follows_teleport, self.standins.adopted == Some(s.number), s.drawn))
            .collect()
    }

    fn arrived(&self) -> bool {
        !self.teleporting && self.movement_complete && self.main_region.is_some() && self.objects.index_of_uuid(&self.agent_id).is_some()
    }

    /// A new stand-in in front of whoever is driven, dressed as we are now.
    pub fn new_standin(&mut self, follows_teleport: bool) -> Result<u32, Refusal> {
        if !self.arrived() {
            return Err(Refusal::NotReady);
        }
        let Some(region) = self.main_region else {
            return Err(Refusal::NotReady);
        };
        if self.standins.list.len() >= MAX_STANDINS {
            return Err(Refusal::Full);
        }
        let slot = (0..MAX_STANDINS as u32)
            .find(|slot| self.standins.list.iter().all(|s| s.slot != *slot))
            .ok_or(Refusal::Full)?;
        let number = self.standins.last_number + 1;
        let facing = self.agent.body_rotation();
        // rows of five in front, clear of one another
        let at = Vec3::new(2.0 + (slot / 5) as f32 * 1.2, ((slot % 5) as f32 - 2.0) * 1.0, 0.0);
        let position = self.agent.position + facing * at;
        let yaw = self.agent.yaw + std::f32::consts::PI;
        let land = self.ground_height(position);
        let floor = land.filter(|land| position.z - STAND > land + PLATFORM).map(|_| position.z - STAND);
        let id = Uuid::from_u128(self.agent_id.as_u128() ^ 0x7374_616e_6469_6e00_0000_0000_0000_0000 ^ u128::from(number));
        self.standins.list.push(StandIn {
            number,
            id,
            slot,
            follows_teleport,
            agent: AgentState::standing_at(position, yaw),
            region,
            floor,
            drawn: false,
            playing: vec![PlayingAnimation::from_signal(ANIM_STAND, 1, Instant::now(), None)],
            offset: None,
        });
        self.standins.last_number = number;
        let index = self.standins.list.len() - 1;
        if !self.draw_standin(index) {
            self.standins.list.pop();
            return Err(Refusal::NotReady);
        }
        Ok(number)
    }

    fn draw_standin(&mut self, index: usize) -> bool {
        let s = &self.standins.list[index];
        let (id, first, position, rotation) = (s.id, FIRST_LOCAL + s.slot * LOCALS_EACH, s.agent.position, s.agent.body_rotation());
        let drawn = self.copy_own_avatar(id, first, position, rotation, false).is_some();
        self.standins.list[index].drawn = drawn;
        drawn
    }

    fn undraw_standin(&mut self, index: usize) {
        let s = &mut self.standins.list[index];
        if std::mem::take(&mut s.drawn) {
            let root = FIRST_LOCAL + s.slot * LOCALS_EACH;
            self.kill_objects(PREVIEW_REGION, &[root]);
        }
    }

    pub fn adopt_standin(&mut self, number: u32) -> Result<(), Refusal> {
        let index = self.standins.position_of(number).ok_or(Refusal::NoSuchStandIn)?;
        if self.standins.adopted == Some(number) {
            return Ok(());
        }
        if !self.standins.list[index].drawn {
            return Err(Refusal::NotHere);
        }
        self.release_standin();
        let driven = self.standins.list[index].agent.clone();
        self.standins.real = Some(std::mem::replace(&mut self.agent, driven));
        self.standins.adopted = Some(number);
        Ok(())
    }

    /// Back to the logged-in avatar; the stand-in stays as it was left.
    pub fn release_standin(&mut self) -> Option<u32> {
        let number = self.standins.adopted.take()?;
        if let Some(real) = self.standins.real.take() {
            let mut driven = std::mem::replace(&mut self.agent, real);
            if let Some(index) = self.standins.position_of(number) {
                driven.velocity = Vec3::ZERO;
                driven.reset_motion();
                self.standins.list[index].agent = driven;
                self.set_standin_animation(index, ANIM_STAND);
                self.place_standin(index);
            }
        }
        Some(number)
    }

    pub fn remove_standin(&mut self, number: u32) -> Result<(), Refusal> {
        let index = self.standins.position_of(number).ok_or(Refusal::NoSuchStandIn)?;
        if self.standins.adopted == Some(number) {
            self.release_standin();
        }
        self.undraw_standin(index);
        self.standins.list.remove(index);
        if self.standins.resume == Some(number) {
            self.standins.resume = None;
        }
        Ok(())
    }

    pub fn set_standin_follow(&mut self, number: u32, follows: bool) -> Result<(), Refusal> {
        let index = self.standins.position_of(number).ok_or(Refusal::NoSuchStandIn)?;
        self.standins.list[index].follows_teleport = follows;
        Ok(())
    }

    /// Walk and fly the adopted stand-in by the keys: there is no simulator
    /// for it. It follows the land, not objects.
    pub fn drive_standin(&mut self, input: &MoveInput, mouselook: bool, dt: f32, automatic_land: bool) {
        let Some(index) = self.standins.adopted.and_then(|n| self.standins.position_of(n)) else {
            return;
        };
        let floor = self.standins.list[index].floor;
        let ground = self
            .ground_height(self.agent.position)
            .map(|land| floor.map_or(land, |f| f.max(land)));
        self.agent.simulate_locally(input, mouselook, ground, dt, automatic_land);
        self.agent.position = self.agent.server_pos;
        let speed = self.agent.velocity.truncate().length();
        let animation = match (self.agent.flying, speed) {
            (true, s) if s > 0.5 => ANIM_FLY,
            (true, _) => ANIM_HOVER,
            (false, s) if s > 4.0 => ANIM_RUN,
            (false, s) if s > 0.1 => ANIM_WALK,
            _ => ANIM_STAND,
        };
        self.set_standin_animation(index, animation);
    }

    fn set_standin_animation(&mut self, index: usize, animation: Uuid) {
        let playing = &mut self.standins.list[index].playing;
        if playing.first().is_none_or(|a| a.id != animation) {
            *playing = vec![PlayingAnimation::from_signal(animation, 1, Instant::now(), None)];
        }
    }

    /// Put a drawn stand-in's avatar where its state has it.
    fn place_standin(&mut self, index: usize) {
        let s = &self.standins.list[index];
        if !s.drawn {
            return;
        }
        let state = if self.standins.adopted == Some(s.number) {
            &self.agent
        } else {
            &s.agent
        };
        let (position, rotation): (Vec3, Quat) = (state.position, state.body_rotation());
        let key = ObjKey {
            region: PREVIEW_REGION,
            local_id: FIRST_LOCAL + s.slot * LOCALS_EACH,
        };
        let Some(object) = self.objects.index_of(&key) else {
            // gone under us (a region reset): drawn again next frame
            self.standins.list[index].drawn = false;
            return;
        };
        let moved = self
            .objects
            .get(object)
            .is_some_and(|o| o.position != position || o.rotation != rotation);
        if moved && let Some(o) = self.objects.get_mut(object) {
            o.position = position;
            o.rotation = rotation;
        }
    }

    pub(super) fn standin_animations(&self, id: &Uuid) -> Option<&[PlayingAnimation]> {
        self.standins.by_id(id).map(|s| s.playing.as_slice())
    }

    /// Once a frame: move what is drawn, keep the logged-in avatar's own
    /// motion going while another is driven, and carry out what a teleport or
    /// a change of region does to each.
    pub fn update_standins(&mut self, dt: f32) -> Option<Change> {
        if self.standins.list.is_empty() {
            return None;
        }
        if self.standins.adopted.is_some() {
            self.with_real_agent(|w| w.agent.update(&MoveInput::default(), false, dt, 4.0));
        }
        let arrived = self.arrived();
        let main = self.main_region;
        let adopted = self.standins.adopted;
        let gone = self
            .standins
            .list
            .iter()
            .any(|s| Some(s.number) == adopted && (!arrived || Some(s.region) != main));
        if let Some(number) = adopted.filter(|_| gone) {
            self.release_standin();
            if self.standins.list.iter().any(|s| s.number == number && s.follows_teleport) {
                self.standins.resume = Some(number);
            }
            return Some(Change::Released(number));
        }
        let ours = self.own_agent().position;
        for index in 0..self.standins.list.len() {
            let s = &self.standins.list[index];
            let here = Some(s.region) == main;
            if !arrived || !here {
                if s.drawn {
                    // (our place still the one we left: the region changes
                    // before it does)
                    let offset = s.agent.position - ours;
                    self.standins.list[index].offset = Some(offset);
                    self.undraw_standin(index);
                }
                if !arrived || !self.standins.list[index].follows_teleport {
                    continue;
                }
            }
            let s = &mut self.standins.list[index];
            if !s.drawn
                && s.follows_teleport
                && let Some(offset) = s.offset.take()
            {
                let position = ours + offset;
                let (yaw, flying) = (s.agent.yaw, s.agent.flying);
                s.agent = AgentState::standing_at(position, yaw);
                s.agent.flying = flying;
                s.floor = Some(position.z - STAND);
                if let Some(region) = main {
                    s.region = region;
                }
            }
            if self.standins.list[index].drawn {
                self.place_standin(index);
            } else {
                self.draw_standin(index);
            }
        }
        if arrived
            && let Some(number) = self.standins.resume
            && self.standins.list.iter().any(|s| s.number == number && s.drawn)
        {
            self.standins.resume = None;
            return Some(Change::Resume(number));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    const HAT: u32 = 70_001;
    const MANY: usize = 8;

    /// The demo's avatar with a hat, arrived.
    fn world() -> World {
        let mut world = World::new(Arc::new(crate::scene::avatar::AvatarLibrary::load()));
        let me = Uuid::from_u128(0xA0E0_A6E1_0000_0000_0000_0000_0000_0001);
        world.agent_id = me;
        let (handle, avatar) = crate::demo::events()
            .into_iter()
            .find_map(|ev| match ev {
                aurora_net::NetEvent::ObjectUpdates { handle, objects } => {
                    objects.into_iter().find(|o| o.full_id == me).map(|o| (handle, o))
                }
                _ => None,
            })
            .expect("demo contains our avatar");
        world.main_region = Some(handle);
        world.ensure_region(handle, (256, 256));
        let mut hat = avatar.clone();
        hat.pcode = 9;
        hat.local_id = HAT;
        hat.full_id = Uuid::from_u128(u128::from(HAT));
        hat.parent_id = avatar.local_id;
        hat.state = 2 << 4;
        hat.position = Vec3::ZERO;
        world.apply(aurora_net::NetEvent::ObjectUpdates {
            handle,
            objects: vec![avatar, hat],
        });
        world.agent = AgentState::standing_at(Vec3::new(128.0, 128.0, 25.0), 0.0);
        world.movement_complete = true;
        world
    }

    fn walk() -> MoveInput {
        MoveInput {
            forward: true,
            ..Default::default()
        }
    }

    fn at(world: &World, number: u32) -> Vec3 {
        let id = world.standins.list[world.standins.position_of(number).expect("listed")].id;
        let idx = world.objects.index_of_uuid(&id).expect("drawn");
        world.objects.get(idx).expect("object").position
    }

    #[test]
    fn a_standin_is_a_local_copy_wearing_what_we_wear() {
        let mut w = world();
        let n = w.new_standin(false).expect("made");
        let id = w.standins.list[0].id;
        assert!(w.is_standin(&id) && w.is_local_copy(&id));
        let idx = w.objects.index_of_uuid(&id).expect("drawn");
        let o = w.objects.get(idx).expect("object");
        assert!(o.is_avatar() && o.is_client_preview());
        assert_eq!(w.objects.children_of(&o.key).len(), 1, "the hat");
        assert_eq!(w.appearance_of(&id), w.agent_id);
        assert_eq!(w.standin_list(), vec![(n, false, false, true)]);
    }

    #[test]
    fn adopted_keys_move_the_standin_and_not_us() {
        let mut w = world();
        let ours = w.agent.position;
        let n = w.new_standin(false).expect("made");
        let before = at(&w, n);
        w.adopt_standin(n).expect("adopted");
        assert_eq!(w.driven_id(), w.standins.list[0].id);
        assert_eq!(w.own_agent().position, ours);
        for _ in 0..30 {
            w.drive_standin(&walk(), false, 0.033, true);
            assert_eq!(w.update_standins(0.033), None);
        }
        assert!(at(&w, n).distance(before) > 2.0, "walked {}", at(&w, n).distance(before));
        assert_eq!(w.animations_of(&w.driven_id())[0].id, ANIM_WALK);
        assert_eq!(w.own_agent().position, ours, "we did not move");
        let left = at(&w, n);
        assert_eq!(w.release_standin(), Some(n));
        assert_eq!(w.agent.position, ours);
        assert_eq!(w.driven_id(), w.agent_id);
        assert!(at(&w, n).distance(left) < 0.01, "it stays where it was left");
        // and it is found there again
        w.adopt_standin(n).expect("adopted again");
        assert!(w.agent.position.distance(left) < 0.01);
    }

    #[test]
    fn events_reach_the_logged_in_state_while_another_is_driven() {
        let mut w = world();
        let n = w.new_standin(false).expect("made");
        w.adopt_standin(n).expect("adopted");
        let driven = w.agent.position;
        w.with_real_agent(|w| w.agent.position = Vec3::new(10.0, 20.0, 30.0));
        assert_eq!(w.agent.position, driven, "the stand-in is untouched");
        assert_eq!(w.own_agent().position, Vec3::new(10.0, 20.0, 30.0));
    }

    #[test]
    fn one_adopted_at_a_time_and_many_present() {
        let mut w = world();
        let numbers: Vec<u32> = (0..MANY).map(|_| w.new_standin(false).expect("made")).collect();
        w.adopt_standin(numbers[0]).expect("first");
        w.adopt_standin(numbers[1]).expect("second");
        assert_eq!(w.standin_list().iter().filter(|s| s.2).count(), 1);
        assert_eq!(w.adopt_standin(9999), Err(Refusal::NoSuchStandIn));
    }

    #[test]
    fn no_more_than_the_limit_are_made() {
        let mut w = world();
        let region = w.main_region.expect("region");
        // placeholders: the limit counts entries, no need to draw them
        w.standins.list = (0..MAX_STANDINS as u32)
            .map(|slot| StandIn {
                number: slot + 1,
                id: Uuid::from_u128(u128::from(slot + 1)),
                slot,
                follows_teleport: false,
                agent: AgentState::default(),
                region,
                floor: None,
                drawn: false,
                playing: Vec::new(),
                offset: None,
            })
            .collect();
        assert_eq!(w.new_standin(false), Err(Refusal::Full));
    }

    #[test]
    fn adopting_and_releasing_many_times_keeps_every_place_and_leaks_nothing() {
        let mut w = world();
        let ours = w.agent.position;
        let numbers: Vec<u32> = (0..MANY).map(|_| w.new_standin(false).expect("made")).collect();
        let objects = w.objects.iter().count();
        for cycle in 0..500 {
            let n = numbers[cycle * 7 % numbers.len()];
            w.adopt_standin(n).expect("adopted");
            w.drive_standin(&walk(), false, 0.02, true);
            w.update_standins(0.02);
            assert!(w.agent.position.is_finite());
            if cycle % 3 == 0 {
                w.release_standin();
            }
        }
        w.release_standin();
        assert_eq!(w.agent.position, ours);
        assert_eq!(w.objects.iter().count(), objects);
        for n in numbers {
            w.remove_standin(n).expect("removed");
        }
        assert_eq!(w.objects.iter().count(), 2, "our avatar and its hat");
    }

    #[test]
    fn a_teleport_releases_and_only_followers_come_along() {
        let mut w = world();
        let follower = w.new_standin(true).expect("made");
        let stayer = w.new_standin(false).expect("made");
        w.adopt_standin(follower).expect("adopted");
        w.teleporting = true;
        assert_eq!(w.update_standins(0.02), Some(Change::Released(follower)));
        w.update_standins(0.02);
        assert!(w.standin_list().iter().all(|s| !s.3), "none drawn on the way");
        // arrived elsewhere
        let home = w.main_region.expect("region");
        w.main_region = Some(home + 1);
        w.agent = AgentState::standing_at(Vec3::new(40.0, 40.0, 25.0), 0.0);
        w.teleporting = false;
        // (our avatar is drawn again under the new region)
        assert_eq!(w.update_standins(0.02), Some(Change::Resume(follower)));
        let drawn: Vec<bool> = w.standin_list().iter().map(|s| s.3).collect();
        assert_eq!(drawn, vec![true, false]);
        assert!(at(&w, follower).distance(Vec3::new(40.0, 40.0, 25.0)) < 6.0);
        assert_eq!(w.adopt_standin(stayer), Err(Refusal::NotHere));
        // back where it was left
        w.main_region = Some(home);
        w.update_standins(0.02);
        assert!(w.standin_list().iter().all(|s| s.3));
    }

    #[test]
    fn nothing_is_made_before_we_have_arrived() {
        let mut w = world();
        w.movement_complete = false;
        assert_eq!(w.new_standin(false), Err(Refusal::NotReady));
    }
}
