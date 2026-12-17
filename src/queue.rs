//! Paced work queue for GitHub: creating many repositories quickly trips GitHub's
//! rate limit. The queue works in batches, grows the batch (up to a cap) while
//! things go well, and halves it and waits longer when GitHub pushes back.

use std::collections::VecDeque;
use std::thread::sleep;
use std::time::Duration;

use crate::error::Result;

/// Pacing settings; the defaults suit `gh repo create`.
#[derive(Debug, Clone)]
pub struct Pacing {
    /// Items in the first batch.
    pub start_batch: usize,
    /// Largest batch.
    pub max_batch: usize,
    /// Seconds between items inside a batch.
    pub gap_secs: u64,
    /// Seconds between batches while all goes well.
    pub pause_secs: u64,
    /// First wait after the limit is hit; doubles on each further hit.
    pub min_wait_secs: u64,
    /// Longest wait.
    pub max_wait_secs: u64,
}

impl Default for Pacing {
    fn default() -> Self {
        Self {
            start_batch: 3,
            max_batch: 10,
            gap_secs: 5,
            pause_secs: 20,
            min_wait_secs: 300,
            max_wait_secs: 1800,
        }
    }
}

impl Pacing {
    /// No waiting at all (tests).
    pub fn instant() -> Self {
        Self {
            gap_secs: 0,
            pause_secs: 0,
            min_wait_secs: 0,
            max_wait_secs: 0,
            ..Self::default()
        }
    }
}

/// True when an error message says GitHub is throttling us.
pub fn is_rate_limited(message: &str) -> bool {
    let text = message.to_ascii_lowercase();
    [
        "too many repositories",
        "rate limit",
        "abuse",
        "try again later",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

/// Run `work` on every item. Rate-limit errors put the item back and slow the
/// queue down; any other error is final for that item. Progress goes to stderr.
/// Results come back in the order the items finished.
pub fn run<T, R>(
    items: Vec<T>,
    pacing: &Pacing,
    mut work: impl FnMut(&T) -> Result<R>,
    label: impl Fn(&T) -> String,
) -> Vec<(T, Result<R>)> {
    let total = items.len();
    let mut queue: VecDeque<T> = items.into();
    let mut done = Vec::new();
    let mut batch = pacing.start_batch.clamp(1, pacing.max_batch.max(1));
    let mut wait = 0u64;
    while !queue.is_empty() {
        let mut limited = false;
        for _ in 0..batch {
            let Some(item) = queue.pop_front() else { break };
            match work(&item) {
                Ok(value) => {
                    eprintln!("ok: {} ({}/{total})", label(&item), done.len() + 1);
                    done.push((item, Ok(value)));
                    sleep(Duration::from_secs(pacing.gap_secs));
                }
                Err(err) if is_rate_limited(&err.to_string()) => {
                    queue.push_front(item);
                    limited = true;
                    break;
                }
                Err(err) => {
                    eprintln!("failed: {}: {err}", label(&item));
                    done.push((item, Err(err)));
                }
            }
        }
        if queue.is_empty() {
            break;
        }
        let seconds = if limited {
            batch = (batch / 2).max(1);
            wait = if wait == 0 {
                pacing.min_wait_secs
            } else {
                (wait * 2).min(pacing.max_wait_secs)
            };
            eprintln!(
                "GitHub limit: next batch {batch}, waiting {wait}s, {} left",
                queue.len()
            );
            wait
        } else {
            batch = (batch + 1).min(pacing.max_batch.max(1));
            wait = 0;
            pacing.pause_secs
        };
        sleep(Duration::from_secs(seconds));
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;

    /// A rate-limited item is retried, while any other error is kept as that item's result.
    #[test]
    fn retries_rate_limited_items_and_keeps_other_errors() {
        let mut calls = 0;
        let results = run(
            vec![1, 2, 3],
            &Pacing::instant(),
            |n| {
                calls += 1;
                if calls == 1 {
                    Err(Error::Command("too many repositories, too quickly".into()))
                } else if *n == 2 {
                    Err(Error::Command("name already exists".into()))
                } else {
                    Ok(*n)
                }
            },
            |n| n.to_string(),
        );
        assert_eq!(results.len(), 3);
        assert_eq!(results.iter().filter(|(_, r)| r.is_ok()).count(), 2);
    }
}
