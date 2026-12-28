#[path = "Replay.rs"]
mod replay;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    replay::run(|| (), |_, _| ());
}
