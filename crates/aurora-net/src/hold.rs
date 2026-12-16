//! The hold on what leaves this viewer while the user drives a local
//! stand-in (aurora-viewer's `world/standins.rs`). Aurora's own.
//!
//! One gate for every command, deny by default: what is not named in
//! [`allowed_while_held`] is dropped and reported, so that an action nobody
//! redirected does nothing instead of acting on the logged-in avatar. The
//! avatar's controls are frozen with no movement key held.

use std::collections::BTreeSet;

use parking_lot::Mutex;

use crate::types::{AgentControls, NetCommand, control};

/// Commands that read, or upkeep what is already there: they neither move nor
/// dress the avatar, and nobody else sees them.
pub fn allowed_while_held(cmd: &NetCommand) -> bool {
    use NetCommand as C;
    matches!(
        cmd,
        C::Login { .. }
            | C::Logout
            | C::ArrivalGivenUp
            // resends the frozen controls
            | C::ForceAgentUpdate
            | C::RequestObjects { .. }
            | C::RequestNames { .. }
            | C::RequestDisplayNames { .. }
            | C::RequestMuteList { .. }
            | C::RequestGroups
            | C::RequestBalance
            | C::FetchInventoryTree { .. }
            | C::FetchInventory { .. }
            | C::InventoryItemsKnown { .. }
            | C::FetchItems { .. }
            | C::FetchAttachmentItems { .. }
            | C::FetchInventoryOrphans { .. }
            | C::FetchInventoryThumbnail { .. }
            // the baked look of what is already worn
            | C::AvatarTexturesRequest { .. }
            | C::QueryCachedBakes { .. }
            | C::RequestServerAppearance { .. }
            | C::ClearObjectCache
            | C::MapBlockRequest { .. }
            | C::MapNameRequest { .. }
            | C::MapItemRequest { .. }
            | C::ParcelInfoRequest { .. }
            | C::RegionHandleRequest { .. }
    )
}

/// The controls sent while held: standing still, looking where it looked.
/// Flight is kept, or a flying avatar would fall.
pub fn idle(mut c: AgentControls) -> AgentControls {
    c.control_flags &= control::FLY;
    c.state = 0;
    c.alt_or_ctrl = false;
    c
}

/// The command's variant name, for the report (never its contents).
fn name(cmd: &NetCommand) -> String {
    format!("{cmd:?}").chars().take_while(char::is_ascii_alphanumeric).collect()
}

#[derive(Default)]
struct State {
    held: bool,
    /// Names dropped since the hold began, and those not reported yet.
    dropped: BTreeSet<String>,
    unreported: Vec<String>,
}

#[derive(Default)]
pub struct Gate(Mutex<State>);

impl Gate {
    pub fn held(&self) -> bool {
        self.0.lock().held
    }

    /// Hold (true if it was not held already).
    pub fn hold(&self) -> bool {
        let mut s = self.0.lock();
        if s.held {
            return false;
        }
        *s = State {
            held: true,
            ..State::default()
        };
        true
    }

    pub fn release(&self) {
        *self.0.lock() = State::default();
    }

    /// Whether `cmd` may leave; a refusal is noted.
    pub fn pass(&self, cmd: &NetCommand) -> bool {
        let mut s = self.0.lock();
        if !s.held || allowed_while_held(cmd) {
            return true;
        }
        let name = name(cmd);
        if s.dropped.insert(name.clone()) {
            log::info!("stand-in adopted: {name} not sent");
            s.unreported.push(name);
        }
        false
    }

    /// The kinds of command dropped for the first time since the last call.
    pub fn take_dropped(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unreported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_gate_passes_everything() {
        let gate = Gate::default();
        assert!(gate.pass(&NetCommand::TeleportHome));
        assert!(gate.take_dropped().is_empty());
    }

    #[test]
    fn held_gate_drops_actions_once_reported_and_passes_reads() {
        let gate = Gate::default();
        assert!(gate.hold());
        assert!(!gate.hold(), "held already");
        assert!(!gate.pass(&NetCommand::TeleportHome));
        assert!(!gate.pass(&NetCommand::TeleportHome));
        assert!(gate.pass(&NetCommand::RequestGroups));
        assert_eq!(gate.take_dropped(), vec!["TeleportHome".to_owned()]);
        assert!(gate.take_dropped().is_empty());
        gate.release();
        assert!(gate.pass(&NetCommand::TeleportHome));
    }

    #[test]
    fn idle_controls_hold_no_key_but_keep_flight() {
        let moving = AgentControls {
            control_flags: control::AT_POS | control::FLY | control::YAW_POS,
            state: 4,
            alt_or_ctrl: true,
            ..AgentControls::default()
        };
        let still = idle(moving);
        assert_eq!(still.control_flags, control::FLY);
        assert_eq!((still.state, still.alt_or_ctrl), (0, false));
        assert_eq!(still.camera_center, moving.camera_center);
    }
}
