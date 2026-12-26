#!/bin/bash
# Makes a new project in an empty folder, adds Kroma to it the way the README says, and builds and
# tests the first app from there.
# Use: tools/fresh-project.sh <where Kroma's repository is> <--tag v0.1.0 or --rev ...>
set -euo pipefail

repository=$1
shift
folder=$(mktemp -d)/my-app
here=$(cd "$(dirname "$0")/.." && pwd)

cargo new --quiet "$folder"
cd "$folder"
cargo add --quiet kroma --git "$repository" "$@"
cp "$here/crates/kroma/examples/counter.rs" src/main.rs

mkdir tests
cat > tests/counting.rs <<'RUST'
use kroma::testing::{TestError, Tester};

#[test]
fn it_counts_and_draws() -> Result<(), TestError> {
    let mut count = 0;
    let mut app = Tester::new(move |ui| {
        ui.heading(format!("Count: {count}"));
        if ui.button("Add one").clicked() {
            count += 1;
        }
    });
    app.click("Add one")?;
    assert!(app.has("Count: 1"));
    Ok(())
}
RUST

cargo build --release
cargo test
grep -A 2 'name = "kroma"' Cargo.lock
echo "A new project with Kroma builds and works."
