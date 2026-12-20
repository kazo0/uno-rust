//! The XAML compiler (XAML-05): the second backend over the shared XAML front end (D-03).
//!
//! The runtime loader (`uno_xaml::XamlReader`) builds live objects from the IR; this crate
//! emits Rust from the very same IR. Both reach it through one function,
//! `uno_xaml::front_end::parse_and_fold`, and [`front_end`] adds nothing of its own, so the two
//! backends cannot drift at the front end (XAML-06, checked by `tests/ir_equivalence.rs`).

#![forbid(unsafe_code)]

pub mod front_end;
