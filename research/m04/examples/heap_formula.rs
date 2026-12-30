#[path = "common/formula.rs"]
mod formula;
#[path = "common/heap.rs"]
mod heap;

use heap::measure;

fn main() -> std::io::Result<()> {
    formula::run()
}
