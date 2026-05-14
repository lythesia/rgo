//! Example: spawn work with the [`rgo::go!`](macro@rgo::go) macro.
//!
//! Run: `cargo run --example go_macro`

use rgo::{go, init};

fn main() {
    init();

    let value = go!(async {
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        21_i32 + 21
    })
    .get()
    .expect("spawned task should complete");

    println!("go!(async {{ ... }}): {value}");
    assert_eq!(value, 42);
}
