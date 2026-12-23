//! Order and conflicts of a batch of tweaks: Dijkstra's shortest path gives the order in which they
//! are applied, Raven decides which one stays when two exclude each other.

pub mod dijkstra;
pub mod raven;

pub use dijkstra::{DijkstraScheduler, ExecutionOrder, ExecutionStep};
pub use raven::{ConflictResolution, RavenEngine, TweakCriteria};
