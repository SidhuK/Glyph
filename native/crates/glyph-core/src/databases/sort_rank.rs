use crate::note_properties::workflow::{PRIORITY, STATUS};

pub(super) fn status_rank(value: &str) -> Option<usize> {
    STATUS.rank(value)
}

pub(super) fn priority_rank(value: &str) -> Option<usize> {
    PRIORITY.rank(value)
}

#[cfg(test)]
mod tests {
    use super::{priority_rank, status_rank};

    #[test]
    fn status_aliases_share_a_rank() {
        assert_eq!(status_rank("Done"), status_rank("completed"));
        assert_eq!(status_rank("in_progress"), status_rank("In-Progress"));
        assert_eq!(status_rank("active"), status_rank("in progress"));
        assert!(status_rank("todo") < status_rank("in review"));
        assert!(status_rank("done") < status_rank("archived"));
        assert_eq!(status_rank("idea"), None);
        assert_eq!(status_rank("  "), None);
    }

    #[test]
    fn priority_ranks_follow_urgency() {
        assert_eq!(priority_rank("No"), Some(0));
        assert_eq!(priority_rank("none"), Some(0));
        assert_eq!(priority_rank("Med"), Some(2));
        assert_eq!(priority_rank("High"), Some(3));
        assert_eq!(priority_rank("Urgent"), Some(4));
        assert_eq!(priority_rank("critical"), None);
    }
}
