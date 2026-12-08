//! The case runner (lane shapes-surface): what `tools/oracle/shapes/oracle.mjs` `runCase` does with the JS, done
//! with this crate, written in the oracle's forms so `compare.mjs` can compare the two (`src/bin/shape-oracle.rs`).

use crate::oracle::Tv;

/// One case of `cases-<set>.jsonl` to its oracle value (same keys as the JS oracle writes; full arrays).
pub fn run_case(_case: &Tv) -> Tv {
	todo!("shapes-surface: oracle.mjs runCase with this crate")
}
