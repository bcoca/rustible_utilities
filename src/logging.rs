//! logging for modules.
//!
//! Ansible parses everything a module writes to **standard output** as its
//! result, so diagnostics must never go there. All logging in this crate goes
//! to standard error, prefixed with the module name, the process id and a UTC
//! timestamp.

use std::fmt::Display;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::args::AnsibleArgs;

/// Timestamp format used for debug messages, in `strftime` notation.
pub const DATE_FORMAT_STR: &str = "%Y-%m-%d %H:%M:%S";

/// Write a debug message to standard error when `_ansible_debug` is set.
///
/// Messages are suppressed entirely when `_ansible_no_log` is set, matching
/// `AnsibleModule.log()`, which must not leak no-log values.
pub fn debug(args: &AnsibleArgs, msg: impl Display) {
    if !args.debug() || args.no_log() {
        return;
    }

    let module_name = match args.module_name() {
        "" => "unknown",
        name => name,
    };
    eprintln!(
        "[DEBUG] {} (pid:{}) [{}]: {}",
        module_name,
        std::process::id(),
        timestamp(),
        msg
    );
}

/// Write a warning to standard error, whatever `_ansible_debug` says.
///
/// The warning still belongs in the result: use
/// [`ModuleResult::warn`](crate::ModuleResult::warn) for that.
pub fn warn(args: &AnsibleArgs, msg: impl Display) {
    if args.no_log() {
        return;
    }

    let module_name = match args.module_name() {
        "" => "unknown",
        name => name,
    };
    eprintln!(
        "[WARNING] {} (pid:{}) [{}]: {}",
        module_name,
        std::process::id(),
        timestamp(),
        msg
    );
}

/// Current UTC time formatted as `YYYY-MM-DD HH:MM:SS`.
///
/// Hand rolled to keep this crate dependency free; Ansible modules only ever
/// need a coarse, sortable timestamp.
pub fn timestamp() -> String {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let seconds = elapsed.as_secs() as i64;
    let (year, month, day) = civil_from_days(seconds.div_euclid(86_400));
    let second_of_day = seconds.rem_euclid(86_400);

    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        second_of_day / 3_600,
        (second_of_day % 3_600) / 60,
        second_of_day % 60
    )
}

/// Convert a day count since 1970-01-01 into a civil date.
///
/// Howard Hinnant's `civil_from_days` algorithm; valid for the whole range of
/// `i64` days, so no overflow surprises.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = (days - era * 146_097) as u64;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era as i64 + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;

    (year + i64::from(month <= 2), month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_epoch_and_leap_days() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_782), (2024, 2, 29));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
    }

    #[test]
    fn timestamp_has_the_expected_shape() {
        let timestamp = timestamp();
        assert_eq!(timestamp.len(), 19, "{timestamp}");
        assert_eq!(&timestamp[4..5], "-");
        assert_eq!(&timestamp[10..11], " ");
    }
}
