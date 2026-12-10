use std::collections::{HashMap, VecDeque};
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

use serde_json::Value;

use crate::protocol::{Method, RequestId};
use crate::runtime::cancellation::CancellationToken;
use crate::runtime::clock::Instant;
use crate::workspace::analysis_key::AnalysisKey;

pub(crate) struct Request {
    pub(crate) id: RequestId,
    pub(crate) method: Method,
    pub(crate) params: Value,
    pub(crate) generation: u64,
    pub(crate) token: CancellationToken,
}

struct Diagnostics {
    deadline: Instant,
    token: CancellationToken,
}

pub(crate) enum Work {
    Request(Request),
    Diagnostics(AnalysisKey, CancellationToken),
}

#[derive(Default)]
struct Queue {
    stopped: bool,
    requests: VecDeque<Request>,
    pending: HashMap<RequestId, CancellationToken>,
    diagnostics: HashMap<AnalysisKey, Diagnostics>,
    prefer_diagnostics: bool,
}

#[derive(Default)]
pub(crate) struct Scheduler {
    queue: Mutex<Queue>,
    wake: Condvar,
}

impl Scheduler {
    pub(crate) fn request(&self, id: RequestId, method: Method, params: Value, generation: u64) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.stopped || queue.pending.contains_key(&id) {
            return;
        }
        let token = CancellationToken::new();
        queue.pending.insert(id.clone(), token.clone());
        queue.requests.push_back(Request {
            id,
            method,
            params,
            generation,
            token,
        });
        self.wake.notify_one();
    }

    pub(crate) fn cancel(&self, id: &RequestId) -> bool {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(token) = queue.pending.remove(id) else {
            return false;
        };
        token.cancel();
        queue.requests.retain(|request| request.id != *id);
        true
    }

    pub(crate) fn diagnostics(&self, key: AnalysisKey, token: CancellationToken, delay: Duration) {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.stopped {
            token.cancel();
            return;
        }
        queue
            .diagnostics
            .retain(|_, scheduled| !scheduled.token.is_cancelled());
        queue.diagnostics.insert(
            key,
            Diagnostics {
                deadline: Instant::now() + delay,
                token,
            },
        );
        self.wake.notify_all();
    }

    pub(crate) fn take_diagnostics(&self) -> Vec<(AnalysisKey, CancellationToken)> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue
            .diagnostics
            .drain()
            .filter(|(_, scheduled)| !scheduled.token.is_cancelled())
            .map(|(key, scheduled)| (key, scheduled.token))
            .collect()
    }

    pub(crate) fn stop(&self) -> Vec<RequestId> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        queue.stopped = true;
        let cancelled = queue
            .pending
            .drain()
            .map(|(id, token)| {
                token.cancel();
                id
            })
            .collect();
        queue.requests.clear();
        queue.diagnostics.clear();
        self.wake.notify_all();
        cancelled
    }

    pub(crate) fn next_work(&self) -> Option<Work> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if queue.stopped {
                return None;
            }
            queue
                .diagnostics
                .retain(|_, scheduled| !scheduled.token.is_cancelled());
            let next = queue
                .diagnostics
                .iter()
                .min_by_key(|(_, scheduled)| scheduled.deadline)
                .map(|(key, scheduled)| (key.clone(), scheduled.deadline));
            let due = next
                .as_ref()
                .is_some_and(|(_, deadline)| *deadline <= Instant::now());
            if !queue.requests.is_empty() && (!due || !queue.prefer_diagnostics) {
                queue.prefer_diagnostics = true;
                return queue.requests.pop_front().map(Work::Request);
            }
            if due && let Some((key, _)) = next {
                queue.prefer_diagnostics = false;
                return queue
                    .diagnostics
                    .remove(&key)
                    .map(|scheduled| Work::Diagnostics(key, scheduled.token));
            } else if let Some((_, deadline)) = next {
                (queue, _) = self
                    .wake
                    .wait_timeout(queue, deadline.saturating_duration_since(Instant::now()))
                    .unwrap_or_else(PoisonError::into_inner);
            } else {
                queue = self
                    .wake
                    .wait(queue)
                    .unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    pub(crate) fn complete(&self, request: &Request) -> bool {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        if queue.pending.get(&request.id) != Some(&request.token) {
            return false;
        }
        queue.pending.remove(&request.id);
        true
    }
}
