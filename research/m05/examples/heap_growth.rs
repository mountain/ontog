#[path = "common/growth.rs"]
mod growth;
#[path = "common/heap.rs"]
mod heap;

use heap::measure;

fn main() -> std::io::Result<()> {
    growth::run()
}
