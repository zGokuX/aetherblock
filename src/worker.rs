// Background worker threads for terrain generation and meshing.
use crate::terrain::Generator;
use crate::mesh::{self, MeshData};
use std::collections::VecDeque;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};

pub enum Job {
    Gen { cx: i32, cz: i32 },
    Mesh { cx: i32, cz: i32, version: u32, chunks: Box<[Arc<Vec<u8>>; 9]> },
}

pub enum Done {
    Gen { cx: i32, cz: i32, blocks: Vec<u8> },
    Mesh { cx: i32, cz: i32, version: u32, mesh: MeshData, light: Vec<u8> },
}

struct Shared {
    q: Mutex<VecDeque<Job>>,
    cv: Condvar,
}

pub struct Workers {
    shared: Arc<Shared>,
    pub rx: Receiver<Done>,
    pub threads: usize,
}

impl Workers {
    pub fn new(tgen: Arc<Generator>) -> Self {
        let shared = Arc::new(Shared { q: Mutex::new(VecDeque::new()), cv: Condvar::new() });
        let (tx, rx): (Sender<Done>, Receiver<Done>) = channel();
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        let threads = n.saturating_sub(1).clamp(1, 8);
        for _ in 0..threads {
            let sh = shared.clone();
            let tx = tx.clone();
            let tgen = tgen.clone();
            std::thread::spawn(move || loop {
                let job = {
                    let mut q = sh.q.lock().unwrap();
                    loop {
                        if let Some(j) = q.pop_front() {
                            break j;
                        }
                        q = sh.cv.wait(q).unwrap();
                    }
                };
                let done = match job {
                    Job::Gen { cx, cz } => Done::Gen { cx, cz, blocks: tgen.generate(cx, cz) },
                    Job::Mesh { cx, cz, version, chunks } => {
                        let (mesh, light) = mesh::build(&chunks, cx, cz);
                        Done::Mesh { cx, cz, version, mesh, light }
                    }
                };
                if tx.send(done).is_err() {
                    return;
                }
            });
        }
        Workers { shared, rx, threads }
    }

    pub fn push(&self, job: Job, urgent: bool) {
        let mut q = self.shared.q.lock().unwrap();
        if urgent {
            q.push_front(job);
        } else {
            q.push_back(job);
        }
        self.shared.cv.notify_one();
    }

    pub fn queued(&self) -> usize {
        self.shared.q.lock().unwrap().len()
    }
}
