//! The tenant benchmarks use the final 64 query vectors to define regions.
//! Keep those anchors out of both the random and local query pools.

const RESERVED: usize = 64;

pub fn start(total: usize, measured: usize, regions: usize) -> Result<usize, String> {
    if measured == 0 {
        return Err("--queries must be positive".into());
    }
    if regions > RESERVED {
        return Err(format!(
            "{regions} regions requested, but only {RESERVED} anchors are reserved"
        ));
    }
    let available = total.saturating_sub(RESERVED);
    if measured > available {
        return Err(format!(
            "found {total} query vectors. Provide at least {} for --queries {measured} plus {RESERVED} separate anchors",
            measured as u128 + RESERVED as u128,
        ));
    }
    Ok(available)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measured_queries_must_fit_before_the_anchor_block() {
        assert!(start(12, 6, 6).unwrap_err().contains("64 separate anchors"));
        assert!(start(12, 4, 18).unwrap_err().contains("at least 68"));
        assert!(start(64, 1, 1).is_err());
        assert!(start(69, 6, 1).is_err());
        assert!(start(70, 0, 1).unwrap_err().contains("--queries"));
        assert_eq!(start(70, 6, 6), Ok(6));
    }

    #[test]
    fn anchor_positions_do_not_move_when_the_measurement_count_changes() {
        assert_eq!(start(240, 4, 18), Ok(176));
        assert_eq!(start(240, 100, 64), Ok(176));
        assert!(start(240, 100, 65).unwrap_err().contains("65 regions"));
    }
}
