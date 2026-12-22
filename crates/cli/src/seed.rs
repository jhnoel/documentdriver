use crate::*;
use gostd::time;
use std::rc::Rc;

/// Returns the deterministic id source the hidden --seed and --clock flags
/// select, or None when neither was given. A seed without a clock takes
/// 2000-01-01T00:00:00Z, a clock without a seed takes seed 0; a bad --seed
/// is usage at --seed and a bad --clock usage at --clock.
pub fn seed_clock(p: &Parsed) -> gostd::Result<Option<Rc<dyn ids::Source>>> {
    if !p.has("seed") && !p.has("clock") {
        return Ok(None);
    }
    let mut seed = 0;
    let mut clock = time::date(2000, 1, 1, 0, 0, 0, 0);
    if p.has("seed") {
        seed = gostd::strconv::parse_int(p.get("seed"), 10, 64)
            .map_err(|_| err!(CODE_USAGE, "--seed", "--seed is a whole number"))?;
    }
    if p.has("clock") {
        clock = time::parse(time::RFC3339, p.get("clock"))
            .map_err(|_| err!(CODE_USAGE, "--clock", "--clock is an RFC 3339 time"))?;
    }
    Ok(Some(ids::fixed(seed, clock)))
}
