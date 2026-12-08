// SPDX-License-Identifier: Apache-2.0

//! Debug hooks, honoured only when configured (scenario S7 sets `HW_DEBUG_DROP`,
//! scenario S17 `HW_DEBUG_REASSIGN_PAUSE`).
//! This module parses the setting; the binary reads the environment and passes it in.

use hw_types::ids::DelegationId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaneSelector {
    /// The first lane to sign the named index.
    Any,
    Lane(DelegationId),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DebugHooks {
    /// Sign this submission but do not send it. Cleared once it has fired.
    pub drop: Option<(LaneSelector, u64)>,
}

impl DebugHooks {
    pub fn none() -> DebugHooks {
        DebugHooks::default()
    }

    /// Parse `<lane-id-hex>:<index>` or `*:<index>`. `None` and an empty string
    /// give no hook.
    pub fn parse(spec: Option<&str>) -> Result<DebugHooks, String> {
        let Some(spec) = spec.filter(|s| !s.is_empty()) else {
            return Ok(DebugHooks::none());
        };
        let (lane, index) = spec
            .split_once(':')
            .ok_or_else(|| format!("HW_DEBUG_DROP {spec:?}: expected <lane>:<index>"))?;
        let index: u64 = index
            .parse()
            .map_err(|_| format!("HW_DEBUG_DROP {spec:?}: bad index"))?;
        let selector = if lane == "*" {
            LaneSelector::Any
        } else {
            LaneSelector::Lane(
                DelegationId::from_hex(lane)
                    .ok_or_else(|| format!("HW_DEBUG_DROP {spec:?}: bad lane id"))?,
            )
        };
        Ok(DebugHooks {
            drop: Some((selector, index)),
        })
    }

    /// Whether signing `index` on `lane` should be held back.
    pub fn matches(&self, lane: &DelegationId, index: u64) -> bool {
        match &self.drop {
            Some((LaneSelector::Any, i)) => *i == index,
            Some((LaneSelector::Lane(l), i)) => l == lane && *i == index,
            None => false,
        }
    }

    /// The hook fires once.
    pub fn fire(&mut self) {
        self.drop = None;
    }
}

/// Parse `HW_DEBUG_REASSIGN_PAUSE` (scenario S17): `1` pauses, `0`, empty or unset does
/// not, and anything else is refused.
pub fn parse_reassign_pause(spec: Option<&str>) -> Result<bool, String> {
    match spec {
        None | Some("" | "0") => Ok(false),
        Some("1") => Ok(true),
        Some(other) => Err(format!(
            "HW_DEBUG_REASSIGN_PAUSE {other:?}: expected 1 or 0"
        )),
    }
}
