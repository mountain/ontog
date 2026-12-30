#[path = "common/heap.rs"]
mod heap;
#[path = "common/probe.rs"]
mod probe;
use heap::measure;

fn main() -> std::io::Result<()> {
    probe::run()
}
