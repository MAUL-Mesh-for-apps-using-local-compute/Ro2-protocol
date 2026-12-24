//! A virtual, discrete-event network: devices exchange `maul-proto`
//! messages with configurable latency and packet loss, both driven by a
//! single seeded RNG so a scenario replays identically given the same seed
//! and the same sequence of calls.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashSet};

use maul_proto::Message;
use rand::RngExt;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;

use crate::error::SimError;

/// Identifies one virtual device in a [`VirtualNetwork`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceId(pub u32);

/// Network fault configuration. Latency and loss are both sampled from the
/// network's own seeded RNG, so two [`VirtualNetwork`]s built with the same
/// seed and config, fed the same calls in the same order, behave
/// identically.
#[derive(Debug, Clone)]
pub struct NetworkConfig {
    /// Probability (0.0..=1.0) that a given message is dropped in transit.
    pub loss_rate: f64,
    /// Inclusive range of logical delivery ticks of latency applied to a
    /// message that isn't dropped.
    pub latency_ticks: (u64, u64),
    /// `None` drops a lost message for good, like a datagram. `Some(ticks)`
    /// models a reliable stream such as QUIC's: each loss delays the message
    /// by `ticks` while it is sent again. Partitions drop either way.
    pub resend_ticks: Option<u64>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            loss_rate: 0.0,
            latency_ticks: (1, 1),
            resend_ticks: None,
        }
    }
}

/// One message actually delivered to its destination (i.e. not dropped).
#[derive(Debug, Clone, PartialEq)]
pub struct Delivery {
    pub at: u64,
    pub from: DeviceId,
    pub to: DeviceId,
    pub message: Message,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NetworkStats {
    pub sent: u64,
    pub dropped: u64,
    pub delivered: u64,
}

struct Event {
    deliver_at: u64,
    seq: u64,
    from: DeviceId,
    to: DeviceId,
    message: Message,
}

impl PartialEq for Event {
    fn eq(&self, other: &Self) -> bool {
        self.deliver_at == other.deliver_at && self.seq == other.seq
    }
}
impl Eq for Event {}

impl Ord for Event {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reversed so a max-heap (`BinaryHeap`'s default) pops the
        // earliest-scheduled, then earliest-enqueued, event first.
        (other.deliver_at, other.seq).cmp(&(self.deliver_at, self.seq))
    }
}
impl PartialOrd for Event {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub struct VirtualNetwork {
    rng: ChaCha8Rng,
    config: NetworkConfig,
    clock: u64,
    next_seq: u64,
    next_device: u32,
    devices: HashSet<DeviceId>,
    queue: BinaryHeap<Event>,
    partitions: HashSet<(DeviceId, DeviceId)>,
    stats: NetworkStats,
}

impl VirtualNetwork {
    pub fn new(seed: u64, config: NetworkConfig) -> Self {
        Self {
            rng: ChaCha8Rng::seed_from_u64(seed),
            config,
            clock: 0,
            next_seq: 0,
            next_device: 0,
            devices: HashSet::new(),
            queue: BinaryHeap::new(),
            partitions: HashSet::new(),
            stats: NetworkStats::default(),
        }
    }

    pub fn register_device(&mut self) -> DeviceId {
        let id = DeviceId(self.next_device);
        self.next_device += 1;
        self.devices.insert(id);
        id
    }

    /// Blocks delivery in both directions between `a` and `b` until
    /// [`Self::heal`] is called, simulating a network partition.
    pub fn partition(&mut self, a: DeviceId, b: DeviceId) {
        self.partitions.insert((a, b));
        self.partitions.insert((b, a));
    }

    pub fn heal(&mut self, a: DeviceId, b: DeviceId) {
        self.partitions.remove(&(a, b));
        self.partitions.remove(&(b, a));
    }

    pub fn stats(&self) -> &NetworkStats {
        &self.stats
    }

    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// Enqueues `message` for delivery from `from` to `to`, subject to the
    /// network's configured loss rate, latency, and any active partition.
    pub fn send(&mut self, from: DeviceId, to: DeviceId, message: Message) -> Result<(), SimError> {
        if !self.devices.contains(&from) {
            return Err(SimError::UnknownDevice(from));
        }
        if !self.devices.contains(&to) {
            return Err(SimError::UnknownDevice(to));
        }
        self.stats.sent += 1;
        if self.partitions.contains(&(from, to)) {
            self.stats.dropped += 1;
            return Ok(());
        }
        let mut resending = 0;
        while self.rng.random_bool(self.config.loss_rate) {
            match self.config.resend_ticks {
                // A link that loses everything never gets through.
                Some(ticks) if self.config.loss_rate < 1.0 => resending += ticks,
                _ => {
                    self.stats.dropped += 1;
                    return Ok(());
                }
            }
        }
        let (min, max) = self.config.latency_ticks;
        let delay = if min >= max {
            min
        } else {
            self.rng.random_range(min..=max)
        };
        let seq = self.next_seq;
        self.next_seq += 1;
        self.queue.push(Event {
            deliver_at: self.clock + resending + delay,
            seq,
            from,
            to,
            message,
        });
        Ok(())
    }

    /// Delivers the next scheduled message, advancing the logical clock, or
    /// returns `None` if the queue is empty.
    pub fn step(&mut self) -> Option<Delivery> {
        let event = self.queue.pop()?;
        self.clock = self.clock.max(event.deliver_at);
        self.stats.delivered += 1;
        Some(Delivery {
            at: event.deliver_at,
            from: event.from,
            to: event.to,
            message: event.message,
        })
    }

    pub fn rng_mut(&mut self) -> &mut ChaCha8Rng {
        &mut self.rng
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use maul_proto::{Ping, V1};

    fn ping(nonce: &str) -> Message {
        Message::Ping(Ping {
            v: V1,
            nonce: nonce.to_string(),
        })
    }

    #[test]
    fn send_rejects_unregistered_devices() {
        let mut net = VirtualNetwork::new(1, NetworkConfig::default());
        let a = net.register_device();
        let unregistered = DeviceId(99);
        assert_eq!(
            net.send(a, unregistered, ping("x")),
            Err(SimError::UnknownDevice(unregistered))
        );
        assert_eq!(
            net.send(unregistered, a, ping("x")),
            Err(SimError::UnknownDevice(unregistered))
        );
    }

    #[test]
    fn zero_loss_delivers_every_message() {
        let mut net = VirtualNetwork::new(7, NetworkConfig::default());
        let a = net.register_device();
        let b = net.register_device();
        for i in 0..50 {
            net.send(a, b, ping(&i.to_string())).unwrap();
        }
        let mut delivered = 0;
        while net.step().is_some() {
            delivered += 1;
        }
        assert_eq!(delivered, 50);
        assert_eq!(net.stats().dropped, 0);
    }

    #[test]
    fn full_loss_drops_every_message() {
        let mut net = VirtualNetwork::new(
            7,
            NetworkConfig {
                loss_rate: 1.0,
                latency_ticks: (1, 1),
                resend_ticks: None,
            },
        );
        let a = net.register_device();
        let b = net.register_device();
        for i in 0..50 {
            net.send(a, b, ping(&i.to_string())).unwrap();
        }
        assert!(net.step().is_none());
        assert_eq!(net.stats().dropped, 50);
        assert_eq!(net.stats().delivered, 0);
    }

    #[test]
    fn a_resending_link_delays_lost_messages_instead_of_dropping_them() {
        let config = NetworkConfig {
            loss_rate: 0.5,
            latency_ticks: (1, 1),
            resend_ticks: Some(100),
        };
        let mut net = VirtualNetwork::new(7, config);
        let a = net.register_device();
        let b = net.register_device();
        for i in 0..50 {
            net.send(a, b, ping(&i.to_string())).unwrap();
        }
        let arrivals: Vec<u64> = std::iter::from_fn(|| net.step()).map(|d| d.at).collect();
        assert_eq!(arrivals.len(), 50);
        assert!(arrivals.iter().any(|at| *at > 100));

        net.partition(a, b);
        net.send(a, b, ping("cut")).unwrap();
        assert!(net.step().is_none());
    }

    #[test]
    fn partition_blocks_delivery_until_healed() {
        let mut net = VirtualNetwork::new(7, NetworkConfig::default());
        let a = net.register_device();
        let b = net.register_device();
        net.partition(a, b);
        net.send(a, b, ping("blocked")).unwrap();
        assert!(net.step().is_none(), "partitioned send must be dropped");

        net.heal(a, b);
        net.send(a, b, ping("ok")).unwrap();
        let delivery = net.step().expect("healed send must be delivered");
        assert_eq!(delivery.message, ping("ok"));
    }

    #[test]
    fn same_seed_and_calls_produce_an_identical_trace() {
        fn run() -> Vec<Delivery> {
            let mut net = VirtualNetwork::new(
                123,
                NetworkConfig {
                    loss_rate: 0.3,
                    latency_ticks: (1, 10),
                    resend_ticks: None,
                },
            );
            let a = net.register_device();
            let b = net.register_device();
            for i in 0..200 {
                net.send(a, b, ping(&i.to_string())).unwrap();
            }
            let mut trace = Vec::new();
            while let Some(delivery) = net.step() {
                trace.push(delivery);
            }
            trace
        }

        assert_eq!(run(), run());
    }
}
