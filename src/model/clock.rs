//! When the clock on the bar has to change.
/// Timers may fire a little early. This much later is never noticed, and never shows the old minute.
const MARGIN_MS: u32 = 20;

pub fn ms_to_next_minute(second: u16, ms: u16) -> u32 {
    60_000 - u32::from(second) * 1000 - u32::from(ms) + MARGIN_MS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_for_the_next_minute_and_a_little_more() {
        assert_eq!(
            (ms_to_next_minute(0, 0), ms_to_next_minute(59, 990), ms_to_next_minute(30, 500)),
            (60_020, 30, 29_520)
        );
    }
}
