#[path = "common/heap.rs"]
mod heap;
#[path = "common/sharing.rs"]
mod sharing;

use heap::measure;

fn main() -> std::io::Result<()> {
    sharing::run()
}
