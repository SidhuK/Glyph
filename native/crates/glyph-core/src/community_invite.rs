use serde::Serialize;
use serde_json::{json, Value};

use crate::app_core::Core;
use crate::settings::settings_load_for_window;

const STATE_KEY: &str = "community.inviteState";
const STATE_VERSION: u64 = 1;
const DAY_MS: i64 = 24 * 60 * 60 * 1_000;
const FIRST_INVITE_AFTER_MS: i64 = 3 * DAY_MS;
const REPEAT_INVITE_AFTER_MS: i64 = 30 * DAY_MS;
const MAX_INVITES: u64 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommunityAction {
    Starred,
    Joined,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityInviteState {
    pub first_seen_at: Option<i64>,
    pub last_shown_at: Option<i64>,
    pub times_shown: u64,
    pub starred: bool,
    pub joined: bool,
}

impl CommunityInviteState {
    fn from_value(value: Option<&Value>) -> Self {
        let Some(value) = value.filter(|value| value["version"] == STATE_VERSION) else {
            return Self::default();
        };
        let millis = |key: &str| value[key].as_f64().map(|millis| millis as i64);
        Self {
            first_seen_at: millis("firstSeenAt"),
            last_shown_at: millis("lastShownAt"),
            times_shown: value["timesShown"].as_f64().unwrap_or(0.0).max(0.0) as u64,
            starred: value["starred"] == true,
            joined: value["joined"] == true,
        }
    }

    fn to_value(&self) -> Value {
        json!({
            "version": STATE_VERSION,
            "firstSeenAt": self.first_seen_at,
            "lastShownAt": self.last_shown_at,
            "timesShown": self.times_shown,
            "starred": self.starred,
            "joined": self.joined,
        })
    }

    pub fn is_due(&self, now: i64) -> bool {
        let has_settled_in = self
            .first_seen_at
            .is_some_and(|first| now - first >= FIRST_INVITE_AFTER_MS);
        let was_shown_recently = self
            .last_shown_at
            .is_some_and(|last| now - last < REPEAT_INVITE_AFTER_MS);
        has_settled_in
            && !was_shown_recently
            && !(self.starred && self.joined)
            && self.times_shown < MAX_INVITES
    }
}

fn update_state<T>(
    core: &Core,
    update: impl FnOnce(&mut CommunityInviteState) -> T,
) -> Result<T, String> {
    core.settings().update(|entries| {
        let mut state = CommunityInviteState::from_value(entries.get(STATE_KEY));
        let result = update(&mut state);
        entries.insert(STATE_KEY.to_string(), state.to_value());
        Ok(result)
    })
}

pub fn community_invite_state(core: &Core) -> CommunityInviteState {
    CommunityInviteState::from_value(core.settings().get(STATE_KEY).as_ref())
}

pub fn community_invite_claim(core: &Core, window: &str, now: i64) -> Result<bool, String> {
    let is_enabled = settings_load_for_window(core, window).ui.community_invite;
    update_state(core, |state| {
        state.first_seen_at.get_or_insert(now);
        let is_shown = is_enabled && state.is_due(now);
        if is_shown {
            state.last_shown_at = Some(now);
            state.times_shown += 1;
        }
        is_shown
    })
}

pub fn community_action_record(
    core: &Core,
    action: CommunityAction,
) -> Result<CommunityInviteState, String> {
    update_state(core, |state| {
        match action {
            CommunityAction::Starred => state.starred = true,
            CommunityAction::Joined => state.joined = true,
        }
        state.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::TestCore;

    const START: i64 = 1_700_000_000_000;

    #[test]
    fn invites_after_three_days_then_once_more_a_month_later() {
        let core = TestCore::new();
        let claim = |days: i64| community_invite_claim(&core, "main", START + days * DAY_MS);
        assert_eq!(claim(0), Ok(false));
        assert_eq!(claim(2), Ok(false));
        assert_eq!(claim(3), Ok(true));
        assert_eq!(claim(4), Ok(false));
        assert_eq!(claim(33), Ok(true));
        assert_eq!(claim(90), Ok(false));
        assert_eq!(community_invite_state(&core).times_shown, 2);
    }

    #[test]
    fn stops_once_starred_and_joined() {
        let core = TestCore::new();
        community_action_record(&core, CommunityAction::Starred).unwrap();
        let state = community_action_record(&core, CommunityAction::Joined).unwrap();
        assert!(state.starred && state.joined);
        let due = CommunityInviteState {
            first_seen_at: Some(START),
            ..Default::default()
        };
        assert!(due.is_due(START + 3 * DAY_MS));
        let done = CommunityInviteState {
            starred: true,
            joined: true,
            ..due
        };
        assert!(!done.is_due(START + 3 * DAY_MS));
    }
}
