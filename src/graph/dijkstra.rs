//! Dijkstra's Shortest-Path & Topological Execution Scheduler for WinBlast0 1.0.
//!
//! Computes the optimal, lowest-disruption sequence for applying or rolling back
//! staged tweaks while strictly honoring prerequisite dependencies and grouping
//! operations to minimize service restarts and system reboot prompts.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};

/// A single scheduled execution step in the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionStep {
    /// Tweak unique identifier.
    pub tweak_id: String,
    /// Priority order index (0 is executed first).
    pub sequence_index: usize,
    /// Cumulative disruption cost to reach this step.
    pub cumulative_cost: u32,
    /// Whether this tweak necessitates a system reboot.
    pub requires_reboot: bool,
    /// Whether this tweak touches Windows services.
    pub touches_services: bool,
}

/// The calculated optimal execution order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecutionOrder {
    /// Ordered steps to execute sequentially.
    pub steps: Vec<ExecutionStep>,
    /// Total disruption cost of the entire plan.
    pub total_cost: u32,
    /// Number of reboot-requiring tweaks included.
    pub total_reboots_required: usize,
    /// List of any cyclic dependencies that were detected and resolved.
    pub resolved_cycles: Vec<(String, String)>,
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct NodeCost {
    cost: u32,
    node_idx: usize,
}

impl Ord for NodeCost {
    fn cmp(&self, other: &Self) -> Ordering {
        // Min-heap for Dijkstra: lower cost has higher priority
        other
            .cost
            .cmp(&self.cost)
            // Same cost: catalog order.
            .then_with(|| other.node_idx.cmp(&self.node_idx))
    }
}

impl PartialOrd for NodeCost {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Dijkstra-based scheduler for tweak execution plans.
#[derive(Debug, Default)]
pub struct DijkstraScheduler;

impl DijkstraScheduler {
    pub fn new() -> Self {
        Self
    }

    /// Calculate the optimal execution sequence for a set of target tweak IDs,
    /// taking into account dependencies, service impacts, and reboot penalties.
    ///
    /// # Arguments
    /// * `all_tweaks` - Catalog of all available tweaks with metadata, prerequisites, and reversibility.
    /// * `staged_ids` - The subset of tweak IDs chosen for application.
    pub fn schedule_execution<'a, I>(&self, all_tweaks: I, staged_ids: &[String]) -> ExecutionOrder
    where
        I: IntoIterator<Item = (&'a str, &'a [String], bool, bool)>, // (id, prerequisites, requires_reboot, touches_services)
    {
        let staged_set: HashSet<&str> = staged_ids.iter().map(|s| s.as_str()).collect();
        if staged_set.is_empty() {
            return ExecutionOrder {
                steps: Vec::new(),
                total_cost: 0,
                total_reboots_required: 0,
                resolved_cycles: Vec::new(),
            };
        }

        // 1. Build lookup tables for nodes with pre-allocated capacity
        let staged_cap = staged_set.len();
        let mut id_to_idx: HashMap<&str, usize> = HashMap::with_capacity(staged_cap);
        let mut idx_to_id: Vec<&str> = Vec::with_capacity(staged_cap);
        let mut reboot_flags: Vec<bool> = Vec::with_capacity(staged_cap);
        let mut service_flags: Vec<bool> = Vec::with_capacity(staged_cap);
        let mut raw_prereqs: Vec<&'a [String]> = Vec::with_capacity(staged_cap);

        for (id, prereqs, reboot, services) in all_tweaks {
            if staged_set.contains(id) {
                let idx = idx_to_id.len();
                id_to_idx.insert(id, idx);
                idx_to_id.push(id);
                reboot_flags.push(reboot);
                service_flags.push(services);
                raw_prereqs.push(prereqs);
            }
        }

        let n = idx_to_id.len();
        let mut prereqs_map: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut in_degrees = vec![0usize; n];
        let mut adj_list: Vec<Vec<usize>> = vec![Vec::new(); n];

        for (u, prereqs) in raw_prereqs.iter().enumerate() {
            for p in *prereqs {
                if let Some(&v) = id_to_idx.get(p.as_str()) {
                    // v is a prerequisite of u (v must be applied before u)
                    adj_list[v].push(u);
                    in_degrees[u] += 1;
                    prereqs_map[u].push(v);
                }
            }
        }

        // 2. Dijkstra-Weighted Priority Scheduling
        // Cost weights:
        // - Base registry action: 1
        // - Service manipulation: 3
        // - Reboot requirement: 10
        // Lower cost tweaks with 0 unmet prerequisites are chosen first.
        let cost_of = |i: usize| 1 + if service_flags[i] { 3 } else { 0 } + if reboot_flags[i] { 10 } else { 0 };
        let mut heap = BinaryHeap::with_capacity(n);
        let mut executed = vec![false; n];
        let mut scheduled_steps = Vec::with_capacity(n);
        let mut resolved_cycles = Vec::new();
        let mut current_cost = 0u32;
        let mut total_reboots = 0;

        for (i, &deg) in in_degrees.iter().enumerate() {
            if deg == 0 {
                heap.push(NodeCost { cost: cost_of(i), node_idx: i });
            }
        }

        while scheduled_steps.len() < n {
            let Some(NodeCost { cost, node_idx }) = heap.pop() else {
                // Everything left waits for something: there is a cycle. Follow unmet
                // prerequisites until a node repeats, then start the cheapest node of that cycle.
                // Nodes that only depend on the cycle keep their order.
                let Some(mut at) = (0..n).find(|&i| !executed[i]) else { break };
                let mut path = Vec::new();
                let mut place = vec![usize::MAX; n];
                while place[at] == usize::MAX {
                    place[at] = path.len();
                    path.push(at);
                    match prereqs_map[at].iter().find(|&&p| !executed[p]) {
                        Some(&p) => at = p,
                        None => break,
                    }
                }
                let cycle = &path[place[at]..];
                let start = cycle.iter().copied().min_by_key(|&i| (cost_of(i), i)).unwrap_or(at);
                for &p in prereqs_map[start].iter().filter(|&&p| !executed[p]) {
                    resolved_cycles.push((idx_to_id[p].to_string(), idx_to_id[start].to_string()));
                }
                in_degrees[start] = 0;
                heap.push(NodeCost { cost: cost_of(start), node_idx: start });
                continue;
            };
            if std::mem::replace(&mut executed[node_idx], true) {
                continue;
            }
            current_cost += cost;
            if reboot_flags[node_idx] {
                total_reboots += 1;
            }
            scheduled_steps.push(ExecutionStep {
                tweak_id: idx_to_id[node_idx].to_string(),
                sequence_index: scheduled_steps.len(),
                cumulative_cost: current_cost,
                requires_reboot: reboot_flags[node_idx],
                touches_services: service_flags[node_idx],
            });

            // Unlock dependents
            for &v in &adj_list[node_idx] {
                if !executed[v] && in_degrees[v] > 0 {
                    in_degrees[v] -= 1;
                    if in_degrees[v] == 0 {
                        heap.push(NodeCost { cost: cost_of(v), node_idx: v });
                    }
                }
            }
        }

        ExecutionOrder {
            steps: scheduled_steps,
            total_cost: current_cost,
            total_reboots_required: total_reboots,
            resolved_cycles,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dijkstra_empty_schedule() {
        let scheduler = DijkstraScheduler::new();
        let tweaks: Vec<(&str, Vec<String>, bool, bool)> = Vec::new();
        let plan = scheduler.schedule_execution(
            tweaks
                .iter()
                .map(|(id, p, r, s)| (*id, p.as_slice(), *r, *s)),
            &[],
        );
        assert_eq!(plan.steps.len(), 0);
        assert_eq!(plan.total_cost, 0);
    }

    #[test]
    fn test_dijkstra_dependency_order() {
        let scheduler = DijkstraScheduler::new();
        // C depends on B, B depends on A
        let tweaks = [
            ("tweak_c", vec!["tweak_b".to_string()], false, false),
            ("tweak_a", vec![], false, false),
            ("tweak_b", vec!["tweak_a".to_string()], false, false),
        ];

        let staged = vec![
            "tweak_c".to_string(),
            "tweak_a".to_string(),
            "tweak_b".to_string(),
        ];
        let plan = scheduler.schedule_execution(
            tweaks
                .iter()
                .map(|(id, p, r, s)| (*id, p.as_slice(), *r, *s)),
            &staged,
        );

        assert_eq!(plan.steps.len(), 3);
        assert_eq!(plan.steps[0].tweak_id, "tweak_a");
        assert_eq!(plan.steps[1].tweak_id, "tweak_b");
        assert_eq!(plan.steps[2].tweak_id, "tweak_c");
    }

    #[test]
    fn test_dijkstra_reboot_cost_prioritizes_instant_tweaks() {
        let scheduler = DijkstraScheduler::new();
        // Tweak R requires reboot (cost 11), Tweak I is instant (cost 1)
        let tweaks = [
            ("tweak_reboot", vec![], true, false),
            ("tweak_instant", vec![], false, false),
        ];

        let staged = vec!["tweak_reboot".to_string(), "tweak_instant".to_string()];
        let plan = scheduler.schedule_execution(
            tweaks
                .iter()
                .map(|(id, p, r, s)| (*id, p.as_slice(), *r, *s)),
            &staged,
        );

        assert_eq!(plan.steps.len(), 2);
        assert_eq!(plan.steps[0].tweak_id, "tweak_instant");
        assert_eq!(plan.steps[1].tweak_id, "tweak_reboot");
        assert_eq!(plan.total_reboots_required, 1);
    }

    #[test]
    fn test_dijkstra_cycle_resolution() {
        let scheduler = DijkstraScheduler::new();
        // A depends on B, B depends on A (cycle)
        let tweaks = [
            ("node_a", vec!["node_b".to_string()], false, false),
            ("node_b", vec!["node_a".to_string()], false, false),
        ];

        let staged = vec!["node_a".to_string(), "node_b".to_string()];
        let plan = scheduler.schedule_execution(
            tweaks
                .iter()
                .map(|(id, p, r, s)| (*id, p.as_slice(), *r, *s)),
            &staged,
        );

        assert_eq!(plan.steps.len(), 2);
        assert!(!plan.resolved_cycles.is_empty());
    }

    #[test]
    fn only_the_cycle_is_broken_and_the_rest_keeps_its_order() {
        // a <-> b is a cycle; c needs a, d needs c. The old code let c and d run before a.
        let p = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let t = [
            ("d", p(&["c"]), false, false),
            ("c", p(&["a"]), false, false),
            ("a", p(&["b"]), false, true),
            ("b", p(&["a"]), true, true),
        ];
        let ids = p(&["a", "b", "c", "d"]);
        let plan = DijkstraScheduler::new()
            .schedule_execution(t.iter().map(|(id, p, r, s)| (*id, p.as_slice(), *r, *s)), &ids);
        let order: Vec<_> = plan.steps.iter().map(|s| s.tweak_id.as_str()).collect();
        let at = |id: &str| order.iter().position(|o| *o == id).unwrap();
        assert_eq!(order.len(), 4);
        assert!(at("a") < at("c") && at("c") < at("d"), "{order:?}");
        // The cheaper one of the cycle starts, so only its prerequisite is ignored.
        assert_eq!(plan.resolved_cycles, vec![("b".to_string(), "a".to_string())]);
    }

    #[test]
    fn equal_cost_keeps_catalog_order_and_odd_input_is_survived() {
        let none: Vec<String> = Vec::new();
        let own = vec!["x".to_string(), "x".to_string()];
        let t = [("a", &none), ("b", &none), ("x", &own), ("c", &none)];
        let ids: Vec<String> = ["c", "x", "b", "a", "missing"].iter().map(|s| s.to_string()).collect();
        let plan = DijkstraScheduler::new()
            .schedule_execution(t.iter().map(|(id, p)| (*id, p.as_slice(), false, false)), &ids);
        let order: Vec<_> = plan.steps.iter().map(|s| s.tweak_id.as_str()).collect();
        assert_eq!(order, vec!["a", "b", "c", "x"]);
    }
}
