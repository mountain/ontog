#[path = "common/demand.rs"]
mod demand;
#[path = "common/heap.rs"]
mod heap;
use heap::measure;

fn main() -> std::io::Result<()> {
    demand::run()
}
