// SPDX-License-Identifier: Apache-2.0

//! The faults of SPEC 6.3 and the plan that rolls them. Each kind has its own random
//! stream, so adding or removing one kind never changes what another does.

use crate::rng::SimRng;
use hw_types::batch::Batch;
use hw_types::genesis::SealedForm;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// A fault held back for at most this many later steps.
pub const HOLD_MAX_STEPS: u64 = 20;
/// The first of the streams the plan draws from, one per fault kind.
const FAULT_STREAM_BASE: u64 = 1_000_010;
/// The same for the assign faults.
const ASSIGN_FAULT_STREAM_BASE: u64 = 1_000_030;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Discard the participant's next submission before the sequencer sees it.
    Drop,
    /// Deliver it twice.
    Duplicate,
    /// Keep it and deliver it after this many later steps.
    HoldLate { steps: u64 },
    /// Withhold new batches from the participant's feed for this many batches.
    FeedDelay { batches: u64 },
    /// Discard a participant's memory and rebuild it from its batch log.
    RestartParticipant,
    /// Rebuild the sequencer from its batch log.
    RestartSequencer,
}

impl Fault {
    pub const KINDS: usize = 6;

    pub fn name(&self) -> &'static str {
        match self {
            Fault::Drop => "drop",
            Fault::Duplicate => "duplicate",
            Fault::HoldLate { .. } => "hold-late",
            Fault::FeedDelay { .. } => "feed-delay",
            Fault::RestartParticipant => "restart-participant",
            Fault::RestartSequencer => "restart-sequencer",
        }
    }

    fn index(&self) -> usize {
        match self {
            Fault::Drop => 0,
            Fault::Duplicate => 1,
            Fault::HoldLate { .. } => 2,
            Fault::FeedDelay { .. } => 3,
            Fault::RestartParticipant => 4,
            Fault::RestartSequencer => 5,
        }
    }
}

/// A fault aimed at the presentation of an `Assign` (SPEC 6.6). Drawn only where an
/// `Assign` is about to be sent, so only in a world of several domains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssignFault {
    /// The submission never reaches the sequencer.
    Dropped,
    /// It arrives twice.
    Duplicated,
    /// It is held, and the target unlinks the source before it arrives.
    DelayedPastUnlink,
    /// It is presented to a domain other than its target.
    WrongDomain,
    /// The participant is restarted from disk between its unassign and its assign.
    CrashBefore,
    /// The target's quantum day takes effect between the two.
    QuantumDayBetween,
}

impl AssignFault {
    pub const ALL: [AssignFault; 6] = [
        AssignFault::Dropped,
        AssignFault::Duplicated,
        AssignFault::DelayedPastUnlink,
        AssignFault::WrongDomain,
        AssignFault::CrashBefore,
        AssignFault::QuantumDayBetween,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            AssignFault::Dropped => "assign-dropped",
            AssignFault::Duplicated => "assign-duplicated",
            AssignFault::DelayedPastUnlink => "assign-delayed-past-unlink",
            AssignFault::WrongDomain => "assign-wrong-domain",
            AssignFault::CrashBefore => "assign-crash-between",
            AssignFault::QuantumDayBetween => "assign-quantum-day-between",
        }
    }
}

/// One rolled fault and the participant it hits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Planned {
    pub fault: Fault,
    pub participant: usize,
}

/// Rolls every fault kind independently at every step with probability `rate_ppm`.
#[derive(Clone, Debug)]
pub struct FaultPlan {
    rate_ppm: u32,
    parties: usize,
    pipeline_depth: u64,
    streams: Vec<SimRng>,
    assign_streams: Vec<SimRng>,
}

impl FaultPlan {
    pub fn new(seed: u64, rate_ppm: u32, parties: usize, pipeline_depth: u32) -> FaultPlan {
        FaultPlan {
            rate_ppm,
            parties,
            pipeline_depth: u64::from(pipeline_depth).max(1),
            streams: (0..Fault::KINDS as u64)
                .map(|k| SimRng::new(seed, FAULT_STREAM_BASE + k))
                .collect(),
            assign_streams: (0..AssignFault::ALL.len() as u64)
                .map(|k| SimRng::new(seed, ASSIGN_FAULT_STREAM_BASE + k))
                .collect(),
        }
    }

    /// The faults rolled for the next `Assign`, each kind on its own stream. The runner
    /// applies one of them.
    pub fn roll_assign(&mut self) -> Vec<AssignFault> {
        let mut fired = Vec::new();
        for (fault, rng) in AssignFault::ALL.into_iter().zip(&mut self.assign_streams) {
            if rng.chance_ppm(self.rate_ppm) {
                fired.push(fault);
            }
        }
        fired
    }

    /// The faults rolled for the next step, in kind order. A rate of zero rolls none.
    pub fn roll(&mut self) -> Vec<Planned> {
        let mut out = Vec::new();
        if self.rate_ppm == 0 || self.parties == 0 {
            return out;
        }
        for kind in 0..Fault::KINDS {
            let rng = &mut self.streams[kind];
            if !rng.chance_ppm(self.rate_ppm) {
                continue;
            }
            let participant = rng.below(self.parties as u64) as usize;
            let fault = match kind {
                0 => Fault::Drop,
                1 => Fault::Duplicate,
                2 => Fault::HoldLate {
                    steps: 1 + rng.below(HOLD_MAX_STEPS),
                },
                3 => Fault::FeedDelay {
                    batches: 1 + rng.below(self.pipeline_depth),
                },
                4 => Fault::RestartParticipant,
                _ => Fault::RestartSequencer,
            };
            debug_assert_eq!(fault.index(), kind);
            out.push(Planned { fault, participant });
        }
        out
    }
}

/// A submission kept back for later delivery.
#[derive(Clone, Debug)]
pub struct Held {
    pub release_at: u64,
    pub body: Vec<u8>,
    pub form: SealedForm,
}

/// Withholds batches above `visible` from a participant until the head reaches
/// `until_head`.
#[derive(Clone, Copy, Debug)]
pub struct FeedHold {
    pub visible: u64,
    pub until_head: u64,
}

/// What a participant's link does to the traffic that passes through it.
#[derive(Debug, Default)]
pub struct LinkControl {
    /// Faults are applied only while the gate is open: the runner opens it around a
    /// command submission, so a dropped message is always a command and never a
    /// registration or a delegation.
    pub gate: bool,
    pub armed: VecDeque<Fault>,
    pub held: Vec<Held>,
    pub feed_hold: Option<FeedHold>,
    /// The step the world is at, for scheduling a late delivery.
    pub step: u64,
    /// Faults carried out since the runner last asked.
    pub applied: Vec<Fault>,
}

pub type SharedControl = Arc<Mutex<LinkControl>>;

impl LinkControl {
    /// Keep only the batches the feed shows, lifting the hold once the head is far enough.
    pub fn filter_feed(&mut self, batches: Vec<Batch>) -> Vec<Batch> {
        let Some(hold) = self.feed_hold else {
            return batches;
        };
        let head = batches.last().map_or(0, |b| b.header.height);
        if head >= hold.until_head {
            self.feed_hold = None;
            return batches;
        }
        batches
            .into_iter()
            .filter(|b| b.header.height <= hold.visible)
            .collect()
    }
}
