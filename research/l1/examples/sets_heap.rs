#[path = "common/heap.rs"]
mod heap;
#[path = "common/sets.rs"]
mod sets;
use heap::measure;
fn main() -> std::io::Result<()> {
    sets::run()
}
