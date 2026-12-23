use gostd::fmt::q;

/// Parses a --region value as four comma-separated numbers, x,y,w,h, for
/// the caller to wrap as a usage error on the flag.
pub fn parse_region(s: &str) -> gostd::Result<[f64; 4]> {
    let fields: Vec<&str> = s.split(',').collect();
    if fields.len() != 4 {
        gostd::bail!("--region is x,y,w,h");
    }
    let mut out = [0.0; 4];
    for (dst, f) in out.iter_mut().zip(fields) {
        *dst = gostd::strconv::parse_float(gostd::strings::trim_space(f), 64)
            .map_err(|_| gostd::errorf!("--region is four numbers: {} is not one", q(f)))?;
    }
    Ok(out)
}
