//! Versions and requirements for registry dependencies (RFC-015, RFC-019). `N`, `N.N` and `N.N.N`, and on a full
//! `N.N.N` a pre-release tag (`1.0.0-rc.1`) ordered as in semver 2.0.0. Build metadata (`+x`) is not accepted.
use std::cmp::Ordering;

/// A pre-release identifier. Numeric ones sort below alphanumeric ones (variant order), as semver says.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Ident {
    Num(u64),
    Alpha(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Version {
    pub nums: [u64; 3],
    pre: Vec<Ident>,
}

impl Version {
    pub(crate) fn parse(s: &str) -> Result<Version, String> {
        parse_parts(s).map(|(v, _)| v)
    }

    fn release(nums: [u64; 3]) -> Version {
        Version { nums, pre: vec![] }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let [a, b, c] = self.nums;
        write!(f, "{a}.{b}.{c}")?;
        for (i, id) in self.pre.iter().enumerate() {
            let sep = if i == 0 { '-' } else { '.' };
            match id {
                Ident::Num(n) => write!(f, "{sep}{n}")?,
                Ident::Alpha(a) => write!(f, "{sep}{a}")?,
            }
        }
        Ok(())
    }
}

// A release sorts above any of its pre-releases; otherwise identifiers compare left to right, a shorter list first.
impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        self.nums.cmp(&o.nums).then_with(|| match (self.pre.is_empty(), o.pre.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => self.pre.cmp(&o.pre),
        })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

/// The version with zero-filled missing components, and how many components were written.
fn parse_parts(s: &str) -> Result<(Version, usize), String> {
    let bad = || format!("`{s}` is not a version like 1, 1.2, 1.2.3 or 1.2.3-rc.1");
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() > 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) || (pre.is_some() && parts.len() != 3) {
        return Err(bad());
    }
    let mut nums = [0u64; 3];
    for (i, p) in parts.iter().enumerate() {
        nums[i] = p.parse().map_err(|_| format!("`{s}` is out of range"))?;
    }
    let pre = match pre {
        None => vec![],
        Some(p) => p
            .split('.')
            .map(|id| match id {
                "" => Err(bad()),
                _ if !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') => Err(bad()),
                _ if id.bytes().all(|b| b.is_ascii_digit()) => if id.len() == 1 || !id.starts_with('0') { id.parse().map(Ident::Num).map_err(|_| format!("`{s}` is out of range")) } else { Err(bad()) },
                _ => Ok(Ident::Alpha(id.to_string())),
            })
            .collect::<Result<_, _>>()?,
    };
    Ok((Version { nums, pre }, parts.len()))
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
}

/// A requirement: every bound must hold. `*` has no bounds.
#[derive(Clone, Debug)]
pub(crate) struct Req {
    pub text: String,
    bounds: Vec<(Op, Version)>,
}

impl Req {
    pub(crate) fn parse(text: &str) -> Result<Req, String> {
        let text = text.trim();
        let mut bounds = vec![];
        if text != "*" {
            for c in text.split(',') {
                comparator(c.trim(), &mut bounds).map_err(|e| format!("bad requirement `{text}`: {e}"))?;
            }
        }
        Ok(Req { text: text.into(), bounds })
    }

    /// A pre-release matches only a requirement that names a pre-release of the same `N.N.N`, so a range
    /// (`^1`, `*`) never selects a release candidate by accident.
    pub(crate) fn matches(&self, v: &Version) -> bool {
        if !v.pre.is_empty() && !self.bounds.iter().any(|(_, b)| !b.pre.is_empty() && b.nums == v.nums) {
            return false;
        }
        self.bounds.iter().all(|(op, b)| match (op, v.cmp(b)) {
            (Op::Ge, o) => o != Ordering::Less,
            (Op::Gt, o) => o == Ordering::Greater,
            (Op::Le, o) => o != Ordering::Greater,
            (Op::Lt, o) => o == Ordering::Less,
            (Op::Eq, o) => o == Ordering::Equal,
        })
    }

    /// A bare version or `=version`: the publisher named one release.
    pub(crate) fn is_exact(&self) -> bool {
        matches!(self.bounds[..], [(Op::Eq, _)])
    }
}

fn comparator(c: &str, out: &mut Vec<(Op, Version)>) -> Result<(), String> {
    let (op, rest) = ["^", "~", ">=", "<=", ">", "<", "="].iter().find_map(|o| c.strip_prefix(o).map(|r| (*o, r))).unwrap_or(("", c));
    let (v, k) = parse_parts(rest.trim())?;
    let [a, b, c3] = v.nums;
    match op {
        "" | "=" => out.push((Op::Eq, v)),
        ">=" => out.push((Op::Ge, v)),
        ">" => out.push((Op::Gt, v)),
        "<=" => out.push((Op::Le, v)),
        "<" => out.push((Op::Lt, v)),
        "~" => {
            out.push((Op::Ge, v));
            out.push((Op::Lt, Version::release(if k == 1 { [a + 1, 0, 0] } else { [a, b + 1, 0] })));
        }
        _ => {
            // caret: the leftmost non-zero written component may not change
            if a == 0 && b == 0 && k == 3 {
                out.push((Op::Eq, Version::release([0, 0, c3])));
            } else {
                out.push((Op::Ge, v));
                out.push((Op::Lt, Version::release(if a > 0 || k == 1 { [a + 1, 0, 0] } else { [0, b + 1, 0] })));
            }
        }
    }
    Ok(())
}

/// The highest version satisfying every requirement. Withdrawn versions are skipped unless a requirement names
/// one exact version, which still installs (with a warning from the caller).
pub(crate) fn pick(reqs: &[Req], versions: &[(String, bool)]) -> Option<String> {
    let best = |allow_withdrawn: bool| {
        versions
            .iter()
            .filter(|(_, withdrawn)| allow_withdrawn || !withdrawn)
            .filter_map(|(s, _)| Version::parse(s).ok().map(|v| (v, s)))
            .filter(|(v, _)| reqs.iter().all(|r| r.matches(v)))
            .max_by(|a, b| a.0.cmp(&b.0))
            .map(|(_, s)| s.clone())
    };
    best(false).or_else(|| if reqs.iter().any(Req::is_exact) { best(true) } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(req: &str, v: &str) -> bool {
        Req::parse(req).unwrap().matches(&Version::parse(v).unwrap())
    }

    #[test]
    fn caret() {
        assert!(ok("^1.2.3", "1.9.0") && ok("^1.2.3", "1.2.3") && !ok("^1.2.3", "2.0.0") && !ok("^1.2.3", "1.2.2"));
        assert!(ok("^0.2.3", "0.2.9") && !ok("^0.2.3", "0.3.0"));
        assert!(ok("^0.0.3", "0.0.3") && !ok("^0.0.3", "0.0.4"));
        assert!(ok("^1", "1.5.0") && !ok("^1", "2.0.0") && ok("^0", "0.9.0") && !ok("^0", "1.0.0"));
    }

    #[test]
    fn tilde_ranges_exact_and_star() {
        assert!(ok("~1.2.3", "1.2.9") && !ok("~1.2.3", "1.3.0") && ok("~1", "1.9.9") && !ok("~1", "2.0.0"));
        assert!(ok(">=1.2,<2", "1.5.0") && !ok(">=1.2,<2", "2.0.0") && !ok(">1.2.3", "1.2.3") && ok("<=1.2.3", "1.2.3"));
        assert!(ok("1.2.3", "1.2.3") && !ok("1.2.3", "1.2.4") && ok("1.2", "1.2.0") && ok("=1", "1.0.0"));
        assert!(ok("*", "9.9.9"));
    }

    #[test]
    fn prerelease_precedence_is_semver() {
        // the ordering example from the semver 2.0.0 spec
        let order = ["1.0.0-alpha", "1.0.0-alpha.1", "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11", "1.0.0-rc.1", "1.0.0"];
        for w in order.windows(2) {
            assert!(Version::parse(w[0]).unwrap() < Version::parse(w[1]).unwrap(), "{} < {}", w[0], w[1]);
        }
        assert!(Version::parse("1.0.0-rc.1").unwrap() > Version::parse("0.9.9").unwrap());
        assert_eq!(Version::parse("1.0.0-rc.1").unwrap().to_string(), "1.0.0-rc.1");
    }

    #[test]
    fn prerelease_only_matches_a_requirement_that_names_one() {
        assert!(!ok("^1", "1.5.0-rc.1") && !ok("*", "1.0.0-rc.1") && !ok(">=1.0.0", "1.0.0-rc.1"));
        assert!(ok("1.0.0-rc.1", "1.0.0-rc.1") && !ok("1.0.0-rc.1", "1.0.0-rc.2") && !ok("1.0.0-rc.1", "1.0.0"));
        assert!(ok(">=1.0.0-rc.1", "1.0.0-rc.2") && ok(">=1.0.0-rc.1", "1.0.0") && !ok(">=1.0.0-rc.1", "1.0.1-rc.1"));
        let vs: Vec<(String, bool)> = [("1.0.0", false), ("1.1.0-rc.1", false)].iter().map(|(v, y)| (v.to_string(), *y)).collect();
        assert_eq!(pick(&[Req::parse("^1").unwrap()], &vs).as_deref(), Some("1.0.0"), "a range never picks a pre-release");
    }

    #[test]
    fn parse_errors() {
        for bad in ["1.2-rc.1", "1.2.3-", "1.2.3-a..b", "1.2.3-01", "1.2.3-a_b", "1.2.3+build", "^", "1.2.3.4", ">=", "", "1,,2", "a.b", "^1.x"] {
            assert!(Req::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pick_takes_the_highest_non_withdrawn() {
        let vs: Vec<(String, bool)> = [("1.0.0", false), ("1.2.0", false), ("1.3.0", true), ("2.0.0", false), ("1.10.0", false)].iter().map(|(v, y)| (v.to_string(), *y)).collect();
        assert_eq!(pick(&[Req::parse("^1").unwrap()], &vs).as_deref(), Some("1.10.0"));
        assert_eq!(pick(&[Req::parse("^1").unwrap(), Req::parse("<1.2.0").unwrap()], &vs).as_deref(), Some("1.0.0"));
        assert_eq!(pick(&[Req::parse("3").unwrap()], &vs), None);
        assert_eq!(pick(&[Req::parse("1.3.0").unwrap()], &vs).as_deref(), Some("1.3.0"), "an exact requirement may name a withdrawn version");
        assert_eq!(pick(&[Req::parse("~1.3").unwrap()], &vs), None, "a range never picks a withdrawn version");
    }
}
