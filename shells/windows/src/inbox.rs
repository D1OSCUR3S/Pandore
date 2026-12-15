//! Where the core's messages wait for the UI thread.
//!
//! The core calls `Platform::deliver` on its own thread. The shell draws on
//! the UI thread, so a message is queued here and the UI thread is woken once
//! per batch: a push wakes it only when the queue was empty, and the UI thread
//! takes everything that is there. Nothing waits for the UI thread, so the
//! core never blocks on a slow frame.

use std::sync::Mutex;

use pandore_core::bus::ShellMessage;

pub struct Inbox {
    queue: Mutex<Vec<ShellMessage>>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Inbox {
    /// `wake` runs on the pushing thread each time the queue goes from empty
    /// to not empty. It must not block.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
        Self {
            queue: Mutex::new(Vec::new()),
            wake: Box::new(wake),
        }
    }

    pub fn push(&self, message: ShellMessage) {
        let first = {
            let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
            let first = q.is_empty();
            q.push(message);
            first
        };
        if first {
            (self.wake)();
        }
    }

    /// Everything queued, in order. The next push wakes the UI thread again.
    pub fn drain(&self) -> Vec<ShellMessage> {
        std::mem::take(&mut *self.queue.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use pandore_core::UserMessage;

    use super::*;

    fn notice(key: &str) -> ShellMessage {
        ShellMessage::Notice {
            id: None,
            message: UserMessage::new(key),
        }
    }

    fn key(m: &ShellMessage) -> &str {
        match m {
            ShellMessage::Notice { message, .. } => &message.key,
            _ => "?",
        }
    }

    #[test]
    fn a_batch_wakes_the_ui_thread_once() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        let inbox = Inbox::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        });
        inbox.push(notice("a"));
        inbox.push(notice("b"));
        inbox.push(notice("c"));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        let got = inbox.drain();
        assert_eq!(got.iter().map(key).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert!(inbox.drain().is_empty());
        // After a drain, the next message wakes it again.
        inbox.push(notice("d"));
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn pushes_from_another_thread_are_not_lost() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        let inbox = Arc::new(Inbox::new(move || {
            w.fetch_add(1, Ordering::SeqCst);
        }));
        let producer = {
            let inbox = inbox.clone();
            std::thread::spawn(move || {
                for i in 0..1000 {
                    inbox.push(notice(&i.to_string()));
                }
            })
        };
        let mut seen = 0;
        while seen < 1000 {
            seen += inbox.drain().len();
            std::thread::yield_now();
        }
        producer.join().unwrap();
        assert_eq!(seen, 1000);
        assert!(wakes.load(Ordering::SeqCst) >= 1);
    }
}
