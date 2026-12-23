//! Guest-lane isolation for the hub's scheduler, per `ARCHITECTURE.md` §7:
//! "a separate lane and quota for guest passes (no tools, can't starve the
//! owner's lane)".

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lane {
    Owner,
    Guest,
}

/// Concurrency admission across the owner and guest lanes, both drawing
/// from one backend's total concurrency budget. The guest lane's own cap
/// (`guest_concurrency`) is always enforced, so the owner lane keeps at
/// least `total_concurrency - guest_concurrency` slots that guest traffic
/// can never consume.
#[derive(Debug, Clone)]
pub struct LaneScheduler {
    total_concurrency: u32,
    guest_concurrency: u32,
    owner_active: u32,
    guest_active: u32,
}

impl LaneScheduler {
    pub fn new(total_concurrency: u32, guest_concurrency: u32) -> Self {
        Self {
            total_concurrency,
            guest_concurrency: guest_concurrency.min(total_concurrency),
            owner_active: 0,
            guest_active: 0,
        }
    }

    /// Tries to admit one request on `lane`; `true` means a slot was
    /// reserved and must later be released via [`Self::release`].
    pub fn try_admit(&mut self, lane: Lane) -> bool {
        let total_active = self.owner_active + self.guest_active;
        match lane {
            Lane::Guest => {
                if self.guest_active < self.guest_concurrency
                    && total_active < self.total_concurrency
                {
                    self.guest_active += 1;
                    true
                } else {
                    false
                }
            }
            Lane::Owner => {
                if total_active < self.total_concurrency {
                    self.owner_active += 1;
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn release(&mut self, lane: Lane) {
        match lane {
            Lane::Guest => self.guest_active = self.guest_active.saturating_sub(1),
            Lane::Owner => self.owner_active = self.owner_active.saturating_sub(1),
        }
    }

    pub fn owner_active(&self) -> u32 {
        self.owner_active
    }

    pub fn guest_active(&self) -> u32 {
        self.guest_active
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn guest_lane_never_exceeds_its_reserved_concurrency() {
        let mut lanes = LaneScheduler::new(4, 1);
        assert!(lanes.try_admit(Lane::Guest));
        assert!(!lanes.try_admit(Lane::Guest), "guest cap is 1");
        assert!(lanes.try_admit(Lane::Owner));
        assert!(lanes.try_admit(Lane::Owner));
        assert!(lanes.try_admit(Lane::Owner));
        // Total concurrency (4) is now fully consumed (1 guest + 3 owner).
        assert!(!lanes.try_admit(Lane::Owner));
    }

    proptest! {
        #[test]
        fn guest_traffic_can_never_deny_the_owners_reserved_slots(
            total in 2u32..10,
            guest_cap_raw in 0u32..10,
            ops in prop::collection::vec(0u8..3, 0..200),
        ) {
            // Leave at least one slot reserved for the owner lane.
            let guest_cap = guest_cap_raw.min(total - 1);
            let mut lanes = LaneScheduler::new(total, guest_cap);
            let owner_reserved = total - guest_cap;
            let mut guest_held = 0u32;

            for op in ops {
                match op {
                    0 => {
                        // Guest hammers for a slot — never exceeds its cap.
                        if lanes.try_admit(Lane::Guest) {
                            guest_held += 1;
                        }
                        prop_assert!(lanes.guest_active() <= guest_cap);
                    }
                    1 if guest_held > 0 => {
                        lanes.release(Lane::Guest);
                        guest_held -= 1;
                    }
                    _ => {
                        // However saturated the guest lane is, the owner
                        // lane must still be able to fill its reserved
                        // slots: guest_active can never exceed guest_cap,
                        // so while owner_active is below the reservation,
                        // admission can never fail.
                        if lanes.owner_active() < owner_reserved {
                            prop_assert!(lanes.try_admit(Lane::Owner));
                            lanes.release(Lane::Owner);
                        }
                    }
                }
            }
        }
    }
}
