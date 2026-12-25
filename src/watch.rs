use crate::Shared;
use ferritron::InstanceHandle;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
pub struct Watch {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Watch {
    pub fn new(shared: Arc<Shared>, instance: InstanceHandle) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let mut next = Instant::now() + Duration::from_millis(50);
                let mut file = Instant::now() + Duration::from_millis(250);
                while !flag.load(Ordering::Acquire) {
                    thread::park_timeout(next.saturating_duration_since(Instant::now()));
                    if flag.load(Ordering::Acquire) {
                        break;
                    }
                    let now = Instant::now();
                    if now < next {
                        continue;
                    }
                    while next <= now {
                        next += Duration::from_millis(50);
                    }
                    let _ = shared.sync_restore(&instance);
                    shared.link.collect();
                    if now >= file {
                        while file <= now {
                            file += Duration::from_millis(250);
                        }
                        shared.document.poll_file();
                    }
                }
            }));
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            let _ = t.join();
        }
    }
}
