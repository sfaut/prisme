//! Versions of Prisme: the `vX.Y.Z` of the tags of the releases, read and
//! compared.
//!
//! A version has three numbers and no suffix, as the tags of the repository
//! (`docs/roadmaps/UPDATE.md`): a tag that has another form is no version of
//! Prisme and is ignored.

use std::fmt;

/// A version of Prisme: `major.minor.patch`, ordered by those numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Version {
    /// First number.
    pub major: u64,
    /// Second number.
    pub minor: u64,
    /// Third number.
    pub patch: u64,
}

impl Version {
    /// Version of this executable, that of the workspace.
    pub(crate) fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("the version of the workspace is x.y.z")
    }

    /// Reads `v0.20.0` or `0.20.0`; `None` for any other text (a suffix, a
    /// missing number, a sign, a leading zero...).
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let mut numbers = text.strip_prefix('v').unwrap_or(text).split('.');
        let version = Self {
            major: number(numbers.next()?)?,
            minor: number(numbers.next()?)?,
            patch: number(numbers.next()?)?,
        };
        numbers.next().is_none().then_some(version)
    }

    /// Tag of the release of this version (`v0.20.0`).
    pub(crate) fn tag(self) -> String {
        format!("v{self}")
    }
}

impl fmt::Display for Version {
    /// Writes `0.20.0`, without the `v` of the tags.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// A number of a version: digits only, without a leading zero.
fn number(text: &str) -> Option<u64> {
    let canonical = !text.is_empty()
        && text.bytes().all(|byte| byte.is_ascii_digit())
        && (text == "0" || !text.starts_with('0'));
    canonical.then(|| text.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_tag_and_a_bare_version() {
        let expected = Version {
            major: 0,
            minor: 20,
            patch: 1,
        };
        assert_eq!(Version::parse("v0.20.1"), Some(expected));
        assert_eq!(Version::parse("0.20.1"), Some(expected));
        assert_eq!(expected.tag(), "v0.20.1");
        assert_eq!(expected.to_string(), "0.20.1");
    }

    #[test]
    fn refuses_what_is_no_version_of_prisme() {
        for text in [
            "",
            "v",
            "1",
            "1.2",
            "1.2.3.4",
            "v1.2.3-rc.1",
            "1.2.3+build",
            "1.2.x",
            "01.2.3",
            "1.-2.3",
            "1..3",
            " 1.2.3",
            "V1.2.3",
        ] {
            assert_eq!(Version::parse(text), None, "{text:?}");
        }
    }

    #[test]
    fn compares_number_by_number() {
        let version = |text: &str| Version::parse(text).unwrap();
        assert!(version("0.9.0") < version("0.10.0"));
        assert!(version("0.20.0") < version("0.20.1"));
        assert!(version("0.20.9") < version("1.0.0"));
        assert_eq!(version("2.0.0"), version("v2.0.0"));
    }

    #[test]
    fn knows_its_own_version() {
        assert_eq!(Version::current().to_string(), env!("CARGO_PKG_VERSION"));
    }
}
