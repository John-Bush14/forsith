#![feature(
    portable_simd,
    likely_unlikely,
    slice_shift,
    transmute_prefix,
    iter_collect_into
)]
#![cfg_attr(not(feature = "std"), no_std)]
#![warn(clippy::all, clippy::pedantic, clippy::nursery)]
#![allow(clippy::inline_always, clippy::missing_errors_doc)]

// #[derive(Serialize)]
// struct test(u8, u16);
//
// #[derive(Serialize)]
// enum TestEnum {
//     Variant1(u8),
//     Variant2,
//     Variant3 { field1: u8, field2: u16 },
// }
//
// #[derive(Serialize)]
// struct TestStruct<T> {
//     field: T,
// }

pub extern crate alloc;

pub mod interner;

pub mod arena;

pub mod serde;

#[cfg(feature = "std")]
pub mod buffers;

pub mod escape;

pub mod hashing;

pub mod collections;

pub mod int;

pub mod math;

pub mod bit;

pub mod error;

pub mod ffi;

pub mod rng;

pub mod bitflags;

pub use forsith_base::{casing, const_for, proc_macro};
// use forsith_proc::Serialize;

pub mod io;
