#[path = "common/heap.rs"]
mod heap;
#[path = "common/scope.rs"]
mod scope;

use heap::measure;

fn main() -> std::io::Result<()> {
    scope::run()
}
