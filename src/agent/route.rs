//! Which part makes a change when the window runs without administrator rights: the agent, the
//! window itself, or neither (then the window says why and changes nothing).
//!
//! - Expert tweaks (they weaken a Windows protection) are never sent to the agent; the agent
//!   refuses them anyway (`server.rs`). The window asks the user to restart it as administrator.
//! - When the agent runs as the session's user (classic UAC) its `HKCU` is the user's: every other
//!   tweak goes to the agent, recorded in the one protected ledger.
//! - When it runs under another account (Administrator Protection, or another administrator's
//!   password): machine-only tweaks go to the agent; per-user-only tweaks are made by the window
//!   itself (it has the rights for its own `HKCU`), recorded in the per-user ledger
//!   ([`crate::core::data_dir::user_ledger_path`]); mixed tweaks are refused, because neither
//!   process can write both halves to the right place.

use crate::core::risk::{TweakDefinition, WriteScope};

/// The ids of one request, split by who makes the change. Every id is in exactly one list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Route {
    /// Sent to the agent (unknown ids too: the agent refuses them and names them).
    pub agent: Vec<String>,
    /// Made by the window itself, in the per-user ledger.
    pub window: Vec<String>,
    /// Expert tweaks: not made in this mode.
    pub expert: Vec<String>,
    /// Mixed tweaks while the agent runs under another account: not made in this mode.
    pub other_profile: Vec<String>,
}

impl Route {
    /// Nothing may be changed: some ids cannot be made in this mode.
    pub fn blocked(&self) -> bool {
        !self.expert.is_empty() || !self.other_profile.is_empty()
    }
}

/// Split `ids` (see the module text). `same_profile` comes from the agent's `Hello` reply.
pub fn route(ids: &[String], tweaks: &[TweakDefinition], same_profile: bool) -> Route {
    let mut r = Route::default();
    for id in ids {
        let list = match tweaks.iter().find(|t| &t.id == id) {
            Some(t) if t.is_expert() => &mut r.expert,
            Some(_) if same_profile => &mut r.agent,
            Some(t) => match t.write_scope() {
                WriteScope::Machine => &mut r.agent,
                WriteScope::PerUser => &mut r.window,
                WriteScope::Mixed => &mut r.other_profile,
            },
            None => &mut r.agent,
        };
        if !list.contains(id) {
            list.push(id.clone());
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn expert_tweaks_never_go_to_the_agent() {
        let tweaks = crate::core::risk::load_embedded_rules();
        let expert: Vec<&str> = tweaks.iter().filter(|t| t.is_expert()).map(|t| t.id.as_str()).collect();
        assert!(!expert.is_empty());
        for same in [true, false] {
            let r = route(&ids(&expert), &tweaks, same);
            assert_eq!(r.expert, ids(&expert));
            assert!(r.agent.is_empty() && r.window.is_empty() && r.blocked());
        }
    }

    #[test]
    fn as_the_same_user_everything_else_goes_to_the_agent() {
        let tweaks = crate::core::risk::load_embedded_rules();
        let all: Vec<String> = tweaks.iter().filter(|t| !t.is_expert()).map(|t| t.id.clone()).collect();
        let r = route(&all, &tweaks, true);
        assert_eq!(r.agent, all);
        assert!(!r.blocked() && r.window.is_empty());
    }

    #[test]
    fn under_another_account_per_user_tweaks_stay_in_the_window_and_mixed_ones_are_refused() {
        let tweaks = crate::core::risk::load_embedded_rules();
        let all: Vec<String> = tweaks.iter().filter(|t| !t.is_expert()).map(|t| t.id.clone()).collect();
        let r = route(&all, &tweaks, false);
        let scope = |id: &String| tweaks.iter().find(|t| &t.id == id).unwrap().write_scope();
        assert!(!r.window.is_empty() && !r.agent.is_empty() && !r.other_profile.is_empty());
        assert!(r.window.iter().all(|id| scope(id) == WriteScope::PerUser));
        assert!(r.agent.iter().all(|id| scope(id) == WriteScope::Machine));
        assert!(r.other_profile.iter().all(|id| scope(id) == WriteScope::Mixed));
        assert_eq!(r.window.len() + r.agent.len() + r.other_profile.len(), all.len());
        assert!(r.window.contains(&"menu_show_delay".to_string()));
        // Unknown ids go to the agent, which refuses and names them; duplicates once.
        let r = route(&ids(&["nope", "nope"]), &tweaks, false);
        assert_eq!(r.agent, ids(&["nope"]));
    }
}
