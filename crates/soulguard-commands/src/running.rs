//! What works in the background right now, for `/soulguard running`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use soulkit::message::Message;

/// The work in the background. Copies share it.
#[derive(Clone, Debug, Default)]
pub struct Running(Arc<Mutex<All>>);

#[derive(Debug, Default)]
struct All {
    /// By a number that counts up, so the oldest comes first.
    works: BTreeMap<u64, (Message, Instant)>,
    next: u64,
}

/// Work that runs until this is dropped.
#[derive(Debug)]
#[must_use]
pub struct Work {
    running: Running,
    number: u64,
}

impl Running {
    fn all(&self) -> MutexGuard<'_, All> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Some work begins; `what` says which.
    pub fn begin(&self, what: Message) -> Work {
        let mut all = self.all();
        let number = all.next;
        all.next += 1;
        all.works.insert(number, (what, Instant::now()));
        drop(all);
        Work {
            running: self.clone(),
            number,
        }
    }

    /// What runs and for how long already, the oldest first.
    pub fn list(&self) -> Vec<(Message, Duration)> {
        let all = self.all();
        let works = all.works.values();
        works
            .map(|(what, since)| (what.clone(), since.elapsed()))
            .collect()
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.running.all().works.remove(&self.number);
    }
}
