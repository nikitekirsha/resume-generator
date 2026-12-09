//! The agents that connected and what they did, in memory.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use jiff::Timestamp;

use crate::events::ActivityEntry;

/// How many entries the log keeps.
pub const ACTIVITY_LIMIT: usize = 200;

/// An agent the server has seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentInfo {
    /// The client name from its `initialize` request; empty when it gave none.
    pub name: String,
    /// How many of its connections are open.
    pub connections: usize,
    /// When it last did something: connected or called a tool.
    pub last_seen: Timestamp,
}

#[derive(Default)]
struct Inner {
    entries: VecDeque<ActivityEntry>,
    agents: Vec<AgentInfo>,
}

/// The activity log and the list of agents.
#[derive(Default)]
pub struct Activity {
    inner: Mutex<Inner>,
}

impl Activity {
    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that `agent` opened a connection. Returns whether it is the agent's first one.
    pub(crate) fn connected(&self, agent: &str, now: Timestamp) -> bool {
        let mut inner = self.inner();
        if let Some(known) = inner.agents.iter_mut().find(|a| a.name == agent) {
            known.connections += 1;
            known.last_seen = now;
            return known.connections == 1;
        }
        inner.agents.push(AgentInfo {
            name: agent.to_owned(),
            connections: 1,
            last_seen: now,
        });
        true
    }

    /// Notes that one of the agent's connections closed. Returns whether it was the last.
    pub(crate) fn disconnected(&self, agent: &str) -> bool {
        let mut inner = self.inner();
        match inner.agents.iter_mut().find(|a| a.name == agent) {
            Some(known) => {
                known.connections = known.connections.saturating_sub(1);
                known.connections == 0
            }
            None => false,
        }
    }

    /// Records an entry and the agent's last-seen time; the log keeps the last
    /// [`ACTIVITY_LIMIT`].
    pub(crate) fn record(&self, entry: ActivityEntry) {
        let mut inner = self.inner();
        if let Some(known) = inner.agents.iter_mut().find(|a| a.name == entry.agent) {
            known.last_seen = entry.time;
        }
        inner.entries.push_back(entry);
        while inner.entries.len() > ACTIVITY_LIMIT {
            inner.entries.pop_front();
        }
    }

    /// The entries, newest first.
    pub fn entries(&self) -> Vec<ActivityEntry> {
        self.inner().entries.iter().rev().cloned().collect()
    }

    /// The agents seen, most recently seen first.
    pub fn agents(&self) -> Vec<AgentInfo> {
        let mut agents = self.inner().agents.clone();
        agents.sort_by_key(|agent| std::cmp::Reverse(agent.last_seen));
        agents
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: usize) -> ActivityEntry {
        ActivityEntry {
            time: Timestamp::from_second(i64::try_from(n).unwrap()).unwrap(),
            agent: "A".to_owned(),
            tool: "get_resume".to_owned(),
            summary: format!("call {n}"),
        }
    }

    #[test]
    fn the_log_keeps_the_last_two_hundred_entries_newest_first() {
        let activity = Activity::default();
        for n in 0..250 {
            activity.record(entry(n));
        }
        let entries = activity.entries();
        assert_eq!(entries.len(), ACTIVITY_LIMIT);
        assert_eq!(entries[0].summary, "call 249");
        assert_eq!(entries[ACTIVITY_LIMIT - 1].summary, "call 50");
    }

    #[test]
    fn an_agent_is_seen_again_by_each_call_and_leaves_with_its_last_connection() {
        let activity = Activity::default();
        let start = Timestamp::from_second(1).unwrap();
        assert!(activity.connected("A", start));
        assert!(!activity.connected("A", start));
        activity.record(entry(40));
        assert_eq!(activity.agents()[0].last_seen.as_second(), 40);
        assert!(!activity.disconnected("A"));
        assert!(activity.disconnected("A"));
    }
}
