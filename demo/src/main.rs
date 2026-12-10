//! One binary, many behaviours. The behaviour is picked from the file name it
//! was started under (demo/build.sh makes one symlink per name), so every case
//! has its own process name in /proc/PID/comm and in the command line.
use std::process::{Child, Command};
use std::time::Duration;
use std::{env, thread};

const MB: usize = 1 << 20;

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn getpid() -> i32;
    fn getppid() -> i32;
}

/// Allocate `mb` MB and touch every page so it is really resident.
fn grab(hold: &mut Vec<Vec<u8>>, mb: usize) {
    let mut v = vec![0u8; mb * MB];
    for i in (0..v.len()).step_by(4096) {
        v[i] = 1;
    }
    hold.push(v);
}

/// Grow forever, `step_mb` every `every_us` microseconds. The kernel ends it.
fn grow(step_mb: usize, every_us: u64) -> ! {
    let mut hold = Vec::new();
    loop {
        grab(&mut hold, step_mb);
        if every_us > 0 {
            thread::sleep(Duration::from_micros(every_us));
        }
    }
}

/// Start the steady ~60 MB holder next to the grower.
fn spawn(name: &str) -> Child {
    let me = env::args().next().unwrap();
    let path = std::path::Path::new(&me).with_file_name(name);
    Command::new(path).spawn().expect("spawn helper")
}

/// Stay alive, holding `mb` MB, until the parent is gone.
fn hold_until_orphaned(mb: usize) -> ! {
    let parent = unsafe { getppid() };
    let mut hold = Vec::new();
    grab(&mut hold, mb);
    while unsafe { getppid() } == parent {
        thread::sleep(Duration::from_millis(50));
    }
    std::process::exit(0)
}

fn main() {
    let arg0 = env::args().next().unwrap();
    let name = arg0.rsplit('/').next().unwrap().to_string();
    match name.as_str() {
        // 4 MB every 25 ms: about 160 MB/s
        "wk_slow" => grow(4, 25_000),
        // a build tool that survives: the child is killed, the parent exits 2
        "wk_survive" => {
            let ok = spawn("wk_slow").wait().map(|s| s.success()).unwrap_or(false);
            std::process::exit(if ok { 0 } else { 2 })
        }
        // 8 MB every 1 ms, as fast as page touching allows
        "wk_fast" => grow(8, 1_000),
        // 1 GB in one go
        "wk_burst" => {
            let mut h = Vec::new();
            grab(&mut h, 1024);
        }
        // 8 workers, each grows slowly to 60 MB and holds; 480 MB in total
        "wk_split8" => {
            // like a build tool: when a worker dies by a signal, stop and exit 137
            let mut kids: Vec<Child> = (0..8).map(|_| spawn("wk_worker")).collect();
            loop {
                for k in kids.iter_mut() {
                    if let Ok(Some(st)) = k.try_wait() {
                        if !st.success() {
                            for o in kids.iter_mut() {
                                let _ = o.kill();
                            }
                            std::process::exit(137);
                        }
                    }
                }
                if kids.iter_mut().all(|k| matches!(k.try_wait(), Ok(Some(_)))) {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
        "wk_worker" => {
            let mut h = Vec::new();
            for _ in 0..15 {
                grab(&mut h, 4);
                thread::sleep(Duration::from_millis(40));
            }
            thread::sleep(Duration::from_secs(5));
        }
        // steady 60 MB holder in a child, then the parent grows
        "wk_slow2" | "wk_fast2" => {
            let _holder = spawn("wk_hold");
            thread::sleep(Duration::from_millis(300));
            if name == "wk_slow2" { grow(4, 25_000) } else { grow(8, 1_000) }
        }
        "wk_hold" => hold_until_orphaned(60),
        // SIGKILL with no memory problem
        "wk_sigkill" => unsafe {
            thread::sleep(Duration::from_millis(300));
            kill(getpid(), 9);
        },
        // exits 137 by itself
        "wk_exit137" => {
            thread::sleep(Duration::from_millis(300));
            std::process::exit(137)
        }
        // overhead workloads: no kill. ~50 MB, 3 s of wall time, some CPU.
        "wk_work" => work(),
        "wk_tree" => {
            let kids: Vec<Child> = (0..64).map(|_| spawn("wk_work")).collect();
            for mut k in kids {
                let _ = k.wait();
            }
        }
        _ => {
            eprintln!("wkdemo: unknown name {name}; run demo/build.sh");
            std::process::exit(2);
        }
    }
}

fn work() {
    let mut h = Vec::new();
    grab(&mut h, 1);
    let end = std::time::Instant::now() + Duration::from_secs(3);
    let mut x = 0u64;
    while std::time::Instant::now() < end {
        for i in 0..200_000u64 {
            x = x.wrapping_mul(31).wrapping_add(i);
        }
        std::hint::black_box(x);
        thread::sleep(Duration::from_millis(20));
    }
}
