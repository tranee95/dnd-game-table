//! Choosing which monitor shows the table.

/// What the app knows about a connected monitor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorInfo {
    pub name: String,
    pub is_primary: bool,
    pub width_px: u32,
    pub height_px: u32,
}

/// Where the table window goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableMonitor {
    /// A separate monitor (the TV), by index in the list.
    Separate(usize),
    /// Only one monitor is visible. On Windows this usually means the TV duplicates the
    /// laptop screen; the GM must switch Windows to "Extend". The index is that one monitor.
    OnlyOne(usize),
    /// No monitors reported yet.
    NotFound,
}

/// Picks the table monitor.
///
/// Order: the monitor remembered by name from the last run, then the first non-primary
/// monitor, then the only monitor with a warning.
#[must_use]
pub fn choose_table_monitor(monitors: &[MonitorInfo], remembered: Option<&str>) -> TableMonitor {
    if let [_] = monitors {
        return TableMonitor::OnlyOne(0);
    }
    let by_name = remembered.and_then(|name| {
        monitors
            .iter()
            .position(|m| !m.is_primary && m.name == name)
    });
    by_name
        .or_else(|| monitors.iter().position(|m| !m.is_primary))
        .map_or(TableMonitor::NotFound, TableMonitor::Separate)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(name: &str, is_primary: bool) -> MonitorInfo {
        MonitorInfo {
            name: name.to_owned(),
            is_primary,
            width_px: 2560,
            height_px: 1440,
        }
    }

    #[test]
    fn no_monitors() {
        assert_eq!(choose_table_monitor(&[], None), TableMonitor::NotFound);
    }

    #[test]
    fn single_monitor_warns() {
        let list = [mon("Laptop", true)];
        assert_eq!(choose_table_monitor(&list, None), TableMonitor::OnlyOne(0));
        assert_eq!(
            choose_table_monitor(&list, Some("Laptop")),
            TableMonitor::OnlyOne(0)
        );
    }

    #[test]
    fn picks_first_non_primary() {
        let list = [mon("Laptop", true), mon("TV", false), mon("Other", false)];
        assert_eq!(choose_table_monitor(&list, None), TableMonitor::Separate(1));
    }

    #[test]
    fn remembered_name_wins() {
        let list = [mon("Laptop", true), mon("TV", false), mon("Other", false)];
        assert_eq!(
            choose_table_monitor(&list, Some("Other")),
            TableMonitor::Separate(2)
        );
    }

    #[test]
    fn unknown_remembered_name_falls_back() {
        let list = [mon("TV", false), mon("Laptop", true)];
        assert_eq!(
            choose_table_monitor(&list, Some("Gone")),
            TableMonitor::Separate(0)
        );
    }

    #[test]
    fn remembered_primary_is_ignored_when_tv_exists() {
        let list = [mon("Laptop", true), mon("TV", false)];
        assert_eq!(
            choose_table_monitor(&list, Some("Laptop")),
            TableMonitor::Separate(1)
        );
    }
}
