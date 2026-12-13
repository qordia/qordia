//! What the user may take out of a window. The manifest and each level of policy say, and what
//! [`Protection::and`] makes of them holds.

use qordia_types::manifest_v1::Allowance;

/// What the user may take out of a window: by default, everything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Protection {
    /// Screenshots, recordings and shared screens of it.
    pub capture: Allowance,
    /// Printing its pages.
    pub print: Allowance,
    /// Saving files from its pages.
    pub download: Allowance,
}

impl Protection {
    /// What both this and `other` allow.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        // The schema lists the strictest last.
        Self {
            capture: self.capture.max(other.capture),
            print: self.print.max(other.print),
            download: self.download.max(other.download),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strictest_wins() {
        let (free, blocked) = (Protection::default(), Allowance::Block);
        let capture = Protection {
            capture: blocked,
            ..free
        };
        let print = Protection {
            print: blocked,
            ..free
        };
        let both = Protection {
            capture: blocked,
            ..print
        };
        assert_eq!(capture.and(print), both);
        assert_eq!(print.and(capture), both);
        assert_eq!(free.and(free), free);
    }
}
