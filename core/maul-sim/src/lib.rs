//! Simulated mesh for deterministic tests, per `GATES.md`'s G1.5: virtual
//! devices, fake backends, and network faults (latency, loss, partitions)
//! driven by one seeded RNG, so a scenario replays identically given the
//! same seed.

pub mod backend;
pub mod error;
pub mod mesh;
pub mod network;

pub use backend::{FakeBackend, ScriptedBackend};
pub use error::SimError;
pub use mesh::SimMesh;
pub use network::{Delivery, DeviceId, NetworkConfig, NetworkStats, VirtualNetwork};

#[cfg(test)]
mod tests {
    #[test]
    fn crate_compiles() {}
}
