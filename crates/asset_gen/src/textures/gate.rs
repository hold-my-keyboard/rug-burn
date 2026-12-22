//! Keeps the number of texture sets in the making within bounds.
//!
//! A set of 4096 x 4096 texels needs over a gigabyte while it is made, and every set already uses all
//! cores. Making many at once would only use more memory, so callers wait here for their turn.

use std::sync::{Condvar, Mutex, PoisonError};

/// Texels in the making at once: one of the biggest sets and a few ordinary ones beside it.
const LIMIT: usize = 4096 * 4096 + 6 * 1024 * 1024;

static BUSY: Mutex<usize> = Mutex::new(0);
static LEFT: Condvar = Condvar::new();

/// The right to work on some texels. Dropping it lets the next one in.
pub struct Turn(usize);

/// Waits until there is room for `texels` more. A set bigger than the limit gets in when it is alone.
///
/// Never call this from a rayon worker: it would block a core that the others wait for.
pub fn enter(texels: usize) -> Turn {
    let busy = BUSY.lock().unwrap_or_else(PoisonError::into_inner);
    let mut busy = LEFT
        .wait_while(busy, |busy| *busy > 0 && *busy + texels > LIMIT)
        .unwrap_or_else(PoisonError::into_inner);
    *busy += texels;
    Turn(texels)
}

impl Drop for Turn {
    fn drop(&mut self) {
        *BUSY.lock().unwrap_or_else(PoisonError::into_inner) -= self.0;
        LEFT.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn never_more_than_the_limit_at_once() {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    let turn = enter(LIMIT / 2);
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(5));
                    now.fetch_sub(1, Ordering::SeqCst);
                    drop(turn);
                });
            }
        });
        assert!(most.load(Ordering::SeqCst) <= 2);
    }
}
