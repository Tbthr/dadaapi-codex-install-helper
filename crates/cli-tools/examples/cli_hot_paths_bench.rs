use std::hint::black_box;
use std::time::Instant;

#[tokio::main]
async fn main() {
    let iterations = 10u32;
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(cli_tools::inspect_cli_tools().await);
    }
    println!(
        "cli/inspect_cli_tools\t{:.1}",
        start.elapsed().as_nanos() as f64 / f64::from(iterations)
    );
}
