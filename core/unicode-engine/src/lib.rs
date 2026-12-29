//! Pluriaboard Unicode & Special Character Picker Engine.
//!
//! Backed by a zero-heap-allocation static catalog compiled into `.rodata`,
//! supporting ranked search, codepoint lookup, favorites, and privacy-aware recents.

pub mod catalog;
pub mod picker;

pub use catalog::{UnicodeCategory, UnicodeCategoryInfo, UnicodeEntry, CATALOG, CATEGORIES};
pub use picker::{UnicodeItem, UnicodePicker};
