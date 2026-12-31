//! Accounting only. These totals never grant permission or select files.
//! Snapshot and live breakdowns describe separate stages and are not additive.
use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct Size {
    pub files: u64,
    pub bytes: u64,
    pub known_allocated: u64,
    pub unknown_allocations: u64,
}
impl Size {
    pub(crate) fn add(&mut self, bytes: u64, allocated: Option<u64>) {
        self.files += 1;
        self.bytes = self.bytes.saturating_add(bytes);
        if let Some(n) = allocated {
            self.known_allocated = self.known_allocated.saturating_add(n);
        } else {
            self.unknown_allocations += 1
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Coverage {
    pub protected: Size,
    pub missing_location: Size,
    pub missing_digest: Size,
    pub pending: Size,
    pub outside_rules: Size,
    pub busy: Size,
    pub unavailable: Size,
    pub changed: Size,
    pub candidate: Size,
    pub review: Size,
    pub beyond_limit: Size,
}
impl Coverage {
    pub(crate) fn snapshot(
        &mut self,
        advice: Option<&str>,
        verified: bool,
        bytes: u64,
        allocated: Option<u64>,
    ) {
        let bucket = match advice {
            Some("protect") => &mut self.protected,
            None => &mut self.missing_location,
            _ if !verified => &mut self.missing_digest,
            _ => &mut self.pending,
        };
        bucket.add(bytes, allocated);
    }
    pub fn total(&self) -> Size {
        let mut total = Size::default();
        for row in [
            self.protected,
            self.missing_location,
            self.missing_digest,
            self.pending,
            self.outside_rules,
            self.busy,
            self.unavailable,
            self.changed,
            self.candidate,
            self.review,
            self.beyond_limit,
        ] {
            total.files += row.files;
            total.bytes = total.bytes.saturating_add(row.bytes);
            total.known_allocated = total.known_allocated.saturating_add(row.known_allocated);
            total.unknown_allocations += row.unknown_allocations;
        }
        total
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_and_unknown_allocations_are_not_double_counted() {
        let mut stats = Coverage::default();
        stats.snapshot(Some("protect"), false, 5, Some(4096));
        stats.snapshot(None, false, 7, None);
        stats.snapshot(Some("keep"), false, 9, Some(0));
        stats.snapshot(Some("temporary"), true, 11, None);
        assert_eq!(
            stats.total(),
            Size {
                files: 4,
                bytes: 32,
                known_allocated: 4096,
                unknown_allocations: 2
            }
        );
        assert_eq!(stats.protected.bytes, 5);
        assert_eq!(stats.missing_location.bytes, 7);
        assert_eq!(stats.missing_digest.bytes, 9);
        assert_eq!(stats.pending.bytes, 11);
        assert_eq!(stats.candidate.files, 0);
    }
}
