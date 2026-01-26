//! Number formatting utilities.

use chrono::{DateTime, Utc};

/// Format a timestamp as relative time (e.g., "2 minutes ago", "3 days ago")
pub fn format_relative_time(time: DateTime<Utc>) -> String {
    let now = Utc::now();
    let duration = now.signed_duration_since(time);

    let seconds = duration.num_seconds();
    if seconds < 60 {
        return "just now".to_string();
    }

    let minutes = duration.num_minutes();
    if minutes < 60 {
        return format!(
            "{} minute{} ago",
            minutes,
            if minutes == 1 { "" } else { "s" }
        );
    }

    let hours = duration.num_hours();
    if hours < 24 {
        return format!("{} hour{} ago", hours, if hours == 1 { "" } else { "s" });
    }

    let days = duration.num_days();
    if days < 30 {
        return format!("{} day{} ago", days, if days == 1 { "" } else { "s" });
    }

    let months = days / 30;
    if months < 12 {
        return format!(
            "{} month{} ago",
            months,
            if months == 1 { "" } else { "s" }
        );
    }

    let years = days / 365;
    format!("{} year{} ago", years, if years == 1 { "" } else { "s" })
}

/// Format a timestamp as compact relative time (e.g., "2m ago", "3d ago")
pub fn format_relative_time_compact(time: DateTime<Utc>) -> String {
    let now = Utc::now();
    let duration = now.signed_duration_since(time);

    let seconds = duration.num_seconds();
    if seconds < 60 {
        return "just now".to_string();
    }

    let minutes = duration.num_minutes();
    if minutes < 60 {
        return format!("{}m ago", minutes);
    }

    let hours = duration.num_hours();
    if hours < 24 {
        return format!("{}h ago", hours);
    }

    let days = duration.num_days();
    if days < 7 {
        return format!("{}d ago", days);
    }

    let weeks = days / 7;
    if weeks < 4 {
        return format!("{}w ago", weeks);
    }

    // Fall back to date format for older times
    time.format("%b %d").to_string()
}

/// Format a number with thousand separators based on locale.
pub fn format_with_separators(num: i64) -> String {
    let s = num.abs().to_string();
    let mut result = String::with_capacity(s.len() + s.len() / 3);

    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if i > 0 && (chars.len() - i).is_multiple_of(3) {
            result.push(',');
        }
        result.push(*c);
    }

    if num < 0 {
        format!("-{result}")
    } else {
        result
    }
}

/// Format bytes as human-readable string.
pub fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{bytes} B")
    }
}

/// Format duration as human-readable string.
pub fn format_duration_short(millis: u64) -> String {
    if millis < 1000 {
        format!("{millis}ms")
    } else if millis < 60_000 {
        format!("{:.1}s", millis as f64 / 1000.0)
    } else if millis < 3_600_000 {
        let mins = millis / 60_000;
        let secs = (millis % 60_000) / 1000;
        format!("{mins}m {secs}s")
    } else {
        let hours = millis / 3_600_000;
        let mins = (millis % 3_600_000) / 60_000;
        format!("{hours}h {mins}m")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeDelta;

    #[test]
    fn test_format_relative_time() {
        let now = Utc::now();

        // Just now
        assert_eq!(format_relative_time(now), "just now");
        assert_eq!(
            format_relative_time(now - TimeDelta::seconds(30)),
            "just now"
        );

        // Minutes
        assert_eq!(
            format_relative_time(now - TimeDelta::minutes(1)),
            "1 minute ago"
        );
        assert_eq!(
            format_relative_time(now - TimeDelta::minutes(5)),
            "5 minutes ago"
        );

        // Hours
        assert_eq!(
            format_relative_time(now - TimeDelta::hours(1)),
            "1 hour ago"
        );
        assert_eq!(
            format_relative_time(now - TimeDelta::hours(5)),
            "5 hours ago"
        );

        // Days
        assert_eq!(format_relative_time(now - TimeDelta::days(1)), "1 day ago");
        assert_eq!(
            format_relative_time(now - TimeDelta::days(5)),
            "5 days ago"
        );

        // Months
        assert_eq!(
            format_relative_time(now - TimeDelta::days(30)),
            "1 month ago"
        );
        assert_eq!(
            format_relative_time(now - TimeDelta::days(60)),
            "2 months ago"
        );

        // Years
        assert_eq!(
            format_relative_time(now - TimeDelta::days(365)),
            "1 year ago"
        );
        assert_eq!(
            format_relative_time(now - TimeDelta::days(730)),
            "2 years ago"
        );
    }

    #[test]
    fn test_format_relative_time_compact() {
        let now = Utc::now();

        // Just now
        assert_eq!(format_relative_time_compact(now), "just now");

        // Minutes
        assert_eq!(
            format_relative_time_compact(now - TimeDelta::minutes(5)),
            "5m ago"
        );

        // Hours
        assert_eq!(
            format_relative_time_compact(now - TimeDelta::hours(2)),
            "2h ago"
        );

        // Days
        assert_eq!(
            format_relative_time_compact(now - TimeDelta::days(3)),
            "3d ago"
        );

        // Weeks
        assert_eq!(
            format_relative_time_compact(now - TimeDelta::days(14)),
            "2w ago"
        );
    }

    #[test]
    fn test_format_with_separators() {
        assert_eq!(format_with_separators(0), "0");
        assert_eq!(format_with_separators(123), "123");
        assert_eq!(format_with_separators(1234), "1,234");
        assert_eq!(format_with_separators(1234567), "1,234,567");
        assert_eq!(format_with_separators(-1234), "-1,234");
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1048576), "1.0 MB");
        assert_eq!(format_bytes(1073741824), "1.0 GB");
    }

    #[test]
    fn test_format_duration_short() {
        assert_eq!(format_duration_short(500), "500ms");
        assert_eq!(format_duration_short(1500), "1.5s");
        assert_eq!(format_duration_short(90000), "1m 30s");
        assert_eq!(format_duration_short(3660000), "1h 1m");
    }
}
