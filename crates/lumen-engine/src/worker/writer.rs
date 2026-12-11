//! An export's files written on threads of their own while the worker
//! develops the set's next frame (§761, more than one deep §853): the
//! encode is one core's work per frame and the GPU sat idle through
//! it, a frame at a time. Up to `depth` frames are with the writers
//! beside the one the worker develops, admitted only where what is
//! free covers them and the next develop (the worker's reckoning);
//! the frames are said strictly in the order handed over, each after
//! its file is whole on the disk, however the writers finished them.
//! A frame that writes nothing (canceled, skipped, failed in its
//! develop) is said in its turn likewise.

use super::*;
use crate::queue::Done;
use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use std::sync::mpsc;

/// A frame of a set, developed or given up: what its line says once
/// its file is written, or at once when there is none to write.
pub(super) struct Owed {
    pub set: Arc<crate::queue::Set>,
    pub index: usize,
    /// The frame as the set's lines name it ([`crate::queue::label`]).
    pub label: String,
    pub source: PathBuf,
    /// The edit the file is written under.
    pub edit: Edit,
    pub version: Option<String>,
}

impl Owed {
    /// What came of the frame said and counted, and the set said to be
    /// done after its last frame. A deliver that panics on the frame's
    /// line has it said again as the frame's failure, in a panic's
    /// words, and counted so; the set's line is said whatever came of
    /// the frame's, so the window never stays exporting.
    fn settle(self, done: Done, deliver: &Deliver) {
        let say = |done: Done| {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                deliver(Outcome::SetFrameDone {
                    set: self.set.clone(),
                    index: self.index,
                    source: self.source.clone(),
                    edit: self.edit.clone(),
                    version: self.version.clone(),
                    done,
                })
            }))
        };
        let done = match say(done.clone()) {
            Ok(()) => done,
            Err(payload) => {
                let message = panic_message(payload.as_ref());
                tracing::warn!("export: saying {} done panicked: {message}", self.label);
                let failed = Done::Failed {
                    message: format!("the worker panicked: {message}"),
                };
                if say(failed.clone()).is_err() {
                    tracing::warn!("export: saying {} failed panicked too", self.label);
                }
                failed
            }
        };
        self.set.record(&self.label, &done);
        if self.set.is_last(self.index) {
            let tally = self.set.tally();
            let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                deliver(Outcome::SetDone {
                    set: self.set.clone(),
                    tally,
                })
            }));
            if said.is_err() {
                tracing::warn!("export: saying the set done panicked");
            }
        }
    }
}

/// A frame's file made: what came of it.
pub(super) type Work = Box<dyn FnOnce() -> Done + Send>;

/// A frame's file made, or the words its making panicked in: a panic
/// in the making is the frame's failure, in the words a panic in its
/// develop has.
fn run_work(work: Work, label: &str) -> Done {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).unwrap_or_else(|payload| {
        let message = panic_message(payload.as_ref());
        tracing::warn!("export: the writer panicked on {label}: {message}");
        Done::Failed {
            message: format!("the worker panicked: {message}"),
        }
    })
}

/// One frame on its way to the writers: its place in the order the
/// frames were handed over, which is the order they are said in.
struct Task {
    seq: u64,
    owed: Owed,
    work: Work,
    deliver: Deliver,
}

impl Task {
    fn run(self) -> Finished {
        let done = run_work(self.work, &self.owed.label);
        Finished {
            seq: self.seq,
            owed: self.owed,
            done,
            deliver: self.deliver,
        }
    }
}

/// A frame made, on its way to be said in its turn.
struct Finished {
    seq: u64,
    owed: Owed,
    done: Done,
    deliver: Deliver,
}

/// The writers and the thread that says their frames in hand-over
/// order (§853): encodes run beside one another beside the next
/// develop, but a frame is said only after every frame handed before
/// it, each once its file is whole on the disk, as one at a time did.
struct Pool {
    tasks: Option<mpsc::Sender<Task>>,
    finished: mpsc::Sender<Finished>,
    said: mpsc::Receiver<u64>,
    workers: Vec<std::thread::JoinHandle<()>>,
    releaser: std::thread::JoinHandle<()>,
}

impl Pool {
    fn spawn(depth: usize) -> Option<Self> {
        let (tasks, tasks_rx) = mpsc::channel::<Task>();
        let (finished, finished_rx) = mpsc::channel::<Finished>();
        let (said, said_rx) = mpsc::channel::<u64>();
        let releaser = std::thread::Builder::new()
            .name("export writer".into())
            .spawn(move || say_in_order(finished_rx, said))
            .inspect_err(|e| tracing::warn!("export: no writer thread ({e}); written in turn"))
            .ok()?;
        let tasks_rx = Arc::new(Mutex::new(tasks_rx));
        let mut workers = Vec::new();
        for _ in 0..depth.max(1) {
            let tasks_rx = tasks_rx.clone();
            let finished = finished.clone();
            let worker = std::thread::Builder::new()
                .name("export encode".into())
                .spawn(move || {
                    loop {
                        let task = {
                            let rx = tasks_rx.lock().expect("export writer tasks");
                            rx.recv()
                        };
                        let Ok(task) = task else { break };
                        if finished.send(task.run()).is_err() {
                            break;
                        }
                    }
                })
                .inspect_err(|e| tracing::warn!("export: no writer thread ({e}); written in turn"));
            match worker {
                Ok(handle) => workers.push(handle),
                Err(_) => break,
            }
        }
        if workers.is_empty() {
            drop(tasks);
            let _ = releaser.join();
            return None;
        }
        Some(Self {
            tasks: Some(tasks),
            finished,
            said: said_rx,
            workers,
            releaser,
        })
    }
}

/// Frames said in the order they were handed over, however the writers
/// finished them: each once its file is whole, the set said done after
/// its last ([`Owed::settle`]), and the worker told each as it is said.
fn say_in_order(finished: mpsc::Receiver<Finished>, said: mpsc::Sender<u64>) {
    let mut waiting: BTreeMap<u64, Finished> = BTreeMap::new();
    let mut next: u64 = 0;
    while let Ok(frame) = finished.recv() {
        waiting.insert(frame.seq, frame);
        while let Some(frame) = waiting.remove(&next) {
            frame.owed.settle(frame.done, &frame.deliver);
            if said.send(next).is_err() {
                return;
            }
            next += 1;
        }
    }
}

/// How many encodes run beside the worker at most: every core but the
/// worker's own develop, and no more than four — the next develop's
/// stages run on the whole machine already, and an encode more is
/// contention bought with memory (§853).
fn default_depth() -> usize {
    if let Ok(v) = std::env::var("LUMEN_ENCODE_DEPTH") {
        if let Ok(n) = v.parse::<usize>() {
            return n.max(1);
        }
    }
    std::thread::available_parallelism()
        .map(|n| n.get().saturating_sub(1))
        .unwrap_or(1)
        .clamp(1, 4)
}

/// Where the worker hands a set's frames to be written.
pub(super) struct Writer {
    pool: Option<Pool>,
    depth: usize,
    next_seq: u64,
    /// Frames handed and not yet said, in hand-over order: their seq,
    /// their set, and the bytes each holds while it is written.
    inflight: VecDeque<(u64, Arc<crate::queue::Set>, u64)>,
    /// The inflight frames' held bytes together: what the room beside
    /// the next develop is asked for on top of the next frame's own.
    inflight_held: u64,
}

impl Default for Writer {
    fn default() -> Self {
        Self::with_depth(default_depth())
    }
}

impl Writer {
    fn with_depth(depth: usize) -> Self {
        Self {
            pool: None,
            depth: depth.max(1),
            next_seq: 0,
            inflight: VecDeque::new(),
            inflight_held: 0,
        }
    }

    fn admit(&mut self, set: Arc<crate::queue::Set>, held: u64) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.inflight.push_back((seq, set, held));
        self.inflight_held = self.inflight_held.saturating_add(held);
        seq
    }

    /// The bytes the frames handed and not yet said hold between them.
    pub fn inflight_held(&self) -> u64 {
        self.inflight_held
    }

    /// Until the frame with `upto` is said: the frames said in the
    /// meantime fall off the front of what is in hand.
    fn wait_through(&mut self, upto: u64) {
        while matches!(self.inflight.front(), Some(&(seq, _, _)) if seq <= upto) {
            enum Got {
                Said(u64),
                Gone,
                NoPool,
            }
            let got = match self.pool.as_ref() {
                Some(pool) => match pool.said.recv() {
                    Ok(seq) => Got::Said(seq),
                    Err(_) => Got::Gone,
                },
                None => Got::NoPool,
            };
            match got {
                Got::Said(seq) => {
                    while matches!(self.inflight.front(), Some(&(s, _, _)) if s <= seq) {
                        let (_, _, held) = self.inflight.pop_front().expect("a said frame");
                        self.inflight_held -= held;
                    }
                }
                Got::Gone => {
                    // Its works' and its delivers' panics are caught;
                    // whatever ended the writers anyway, the next
                    // frame makes another pool.
                    tracing::warn!("export: the writer's thread ended");
                    self.pool = None;
                    self.inflight.clear();
                    self.inflight_held = 0;
                }
                Got::NoPool => {
                    self.inflight.clear();
                    self.inflight_held = 0;
                }
            }
        }
    }

    /// Until every frame handed is written and said.
    pub fn wait(&mut self) {
        if let Some(&(seq, _, _)) = self.inflight.back() {
            self.wait_through(seq);
        }
    }

    /// Until no frame of another set waits to be written: a frame of
    /// `set` about to take its name (`OnExists::resolve`) then sees on
    /// the disk every file a set before it wrote, as a frame at a time
    /// did. A frame of the same set holds no name another of the set
    /// takes (`queue::named_as`), so it is not waited for.
    pub fn wait_for_names(&mut self, set: &Arc<crate::queue::Set>) {
        let upto = self
            .inflight
            .iter()
            .rev()
            .find(|(_, held, _)| !Arc::ptr_eq(held, set))
            .map(|(seq, _, _)| *seq);
        if let Some(seq) = upto {
            self.wait_through(seq);
        }
    }

    /// Whether a frame is with the writers, not yet said.
    #[cfg(test)]
    pub fn holds(&self) -> bool {
        !self.inflight.is_empty()
    }

    /// A finished frame to the thread that says them in order.
    fn send_finished(&self, frame: Finished) -> Result<(), Box<Finished>> {
        match self.pool.as_ref() {
            Some(pool) => pool.finished.send(frame).map_err(|e| Box::new(e.0)),
            None => Err(Box::new(frame)),
        }
    }

    /// The pool is gone under a frame of ours: what was with it is
    /// forgotten, and this frame is said here, after nothing further
    /// could be said in its turn.
    fn say_here(&mut self, frame: Finished) {
        tracing::warn!("export: the writer's thread ended");
        self.pool = None;
        self.inflight.clear();
        self.inflight_held = 0;
        frame.owed.settle(frame.done, &frame.deliver);
    }

    /// A frame with no file to write, said in its turn: after every
    /// frame handed before it and before every frame handed after,
    /// without the worker waiting for the ones being written.
    pub fn settle(&mut self, owed: Owed, done: Done, deliver: &Deliver) {
        if self.pool.is_none() {
            owed.settle(done, deliver);
            return;
        }
        let seq = self.admit(owed.set.clone(), 0);
        let frame = Finished {
            seq,
            owed,
            done,
            deliver: deliver.clone(),
        };
        if let Err(frame) = self.send_finished(frame) {
            self.say_here(*frame);
        }
    }

    /// A frame written on the worker's own thread, said in its turn:
    /// after every frame handed before it is said, and said before
    /// this hand returns, as a frame written in turn was.
    fn write_here(&mut self, owed: Owed, work: Work, deliver: &Deliver, held: u64) {
        if self.pool.is_some() {
            self.wait();
        }
        if self.pool.is_none() {
            let done = run_work(work, &owed.label);
            owed.settle(done, deliver);
            return;
        }
        let done = run_work(work, &owed.label);
        let seq = self.admit(owed.set.clone(), held);
        let frame = Finished {
            seq,
            owed,
            done,
            deliver: deliver.clone(),
        };
        match self.send_finished(frame) {
            Ok(()) => self.wait_through(seq),
            Err(frame) => self.say_here(*frame),
        }
    }

    /// A frame's file to be made by `work` and the frame then said,
    /// once every frame handed before it is said: beside up to
    /// `depth` others on the writers' threads while the worker goes
    /// on to its next job, or here on the worker's own thread where
    /// `beside` is false (what is free did not cover it). `held` is
    /// what the frame holds while written, counted against the room.
    pub fn hand(&mut self, owed: Owed, work: Work, deliver: &Deliver, beside: bool, held: u64) {
        if !beside {
            self.write_here(owed, work, deliver, held);
            return;
        }
        if self.pool.is_none() {
            self.pool = Pool::spawn(self.depth);
            self.next_seq = 0;
            self.inflight.clear();
            self.inflight_held = 0;
        }
        // The writers take no more than their depth at once: the
        // oldest in hand is said before another is admitted.
        while self.pool.is_some() && self.inflight.len() >= self.depth {
            let front = self.inflight.front().expect("a full writer").0;
            self.wait_through(front);
        }
        if self.pool.is_none() {
            self.write_here(owed, work, deliver, held);
            return;
        }
        let seq = self.admit(owed.set.clone(), held);
        let task = Task {
            seq,
            owed,
            work,
            deliver: deliver.clone(),
        };
        let sent = self
            .pool
            .as_ref()
            .expect("the pool just checked")
            .tasks
            .as_ref()
            .expect("a pool just spawned")
            .send(task);
        if let Err(mpsc::SendError(task)) = sent {
            // The writers ended under this hand: made and said here.
            self.pool = None;
            self.inflight.clear();
            self.inflight_held = 0;
            let done = run_work(task.work, &task.owed.label);
            task.owed.settle(done, &task.deliver);
        }
    }
}

impl Drop for Writer {
    /// The frames in hand written and said before the worker goes:
    /// the set's last file is on the disk before the editor or the
    /// command line ends.
    fn drop(&mut self) {
        self.wait();
        if let Some(mut pool) = self.pool.take() {
            drop(pool.tasks.take());
            for handle in pool.workers.drain(..) {
                if handle.join().is_err() {
                    tracing::warn!("export: the writer's thread panicked");
                }
            }
            drop(pool.finished);
            if pool.releaser.join().is_err() {
                tracing::warn!("export: the writer's thread panicked");
            }
        }
    }
}

/// Whether a frame holding `held` bytes may wait on the writer while
/// the next is developed, with `available` bytes free on the machine
/// (none when the system will not say): only when what is free covers
/// it and `reserve`, what the next frame's develop is reckoned to take
/// beside it. Short of that the frame is written before the next is
/// begun, as a frame at a time.
pub(super) fn room_beside(available: Option<u64>, held: u64, reserve: u64) -> bool {
    available.is_some_and(|free| free >= held.saturating_add(reserve))
}

/// What a develop of a frame of `pixels` is reckoned to take beside a
/// frame waiting on the writer, its device stages where `gpu` says,
/// under an edit that `uses` so much: the window's figures for an open
/// frame and one in the making ([`crate::memory::COST`]), and what the
/// editor holds beside its pictures ([`crate::memory::BESIDE`]), its
/// models among it.
pub(super) fn reserve(pixels: u64, gpu: crate::memory::Gpu, uses: crate::memory::Uses) -> u64 {
    let (held, making) = crate::memory::COST.charged(pixels, gpu, uses);
    held.saturating_add(making)
        .saturating_add(crate::memory::BESIDE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::sync::Mutex;

    fn set(total: usize) -> Arc<crate::queue::Set> {
        Arc::new(crate::queue::Set::new(
            total,
            None,
            lumen_render::export::Settings::default(),
            lumen_render::export::OnExists::Overwrite,
        ))
    }

    fn owed(set: &Arc<crate::queue::Set>, index: usize) -> Owed {
        Owed {
            set: set.clone(),
            index,
            label: format!("IMG_{index:04}.CR3"),
            source: PathBuf::from(format!("IMG_{index:04}.CR3")),
            edit: Edit::default(),
            version: None,
        }
    }

    fn exported(path: &Path) -> Done {
        Done::Exported {
            path: path.to_path_buf(),
            seconds: 0.0,
            note: None,
            left_out: Vec::new(),
            proof: Default::default(),
        }
    }

    /// What the frames' lines said, in the order said, and what the
    /// set's last said of it.
    #[derive(Debug, PartialEq)]
    enum Said {
        Frame(usize, Done),
        Set(crate::queue::Tally),
    }

    fn listening() -> (Deliver, Arc<Mutex<Vec<Said>>>) {
        let said = Arc::new(Mutex::new(Vec::new()));
        let into = said.clone();
        let deliver: Deliver = Arc::new(move |o| match o {
            Outcome::SetFrameDone { index, done, .. } => {
                into.lock().unwrap().push(Said::Frame(index, done))
            }
            Outcome::SetDone { tally, .. } => into.lock().unwrap().push(Said::Set(tally)),
            _ => {}
        });
        (deliver, said)
    }

    /// Frames handed beside one another are written beside one another
    /// and finish however they finish, but they are said in the order
    /// they were handed over, each once its file is whole; and the set
    /// is said done once, after its last frame (§853).
    #[test]
    fn frames_are_said_in_the_order_they_were_handed_over_however_they_finish() {
        let s = set(4);
        let (deliver, said) = listening();
        let gates: Vec<_> = (0..4)
            .map(|_| {
                let (go, gate) = mpsc::channel::<()>();
                (go, Arc::new(Mutex::new(Some(gate))))
            })
            .collect();
        let (started_tx, started) = mpsc::channel();
        let worker = {
            let s = s.clone();
            let deliver = deliver.clone();
            let gates = gates.clone();
            std::thread::spawn(move || {
                let mut writer = Writer::with_depth(4);
                for (i, gate) in gates.iter().enumerate() {
                    let gate = gate.1.clone();
                    let started_tx = started_tx.clone();
                    let work: Work = Box::new(move || {
                        started_tx.send(i).unwrap();
                        gate.lock().unwrap().take().unwrap().recv().unwrap();
                        exported(Path::new("x.jpg"))
                    });
                    writer.hand(owed(&s, i), work, &deliver, true, 0);
                }
            })
        };
        // All four writes are begun beside one another...
        let mut begun: Vec<usize> = (0..4).map(|_| started.recv().unwrap()).collect();
        begun.sort_unstable();
        assert_eq!(begun, vec![0, 1, 2, 3]);
        // ...and let go in reverse.
        for (go, _) in gates.iter().rev() {
            go.send(()).unwrap();
        }
        worker.join().unwrap();
        let said = said.lock().unwrap();
        let frames: Vec<usize> = said
            .iter()
            .filter_map(|s| match s {
                Said::Frame(i, _) => Some(*i),
                Said::Set(_) => None,
            })
            .collect();
        assert_eq!(frames, vec![0, 1, 2, 3]);
        assert!(matches!(said.last(), Some(Said::Set(t)) if t.exported == 4));
        assert_eq!(said.len(), 5);
    }

    /// The writers take no more than their depth at once: a frame past
    /// the depth is not begun while the writers are all busy, and is
    /// begun once the oldest of them is written and said (§853).
    #[test]
    fn the_writers_take_no_more_than_their_depth_at_once() {
        let s = set(3);
        let (deliver, said) = listening();
        let gates: Vec<_> = (0..3)
            .map(|_| {
                let (go, gate) = mpsc::channel::<()>();
                (go, Arc::new(Mutex::new(Some(gate))))
            })
            .collect();
        let (started_tx, started) = mpsc::channel();
        let worker = {
            let s = s.clone();
            let deliver = deliver.clone();
            let gates = gates.clone();
            std::thread::spawn(move || {
                let mut writer = Writer::with_depth(2);
                for (i, gate) in gates.iter().enumerate() {
                    let gate = gate.1.clone();
                    let started_tx = started_tx.clone();
                    let work: Work = Box::new(move || {
                        started_tx.send(i).unwrap();
                        gate.lock().unwrap().take().unwrap().recv().unwrap();
                        exported(Path::new("x.jpg"))
                    });
                    writer.hand(owed(&s, i), work, &deliver, true, 0);
                }
            })
        };
        let mut first: Vec<usize> = (0..2).map(|_| started.recv().unwrap()).collect();
        first.sort_unstable();
        assert_eq!(first, vec![0, 1]);
        assert!(
            started
                .recv_timeout(std::time::Duration::from_millis(250))
                .is_err(),
            "a third write began with both writers busy"
        );
        gates[0].0.send(()).unwrap();
        assert_eq!(started.recv().unwrap(), 2);
        gates[1].0.send(()).unwrap();
        gates[2].0.send(()).unwrap();
        worker.join().unwrap();
        let said = said.lock().unwrap();
        let frames: Vec<usize> = said
            .iter()
            .filter_map(|s| match s {
                Said::Frame(i, _) => Some(*i),
                Said::Set(_) => None,
            })
            .collect();
        assert_eq!(frames, vec![0, 1, 2]);
        assert!(matches!(said.last(), Some(Said::Set(t)) if t.exported == 3));
    }

    /// What is handed and not yet said is what the room beside the next
    /// develop is asked for: it is counted as frames are handed and
    /// falls away as they are said (§853).
    #[test]
    fn what_is_in_hand_is_what_the_room_is_asked_for() {
        let s = set(2);
        let (deliver, _said) = listening();
        let mut writer = Writer::with_depth(2);
        let (go, gate) = mpsc::channel::<()>();
        writer.hand(
            owed(&s, 0),
            Box::new(move || {
                gate.recv().unwrap();
                exported(Path::new("0.jpg"))
            }),
            &deliver,
            true,
            100,
        );
        assert_eq!(writer.inflight_held(), 100);
        assert!(writer.holds());
        go.send(()).unwrap();
        writer.wait();
        assert_eq!(writer.inflight_held(), 0);
        assert!(!writer.holds());
    }

    /// A frame whose write fails is said failed, as itself and with its
    /// own words; the next frame is written and said as its own; and a
    /// frame given up before its write (a failed develop) is said after
    /// the one in hand, never ahead of it.
    #[test]
    fn a_failed_write_is_its_own_frame_s_and_the_next_goes_on() {
        let s = set(3);
        let (deliver, said) = listening();
        let mut writer = Writer::default();
        writer.hand(
            owed(&s, 0),
            Box::new(|| Done::Failed {
                message: "writing out/0.jpg: No space left on device".into(),
            }),
            &deliver,
            true,
            0,
        );
        writer.hand(
            owed(&s, 1),
            Box::new(|| exported(Path::new("1.jpg"))),
            &deliver,
            true,
            0,
        );
        writer.settle(
            owed(&s, 2),
            Done::Failed {
                message: "not a raw".into(),
            },
            &deliver,
        );
        drop(writer);
        let said = said.lock().unwrap();
        assert_eq!(
            said[0],
            Said::Frame(
                0,
                Done::Failed {
                    message: "writing out/0.jpg: No space left on device".into()
                }
            )
        );
        assert_eq!(said[1], Said::Frame(1, exported(Path::new("1.jpg"))));
        assert!(matches!(&said[2], Said::Frame(2, Done::Failed { .. })));
        let Said::Set(tally) = &said[3] else {
            panic!("{said:?}")
        };
        assert_eq!(tally.exported, 1);
        assert_eq!(
            tally.failed,
            vec![
                (
                    "IMG_0000.CR3".to_string(),
                    "writing out/0.jpg: No space left on device".to_string()
                ),
                ("IMG_0002.CR3".to_string(), "not a raw".to_string()),
            ]
        );
    }

    /// A panic in the writer is that frame's failure, said in a panic's
    /// words: nothing hangs, and the frames after it are written.
    #[test]
    fn a_panic_in_the_writer_fails_its_frame_alone() {
        let s = set(3);
        let (deliver, said) = listening();
        let mut writer = Writer::default();
        writer.hand(
            owed(&s, 0),
            Box::new(|| exported(Path::new("0.jpg"))),
            &deliver,
            true,
            0,
        );
        writer.hand(
            owed(&s, 1),
            Box::new(|| panic!("an encoder out of bounds")),
            &deliver,
            true,
            0,
        );
        writer.hand(
            owed(&s, 2),
            Box::new(|| exported(Path::new("2.jpg"))),
            &deliver,
            true,
            0,
        );
        drop(writer);
        let said = said.lock().unwrap();
        assert_eq!(said[0], Said::Frame(0, exported(Path::new("0.jpg"))));
        assert_eq!(
            said[1],
            Said::Frame(
                1,
                Done::Failed {
                    message: "the worker panicked: an encoder out of bounds".into()
                }
            )
        );
        assert_eq!(said[2], Said::Frame(2, exported(Path::new("2.jpg"))));
        assert!(matches!(&said[3], Said::Set(t) if t.exported == 2 && t.failed.len() == 1));
    }

    /// A stop pressed while a frame is being written and the next
    /// developed: the two in hand are written whole and said, the rest
    /// passed over as canceled, and every frame said written has its
    /// whole file on the disk as it is said, none said that was not.
    #[test]
    fn a_stop_writes_the_frames_in_hand_whole_and_passes_over_the_rest() {
        let dir = crate::testing::scratch_dir("writer-stop");
        let s = set(5);
        let on_disk = Arc::new(Mutex::new(Vec::new()));
        let deliver: Deliver = {
            let on_disk = on_disk.clone();
            Arc::new(move |o| {
                if let Outcome::SetFrameDone { index, done, .. } = o {
                    let file = match &done {
                        Done::Exported { path, .. } => std::fs::read(path).ok(),
                        _ => None,
                    };
                    on_disk.lock().unwrap().push((index, done, file));
                }
            })
        };
        let bytes = vec![7u8; 1 << 20];
        let mut writer = Writer::default();
        let (go, gate) = mpsc::channel::<()>();
        let gate = Mutex::new(Some(gate));
        for i in 0..5 {
            // As the worker: a frame not begun when the stop is pressed
            // is passed over.
            if s.is_canceled() {
                writer.settle(owed(&s, i), Done::Canceled, &deliver);
                continue;
            }
            if i == 1 {
                // Pressed while frame 0 is written and frame 1, the one
                // in hand, developed: frame 1 is handed after it.
                s.cancel();
                go.send(()).unwrap();
            }
            let path = dir.join(format!("{i}.jpg"));
            let bytes = bytes.clone();
            let gate = gate.lock().unwrap().take();
            let work: Work = Box::new(move || {
                // The first frame's write waits for the stop.
                if let Some(gate) = gate {
                    gate.recv().unwrap();
                }
                std::fs::write(&path, &bytes).unwrap();
                exported(&path)
            });
            writer.hand(owed(&s, i), work, &deliver, true, 0);
        }
        drop(writer);
        let said = on_disk.lock().unwrap();
        assert_eq!(said.len(), 5);
        for (i, (index, done, file)) in said.iter().enumerate() {
            assert_eq!(*index, i);
            if i < 2 {
                assert!(matches!(done, Done::Exported { .. }), "{i}: {done:?}");
                assert_eq!(file.as_deref(), Some(bytes.as_slice()), "{i} whole");
            } else {
                assert_eq!(*done, Done::Canceled);
                assert!(!dir.join(format!("{i}.jpg")).exists());
            }
        }
        let t = s.tally();
        assert_eq!((t.exported, t.canceled), (2, 3));
        crate::testing::remove_dir_retry(&dir);
    }

    /// A deliver that panics on a frame's line on the writer's thread:
    /// the frame is said again as failed, in a panic's words, and counted
    /// so; the frames after it are written and said, and the set is said
    /// done, so the window never stays exporting.
    #[test]
    fn a_deliver_that_panics_still_says_its_frame_and_the_set() {
        let s = set(3);
        let said = Arc::new(Mutex::new(Vec::new()));
        let deliver: Deliver = {
            let said = said.clone();
            Arc::new(move |o| match o {
                Outcome::SetFrameDone {
                    index: 1,
                    done: Done::Exported { .. },
                    ..
                } => panic!("the window's handler"),
                Outcome::SetFrameDone { index, done, .. } => {
                    said.lock().unwrap().push(Said::Frame(index, done))
                }
                Outcome::SetDone { tally, .. } => said.lock().unwrap().push(Said::Set(tally)),
                _ => {}
            })
        };
        let mut writer = Writer::default();
        for i in 0..3 {
            let path = PathBuf::from(format!("{i}.jpg"));
            writer.hand(
                owed(&s, i),
                Box::new(move || exported(&path)),
                &deliver,
                true,
                0,
            );
        }
        drop(writer);
        let said = said.lock().unwrap();
        assert_eq!(said[0], Said::Frame(0, exported(Path::new("0.jpg"))));
        assert_eq!(
            said[1],
            Said::Frame(
                1,
                Done::Failed {
                    message: "the worker panicked: the window's handler".into()
                }
            )
        );
        assert_eq!(said[2], Said::Frame(2, exported(Path::new("2.jpg"))));
        assert!(
            matches!(&said[3], Said::Set(t) if t.exported == 2 && t.failed.len() == 1),
            "{said:?}"
        );
        assert_eq!(said.len(), 4);
    }

    /// A frame of another set on the writer is waited for before a
    /// frame takes its name, so the set after sees the set before's file
    /// on the disk; a frame of the same set is not, and stays beside.
    #[test]
    fn a_name_is_taken_after_another_set_s_frame_is_written() {
        let (a, b) = (set(2), set(1));
        let (deliver, said) = listening();
        let mut writer = Writer::default();
        let (go, gate) = mpsc::channel::<()>();
        writer.hand(
            owed(&a, 0),
            Box::new(move || {
                gate.recv().unwrap();
                exported(Path::new("a0.jpg"))
            }),
            &deliver,
            true,
            0,
        );
        // The same set: no wait, the frame still with the writer.
        writer.wait_for_names(&a);
        assert!(writer.holds());
        assert!(said.lock().unwrap().is_empty());
        go.send(()).unwrap();
        writer.hand(
            owed(&a, 1),
            Box::new(|| exported(Path::new("a1.jpg"))),
            &deliver,
            true,
            0,
        );
        // Another set: waited for, its frame and its set said first.
        writer.wait_for_names(&b);
        assert!(!writer.holds());
        let said = said.lock().unwrap();
        assert_eq!(said.len(), 3, "{said:?}");
        assert!(matches!(&said[2], Said::Set(t) if t.exported == 2));
    }

    /// Written in turn, the work runs on the worker's own thread and
    /// the frame is said before the hand-off returns.
    #[test]
    fn a_frame_written_in_turn_is_said_before_the_next_is_begun() {
        let s = set(2);
        let (deliver, said) = listening();
        let mut writer = Writer::default();
        let here = std::thread::current().id();
        writer.hand(
            owed(&s, 0),
            Box::new(move || {
                assert_eq!(std::thread::current().id(), here);
                exported(Path::new("0.jpg"))
            }),
            &deliver,
            false,
            0,
        );
        assert_eq!(said.lock().unwrap().len(), 1);
        assert!(writer.pool.is_none());
    }

    /// A frame waits beside the next develop only where what is free
    /// covers it and the develop's reckoning; where the system will not
    /// say, never.
    #[test]
    fn a_frame_waits_beside_only_with_room_for_it_and_the_next() {
        const G: u64 = 1 << 30;
        assert!(room_beside(Some(8 * G), G / 4, 4 * G));
        assert!(room_beside(Some(4 * G + G / 4), G / 4, 4 * G));
        assert!(!room_beside(Some(4 * G), G / 4, 4 * G));
        assert!(!room_beside(None, 1, 0));
        // A 45 MP frame on a discrete card under the default edit: the
        // frame's figures and the editor's two gigabytes beside them.
        let px = 45_000_000;
        let r = reserve(px, crate::memory::Gpu::Discrete, crate::memory::Uses::NONE);
        assert!(r > crate::memory::BESIDE && r < 4 * G, "{r}");
    }
}
