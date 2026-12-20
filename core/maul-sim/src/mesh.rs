//! Ties a [`VirtualNetwork`] to a set of [`FakeBackend`]s: delivering a
//! request to a device with a backend immediately feeds that backend's
//! reply back into the network, so running a scenario to completion is one
//! call to [`SimMesh::run_until_idle`].

use std::collections::HashMap;

use maul_proto::Message;

use crate::backend::FakeBackend;
use crate::error::SimError;
use crate::network::{Delivery, DeviceId, NetworkConfig, VirtualNetwork};

pub struct SimMesh {
    network: VirtualNetwork,
    backends: HashMap<DeviceId, Box<dyn FakeBackend>>,
    trace: Vec<Delivery>,
}

impl SimMesh {
    pub fn new(seed: u64, config: NetworkConfig) -> Self {
        Self {
            network: VirtualNetwork::new(seed, config),
            backends: HashMap::new(),
            trace: Vec::new(),
        }
    }

    pub fn register_device(&mut self) -> DeviceId {
        self.network.register_device()
    }

    pub fn register_backend(&mut self, device: DeviceId, backend: impl FakeBackend + 'static) {
        self.backends.insert(device, Box::new(backend));
    }

    pub fn partition(&mut self, a: DeviceId, b: DeviceId) {
        self.network.partition(a, b);
    }

    pub fn heal(&mut self, a: DeviceId, b: DeviceId) {
        self.network.heal(a, b);
    }

    pub fn send(&mut self, from: DeviceId, to: DeviceId, message: Message) -> Result<(), SimError> {
        self.network.send(from, to, message)
    }

    /// Drains every in-flight and backend-generated message, recording
    /// each actual delivery in order. Idempotent to call again once idle
    /// (a no-op, since the queue is already empty).
    pub fn run_until_idle(&mut self) {
        while let Some(delivery) = self.network.step() {
            let responses = self
                .backends
                .get_mut(&delivery.to)
                .map(|backend| backend.handle(self.network.rng_mut(), &delivery.message))
                .unwrap_or_default();
            for response in responses {
                self.network
                    .send(delivery.to, delivery.from, response)
                    .expect("both ends of a delivery are always registered devices");
            }
            self.trace.push(delivery);
        }
    }

    pub fn trace(&self) -> &[Delivery] {
        &self.trace
    }

    pub fn stats(&self) -> &crate::network::NetworkStats {
        self.network.stats()
    }

    pub fn clock(&self) -> u64 {
        self.network.clock()
    }
}
