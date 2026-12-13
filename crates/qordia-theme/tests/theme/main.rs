//! Themes driven through the public API: loading, checking and resolving, and their properties.
//!
//! Under Miri each theme takes some 15 seconds to load, so only a test or two of each path runs
//! there; the test step runs them all.
#![cfg(test)]

mod check;
mod default;
mod load;
mod package;
mod properties;
mod resolve;
mod resolver;
mod stack;
mod stylesheet;
mod support;
