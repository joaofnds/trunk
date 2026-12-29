use std::ops::Range;

const SIXTY_FOUR_BITS: &str = "Trunk is built for 64-bit targets alone";

/// A count or a position as an index into what holds it.
///
/// # Panics
///
/// Where an address is too short for the number, on no target Trunk is built for.
#[must_use]
pub fn index(number: u32) -> usize {
    usize::try_from(number).expect(SIXTY_FOUR_BITS)
}

#[must_use]
pub fn indexes(numbers: Range<u32>) -> Range<usize> {
    index(numbers.start)..index(numbers.end)
}

/// A length in memory as the size a file or a message gives for itself.
///
/// # Panics
///
/// Where a length is too long for the size, on no target Trunk is built for.
#[must_use]
pub fn size(length: usize) -> u64 {
    u64::try_from(length).expect(SIXTY_FOUR_BITS)
}
