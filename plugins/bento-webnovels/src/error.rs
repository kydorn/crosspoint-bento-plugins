//! Errors shared by the pure data layer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Error {
    /// Broken input (JSON, ZIP, metadata).
    Malformed,
    /// The card could not be read or written.
    Storage,
    /// Output did not fit the given cap or memory budget.
    TooLarge,
    /// Out of memory reserving the builder buffer.
    Memory,
    /// Valid but unsupported input.
    Unsupported,
    /// A needed entry or file was not found.
    NotFound,
}
