//! Example: spawn work with the [`rgo::go`] function.
//!
//! Run: `cargo run --example go_fn`

use rgo::{go, init};

fn main() {
    init();

    let work = async {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        21_i32 + 21
    };

    let value = go(work).get().expect("spawned task should complete");
    println!("go(let work = async {{ ... }}): {value}");
    assert_eq!(value, 42);
}
