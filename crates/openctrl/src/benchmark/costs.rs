//! What each request to the AI used: the difference between the whole bill before and after it. The bill also has the replies that
//! broke off, and those cost money too.

use super::event::{Event, Tell};
use super::stopwatch::{Call, Mark, Stopwatch};
use crate::job::Service;
use openctrl_core::ai::{Ai, AiTrouble, Reply, Request, Step, Usage};
use openctrl_core::screen::Signal;
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

/// A reply that openctrl ended early is read on for 2 seconds at most, or until half a second is silent. Only then the service has
/// told everything. There is no signal for that, so openctrl looks whether the bill still changes.
const LONGEST: Duration = Duration::from_millis(2_500);
const QUIET: Duration = Duration::from_millis(600);
const LOOK_AGAIN: Duration = Duration::from_millis(20);

/// Belongs to one task. When the task lets go of it, the last request is told.
pub struct Counted {
    ai: Service,
    model: String,
    tell: Tell,
    watch: Arc<Stopwatch>,
    /// By all requests that were told.
    told: Mutex<Usage>,
    /// When a request ended that was not told yet, and how it went.
    open: Mutex<Option<(Instant, Call)>>,
}

impl Counted {
    pub fn new(ai: Service, model: String, tell: Tell, watch: Arc<Stopwatch>) -> Counted {
        Counted {
            told: Mutex::new(ai.used()),
            open: Mutex::default(),
            ai,
            model,
            tell,
            watch,
        }
    }

    fn tell_open(&self) {
        let Some((_, call)) = lock(&self.open).take() else {
            return;
        };
        let (before, now) = (*lock(&self.told), self.ai.used());
        let paid = |all: f64| (all - before.dollars.unwrap_or_default()).max(0.0);
        let mut used = Usage {
            sent_tokens: now.sent_tokens.saturating_sub(before.sent_tokens),
            known_tokens: now.known_tokens.saturating_sub(before.known_tokens),
            received_tokens: now.received_tokens.saturating_sub(before.received_tokens),
            dollars: now.dollars.map(paid),
        };
        // It never got there, and nobody has to pay for that.
        if used.sent_tokens + used.received_tokens == 0 {
            used.dollars.get_or_insert_default();
        }
        // If an estimate was too high, the next request is told as a little less.
        *lock(&self.told) = Usage {
            sent_tokens: before.sent_tokens + used.sent_tokens,
            known_tokens: before.known_tokens + used.known_tokens,
            received_tokens: before.received_tokens + used.received_tokens,
            dollars: used
                .dollars
                .map(|new| before.dollars.unwrap_or_default() + new)
                .or(before.dollars),
        };
        let model = self.model.clone();
        (self.tell)(&Event::AiCall { model, used, call });
    }

    fn wait_for_the_bill(&self) {
        let Some((ended, _)) = *lock(&self.open) else {
            return;
        };
        let (mut used, mut since) = (self.ai.used(), Instant::now());
        while ended.elapsed() < LONGEST && since.elapsed() < QUIET {
            thread::sleep(LOOK_AGAIN);
            let now = self.ai.used();
            if now != used {
                (used, since) = (now, Instant::now());
            }
        }
    }
}

impl Ai for Counted {
    fn ask(
        &self,
        request: &Request,
        signal: &Signal,
        each: &mut dyn FnMut(Step) -> ControlFlow<()>,
    ) -> Result<Reply, AiTrouble> {
        self.tell_open();
        let mut early = false;
        let next = |step| {
            self.watch.mark(Mark::Hears, Instant::now());
            let next = each(step);
            early |= next.is_break();
            next
        };
        self.watch.mark(Mark::Asks, Instant::now());
        let (call, reply) = Call::of(next, |each| self.ai.ask(request, signal, each));
        *lock(&self.open) = Some((Instant::now(), call));
        if reply.is_ok() && !early {
            self.tell_open();
        }
        reply
    }

    fn sees(&self) -> bool {
        self.ai.sees()
    }

    fn used(&self) -> Usage {
        self.ai.used()
    }

    fn is_taken_over(&self) {
        self.watch.mark(Mark::TakesOver, Instant::now());
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.wait_for_the_bill();
        self.tell_open();
    }
}

fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{TryRecvError, channel};

    /// One step in every reply, and a bill.
    #[derive(Clone, Default)]
    struct Provider {
        bill: Arc<Mutex<Usage>>,
        next: Arc<Mutex<Next>>,
    }

    /// What the next request does.
    #[derive(Clone, Default)]
    struct Next {
        costs: Usage,
        /// So long after the reply, the service adds this to the bill.
        later: Option<(Duration, Usage)>,
        trouble: Option<AiTrouble>,
    }

    impl Next {
        fn costs(costs: Usage) -> Next {
            Next {
                costs,
                ..Next::default()
            }
        }
    }

    fn add(bill: &Mutex<Usage>, more: Usage) {
        let mut bill = bill.lock().unwrap();
        bill.sent_tokens += more.sent_tokens;
        bill.known_tokens += more.known_tokens;
        bill.received_tokens += more.received_tokens;
        if let Some(dollars) = more.dollars {
            *bill.dollars.get_or_insert_default() += dollars;
        }
    }

    impl Ai for Provider {
        fn ask(
            &self,
            _: &Request,
            _: &Signal,
            each: &mut dyn FnMut(Step) -> ControlFlow<()>,
        ) -> Result<Reply, AiTrouble> {
            let next = self.next.lock().unwrap().clone();
            add(&self.bill, next.costs);
            if let Some((time, more)) = next.later {
                let bill = self.bill.clone();
                thread::spawn(move || {
                    thread::sleep(time);
                    add(&bill, more);
                });
            }
            let _ = each(Step::Done(String::new()));
            next.trouble.map_or(Ok(Reply::default()), Err)
        }

        fn sees(&self) -> bool {
            false
        }

        fn used(&self) -> Usage {
            *self.bill.lock().unwrap()
        }
    }

    fn usage(sent_tokens: u64, received_tokens: u64, dollars: Option<f64>) -> Usage {
        Usage {
            sent_tokens,
            received_tokens,
            dollars,
            ..Usage::default()
        }
    }

    struct Desk {
        service: Provider,
        told: Arc<Mutex<Vec<Usage>>>,
    }

    impl Desk {
        fn new() -> Desk {
            Desk {
                service: Provider::default(),
                told: Arc::default(),
            }
        }

        fn counted(&self) -> Counted {
            let told = self.told.clone();
            let tell = move |event: &Event| match event {
                Event::AiCall { used, .. } => told.lock().unwrap().push(*used),
                other => panic!("{other:?}"),
            };
            let service = Arc::new(self.service.clone());
            Counted::new(service, "m-1".into(), Arc::new(tell), Arc::default())
        }

        fn next(&self, next: Next) {
            *self.service.next.lock().unwrap() = next;
        }

        fn told(&self) -> Vec<Usage> {
            self.told.lock().unwrap().clone()
        }
    }

    /// After the first step, openctrl hears the reply to its end or not.
    fn ask(counted: &Counted, then: ControlFlow<()>) {
        let (request, signal) = (Request::default(), Signal::default());
        let _ = counted.ask(&request, &signal, &mut |_| then);
    }

    const ON: ControlFlow<()> = ControlFlow::Continue(());
    const END: ControlFlow<()> = ControlFlow::Break(());

    #[test]
    fn a_reply_that_broke_off_is_counted_like_any_other() {
        let desk = Desk::new();
        let counted = desk.counted();
        let both = [usage(300, 20, Some(0.5)), usage(400, 30, Some(0.25))];
        desk.next(Next {
            trouble: Some(AiTrouble::BrokenReply),
            ..Next::costs(both[0])
        });
        ask(&counted, ON);
        desk.next(Next::costs(both[1]));
        ask(&counted, ON);
        assert_eq!(desk.told(), both);
        drop(counted);
        assert_eq!(desk.told(), both, "each only once");
    }

    /// Nearly every task ends like this: with the last step, openctrl listens no more, and the bill comes after that.
    #[test]
    fn the_bill_that_comes_after_the_end_is_waited_for() {
        let desk = Desk::new();
        let counted = desk.counted();
        let more = usage(500, 40, Some(0.125));
        desk.next(Next {
            later: Some((Duration::from_millis(200), more)),
            ..Next::costs(usage(1, 0, None))
        });
        ask(&counted, END);
        assert_eq!(desk.told(), [], "not known yet");
        drop(counted);
        assert_eq!(desk.told(), [usage(501, 40, Some(0.125))]);
    }

    #[test]
    fn nobody_waits_for_a_bill_that_does_not_end() {
        let desk = Desk::new();
        let counted = desk.counted();
        desk.next(Next::costs(usage(1, 1, None)));
        ask(&counted, END);
        let bill = desk.service.bill.clone();
        let (_running, running) = channel::<()>();
        thread::spawn(move || {
            while running.try_recv() == Err(TryRecvError::Empty) {
                add(&bill, usage(1, 0, None));
                thread::sleep(Duration::from_millis(10));
            }
        });
        let start = Instant::now();
        drop(counted);
        assert!(start.elapsed() < LONGEST + Duration::from_secs(1));
        assert_eq!(desk.told().len(), 1);
    }

    #[test]
    fn what_was_used_before_the_task_does_not_count_for_it() {
        let desk = Desk::new();
        add(&desk.service.bill, usage(9_000, 900, Some(3.0)));
        desk.next(Next::costs(usage(100, 10, Some(0.25))));
        ask(&desk.counted(), ON);
        assert_eq!(desk.told(), [usage(100, 10, Some(0.25))]);
    }

    /// The request went out before there was an order, so nothing else shows that the step is from the AI.
    #[test]
    fn a_reply_from_before_the_order_counts_as_one_of_the_ai() {
        let watch = Arc::new(Stopwatch::default());
        let service = Arc::new(Provider::default());
        let counted = Counted::new(service, "m-1".into(), Arc::new(|_| ()), watch.clone());
        for is_used in [true, false] {
            let (request, signal) = (Request::default(), Signal::default());
            let _ = counted.ask(&request, &signal, &mut |_| {
                watch.order(true, Instant::now());
                if is_used {
                    counted.is_taken_over();
                }
                watch.mark(Mark::Acts, Instant::now());
                ControlFlow::Continue(())
            });
            assert_eq!(watch.first_step().unwrap().with_ai, is_used);
        }
    }

    /// Only a service without prices leaves the costs open.
    #[test]
    fn a_request_that_never_got_there_costs_nothing() {
        let desk = Desk::new();
        let counted = desk.counted();
        desk.next(Next {
            trouble: Some(AiTrouble::NoInternet),
            ..Next::default()
        });
        ask(&counted, ON);
        desk.next(Next::costs(usage(100, 10, None)));
        ask(&counted, ON);
        drop(counted);
        let nothing = usage(0, 0, Some(0.0));
        assert_eq!(desk.told(), [nothing, usage(100, 10, None)]);
    }
}
