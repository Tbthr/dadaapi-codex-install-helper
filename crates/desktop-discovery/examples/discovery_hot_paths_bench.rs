use std::hint::black_box;
use std::time::Instant;

fn bench<F: FnMut()>(name: &str, iters: u32, mut f: F) {
    for _ in 0..2 {
        f();
    }
    let mut best = f64::MAX;
    for _ in 0..7 {
        let start = Instant::now();
        for _ in 0..iters {
            f();
        }
        let ns = start.elapsed().as_nanos() as f64 / f64::from(iters);
        if ns < best {
            best = ns;
        }
    }
    println!("{name}\t{best:.1}");
}

fn main() {
    let paths = [
        r"C:\Program Files\WindowsApps\OpenAI.ChatGPT_26.707.1.0_x64__8wekyb3d8bbwe\app\ChatGPT.exe",
        r"C:\Program Files\OpenAI\Codex\Codex.exe",
        r"C:\Apps\Codex\resources\Codex.exe",
    ];
    bench("discovery/normalize_windows_candidate_3", 200_000, || {
        for path in paths {
            black_box(desktop_discovery::normalize_windows_candidate(black_box(
                path,
            )));
        }
    });
    bench("discovery/infer_windows_app_id", 200_000, || {
        black_box(desktop_discovery::infer_windows_app_id(black_box(paths[0])));
    });
    let start = Instant::now();
    let iterations = 20u32;
    for _ in 0..iterations {
        black_box(desktop_discovery::detect_installed_apps().unwrap());
    }
    println!(
        "discovery/detect_installed_apps\t{:.1}",
        start.elapsed().as_nanos() as f64 / f64::from(iterations)
    );
}
