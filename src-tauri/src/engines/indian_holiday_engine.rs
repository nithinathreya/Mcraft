//! Indian Holiday Sync & Instructional-Day Compliance Engine.
//! Integrates with `shrinivas-sn/calendar-api` (no API key required) with
//! full local-first SQLCipher caching and deterministic offline fallback.

use crate::domain::attendance::AttendanceHolidayPayload;
use crate::error::AppError;
use chrono::{Datelike, Duration, NaiveDate, Utc, Weekday};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

pub const DEFAULT_CALENDAR_API_BASE_URL: &str = "https://calendar-api-d7a8.onrender.com";

#[derive(Debug, Clone, Copy, Serialize)]
pub struct IndianRegionSpec {
    pub code: &'static str,
    pub label: &'static str,
    pub category: &'static str, // "central" | "state" | "ut"
}

pub const INDIAN_CALENDAR_REGIONS: &[IndianRegionSpec] = &[
    IndianRegionSpec { code: "CENTRAL", label: "Central Government (DoPT)", category: "central" },
    IndianRegionSpec { code: "AP", label: "Andhra Pradesh", category: "state" },
    IndianRegionSpec { code: "AR", label: "Arunachal Pradesh", category: "state" },
    IndianRegionSpec { code: "AS", label: "Assam", category: "state" },
    IndianRegionSpec { code: "BR", label: "Bihar", category: "state" },
    IndianRegionSpec { code: "CG", label: "Chhattisgarh", category: "state" },
    IndianRegionSpec { code: "GA", label: "Goa", category: "state" },
    IndianRegionSpec { code: "GJ", label: "Gujarat", category: "state" },
    IndianRegionSpec { code: "HR", label: "Haryana", category: "state" },
    IndianRegionSpec { code: "HP", label: "Himachal Pradesh", category: "state" },
    IndianRegionSpec { code: "JH", label: "Jharkhand", category: "state" },
    IndianRegionSpec { code: "KA", label: "Karnataka", category: "state" },
    IndianRegionSpec { code: "KL", label: "Kerala", category: "state" },
    IndianRegionSpec { code: "MP", label: "Madhya Pradesh", category: "state" },
    IndianRegionSpec { code: "MH", label: "Maharashtra", category: "state" },
    IndianRegionSpec { code: "MN", label: "Manipur", category: "state" },
    IndianRegionSpec { code: "ML", label: "Meghalaya", category: "state" },
    IndianRegionSpec { code: "MZ", label: "Mizoram", category: "state" },
    IndianRegionSpec { code: "NL", label: "Nagaland", category: "state" },
    IndianRegionSpec { code: "OR", label: "Odisha", category: "state" },
    IndianRegionSpec { code: "PB", label: "Punjab", category: "state" },
    IndianRegionSpec { code: "RJ", label: "Rajasthan", category: "state" },
    IndianRegionSpec { code: "SK", label: "Sikkim", category: "state" },
    IndianRegionSpec { code: "TN", label: "Tamil Nadu", category: "state" },
    IndianRegionSpec { code: "TS", label: "Telangana", category: "state" },
    IndianRegionSpec { code: "TR", label: "Tripura", category: "state" },
    IndianRegionSpec { code: "UP", label: "Uttar Pradesh", category: "state" },
    IndianRegionSpec { code: "UK", label: "Uttarakhand", category: "state" },
    IndianRegionSpec { code: "WB", label: "West Bengal", category: "state" },
    IndianRegionSpec { code: "AN", label: "Andaman & Nicobar Islands", category: "ut" },
    IndianRegionSpec { code: "CH", label: "Chandigarh", category: "ut" },
    IndianRegionSpec { code: "DN", label: "Dadra & Nagar Haveli and Daman & Diu", category: "ut" },
    IndianRegionSpec { code: "DL", label: "Delhi (NCT)", category: "ut" },
    IndianRegionSpec { code: "JK", label: "Jammu & Kashmir", category: "ut" },
    IndianRegionSpec { code: "LA", label: "Ladakh", category: "ut" },
    IndianRegionSpec { code: "LD", label: "Lakshadweep", category: "ut" },
    IndianRegionSpec { code: "PY", label: "Puducherry", category: "ut" },
];

pub fn region_label(code: &str) -> &'static str {
    let upper = code.trim().to_ascii_uppercase();
    INDIAN_CALENDAR_REGIONS
        .iter()
        .find(|r| r.code == upper)
        .map(|r| r.label)
        .unwrap_or("India")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcademicCalendarConfig {
    #[serde(default = "default_ay")]
    pub academic_year: String,
    #[serde(default = "default_term_start")]
    pub term_start_date: String,
    #[serde(default = "default_term_end")]
    pub term_end_date: String,
    #[serde(default = "default_region")]
    pub region_code: String,
    #[serde(default = "default_true")]
    pub include_central: bool,
    #[serde(default = "default_true")]
    pub include_restricted: bool,
    #[serde(default = "default_sat_policy")]
    pub saturday_policy: String, // "working" | "second_fourth_off" | "all_off"
    #[serde(default = "default_target_days")]
    pub target_instructional_days: u32,
    #[serde(default)]
    pub api_base_url: Option<String>,
    #[serde(default)]
    pub last_synced_at: Option<String>,
}

fn default_ay() -> String {
    "2026-2027".to_string()
}
fn default_term_start() -> String {
    "2026-06-01".to_string()
}
fn default_term_end() -> String {
    "2027-04-30".to_string()
}
fn default_region() -> String {
    "KA".to_string()
}
fn default_true() -> bool {
    true
}
fn default_sat_policy() -> String {
    "second_fourth_off".to_string()
}
fn default_target_days() -> u32 {
    220
}

impl Default for AcademicCalendarConfig {
    fn default() -> Self {
        Self {
            academic_year: default_ay(),
            term_start_date: default_term_start(),
            term_end_date: default_term_end(),
            region_code: default_region(),
            include_central: true,
            include_restricted: true,
            saturday_policy: default_sat_policy(),
            target_instructional_days: default_target_days(),
            api_base_url: None,
            last_synced_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkingDaysSummary {
    pub from_date: String,
    pub to_date: String,
    pub total_calendar_days: u32,
    pub sundays: u32,
    pub off_saturdays: u32,
    pub gazetted_holidays_on_workdays: u32,
    pub restricted_holidays_count: u32,
    pub vacation_days: u32,
    pub exam_days: u32,
    pub net_instructional_days: u32,
    pub target_instructional_days: u32,
    pub compliance_status: String, // "on_track" | "shortfall_warning"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DateConflictCheck {
    pub date: String,
    pub is_working_day: bool,
    pub is_weekend: bool,
    pub is_holiday: bool,
    pub holidays: Vec<AttendanceHolidayPayload>,
    pub scheduled_exams_count: usize,
    pub scheduled_assignments_count: usize,
    pub warning_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NextHolidayInfo {
    pub holiday: AttendanceHolidayPayload,
    pub days_until: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HolidaySyncResult {
    pub synced_count: usize,
    pub gazetted_count: usize,
    pub restricted_count: usize,
    pub source: String, // "india_calendar_api" | "offline_fallback"
    pub last_synced_at: String,
    pub warning: Option<String>,
}

pub fn slugify_holiday(name: &str) -> String {
    let mut s = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !s.is_empty() {
            s.push('_');
            last_dash = true;
        }
    }
    s.trim_matches('_').chars().take(36).collect()
}

pub fn deterministic_holiday_id(region_code: &str, date: &str, name: &str) -> String {
    format!(
        "in_hol_{}_{}_{}",
        region_code.trim().to_ascii_lowercase(),
        date.replace('-', ""),
        slugify_holiday(name)
    )
}

/// Exact Indian school Saturday rule:
/// - "all_off": every Saturday
/// - "second_fourth_off": Saturdays falling on day 8..=14 or 22..=28
/// - "working": no Saturday off
pub fn is_off_saturday(date: NaiveDate, policy: &str) -> bool {
    if date.weekday() != Weekday::Sat {
        return false;
    }
    match policy.trim().to_ascii_lowercase().as_str() {
        "all_off" => true,
        "second_fourth_off" => {
            let d = date.day();
            (8..=14).contains(&d) || (22..=28).contains(&d)
        }
        _ => false,
    }
}

pub fn is_non_optional_closure(kind: &str, is_optional: bool) -> bool {
    if is_optional || kind == "restricted_holiday" {
        return false;
    }
    matches!(kind, "gazetted_holiday" | "public_holiday" | "vacation")
}

/// Parses either `{ holidays: [...] }` or `[...]` from `shrinivas-sn/calendar-api`.
fn parse_api_holidays_json(
    val: &Value,
    academic_year: &str,
    default_region: &str,
) -> Vec<AttendanceHolidayPayload> {
    let arr = val
        .get("holidays")
        .or_else(|| val.get("data"))
        .and_then(|v| v.as_array())
        .or_else(|| val.as_array())
        .cloned()
        .unwrap_or_default();

    let mut out = Vec::new();
    for item in arr {
        let Some(date) = item
            .get("date")
            .and_then(|v| v.as_str())
            .map(|s| s.chars().take(10).collect::<String>())
            .filter(|s| s.len() == 10)
        else {
            continue;
        };
        let Some(name) = item
            .get("name")
            .or_else(|| item.get("title"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
        else {
            continue;
        };

        let raw_type = item
            .get("type")
            .or_else(|| item.get("kind"))
            .or_else(|| item.get("category"))
            .and_then(|v| v.as_str())
            .unwrap_or("gazetted_holiday")
            .to_ascii_lowercase();

        let (kind, is_optional) = if raw_type.contains("restricted")
            || raw_type.contains("optional")
            || raw_type.contains("observance")
        {
            ("restricted_holiday".to_string(), true)
        } else {
            ("gazetted_holiday".to_string(), false)
        };

        let region = item
            .get("region")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(default_region)
            .to_ascii_uppercase();

        let scope = item
            .get("level")
            .or_else(|| item.get("scope"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(if region == "CENTRAL" { "central" } else { "state" })
            .to_ascii_lowercase();

        let description = item
            .get("description")
            .or_else(|| item.get("notes"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| s.to_string());

        out.push(AttendanceHolidayPayload {
            date,
            name,
            kind,
            academic_year: academic_year.to_string(),
            region_code: Some(region),
            holiday_scope: Some(scope),
            source: Some("india_calendar_api".to_string()),
            description,
            is_optional,
            end_date: None,
        });
    }
    out
}

/// Fetches Indian Gazetted & Restricted Holidays for an academic year range
/// from `shrinivas-sn/calendar-api` (`GET /v1/holidays/range`).
pub async fn fetch_holidays_range(
    base_url: Option<&str>,
    start_date: &str,
    end_date: &str,
    region: &str,
    academic_year: &str,
    include_central: bool,
) -> Result<Vec<AttendanceHolidayPayload>, AppError> {
    let base = base_url
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_CALENDAR_API_BASE_URL)
        .trim_end_matches('/');

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| AppError::Network(format!("HTTP client init failed: {e}")))?;

    let region_upper = region.trim().to_ascii_uppercase();
    let mut regions_to_fetch = vec![region_upper.clone()];
    if include_central && region_upper != "CENTRAL" {
        regions_to_fetch.push("CENTRAL".to_string());
    }

    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut merged = Vec::new();
    let mut last_err: Option<String> = None;

    for reg in regions_to_fetch {
        let url = format!(
            "{base}/v1/holidays/range?country=IN&start={start_date}&end={end_date}&region={reg}"
        );
        match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                match resp.json::<Value>().await {
                    Ok(json) => {
                        for h in parse_api_holidays_json(&json, academic_year, &reg) {
                            let key = (h.date.clone(), h.name.trim().to_ascii_lowercase());
                            if seen.insert(key) {
                                merged.push(h);
                            }
                        }
                    }
                    Err(e) => last_err = Some(format!("Invalid JSON from calendar API: {e}")),
                }
            }
            Ok(resp) => {
                last_err = Some(format!("Calendar API HTTP {}", resp.status()));
            }
            Err(e) => {
                last_err = Some(format!("Network error reaching calendar API: {e}"));
            }
        }
    }

    if merged.is_empty() {
        if let Some(err) = last_err {
            return Err(AppError::Network(err));
        }
    }

    merged.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.name.cmp(&b.name)));
    Ok(merged)
}

/// Pure-Rust deterministic offline fallback seeding the 3 statutory Indian National
/// Gazetted Holidays across every calendar year touched by `[start_date, end_date]`.
pub fn seed_offline_national_holidays(
    start_date: &str,
    end_date: &str,
    academic_year: &str,
) -> Vec<AttendanceHolidayPayload> {
    let Ok(start) = NaiveDate::parse_from_str(start_date, "%Y-%m-%d") else {
        return Vec::new();
    };
    let Ok(end) = NaiveDate::parse_from_str(end_date, "%Y-%m-%d") else {
        return Vec::new();
    };
    if end < start {
        return Vec::new();
    }

    let nationals = [
        (1, 26, "Republic Day", "National Gazetted Holiday"),
        (8, 15, "Independence Day", "National Gazetted Holiday"),
        (10, 2, "Gandhi Jayanti", "National Gazetted Holiday"),
    ];

    let mut out = Vec::new();
    for year in start.year()..=end.year() {
        for (m, d, name, desc) in nationals {
            if let Some(nd) = NaiveDate::from_ymd_opt(year, m, d) {
                if nd >= start && nd <= end {
                    out.push(AttendanceHolidayPayload {
                        date: nd.format("%Y-%m-%d").to_string(),
                        name: name.to_string(),
                        kind: "gazetted_holiday".to_string(),
                        academic_year: academic_year.to_string(),
                        region_code: Some("CENTRAL".to_string()),
                        holiday_scope: Some("central".to_string()),
                        source: Some("offline_fallback".to_string()),
                        description: Some(desc.to_string()),
                        is_optional: false,
                        end_date: None,
                    });
                }
            }
        }
    }
    out
}

/// Expands single-day and multi-day (`end_date`) holidays into a per-date map.
fn build_holiday_day_map(
    holidays: &[AttendanceHolidayPayload],
    from: NaiveDate,
    to: NaiveDate,
) -> HashMap<NaiveDate, Vec<&AttendanceHolidayPayload>> {
    let mut map: HashMap<NaiveDate, Vec<&AttendanceHolidayPayload>> = HashMap::new();
    for h in holidays {
        let Ok(h_start) = NaiveDate::parse_from_str(&h.date, "%Y-%m-%d") else {
            continue;
        };
        let h_end = h
            .end_date
            .as_deref()
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .filter(|&e| e >= h_start)
            .unwrap_or(h_start);
        let lo = h_start.max(from);
        let hi = h_end.min(to);
        let mut cur = lo;
        while cur <= hi {
            map.entry(cur).or_default().push(h);
            cur += Duration::days(1);
        }
    }
    map
}

/// Computes CBSE / NEP 2020 net working instructional days across `[from_date, to_date]`.
/// Never double-counts a Gazetted Holiday that falls on a Sunday or off-Saturday.
pub fn compute_working_days_summary(
    from_date: &str,
    to_date: &str,
    config: &AcademicCalendarConfig,
    holidays: &[AttendanceHolidayPayload],
    exam_dates: &HashSet<String>,
) -> Result<WorkingDaysSummary, AppError> {
    let from = NaiveDate::parse_from_str(from_date, "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("Invalid start date: {from_date}")))?;
    let to = NaiveDate::parse_from_str(to_date, "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("Invalid end date: {to_date}")))?;
    if to < from {
        return Err(AppError::Validation("End date must be on or after start date".into()));
    }

    let hmap = build_holiday_day_map(holidays, from, to);
    let mut total_calendar_days = 0u32;
    let mut sundays = 0u32;
    let mut off_saturdays = 0u32;
    let mut gazetted_holidays_on_workdays = 0u32;
    let mut restricted_holidays_count = 0u32;
    let mut vacation_days = 0u32;
    let mut exam_days = 0u32;
    let mut net_instructional_days = 0u32;

    let mut cur = from;
    while cur <= to {
        total_calendar_days += 1;
        let ds = cur.format("%Y-%m-%d").to_string();
        let day_hols = hmap.get(&cur);

        if let Some(list) = day_hols {
            if list.iter().any(|h| h.kind == "restricted_holiday" || h.is_optional) {
                restricted_holidays_count += 1;
            }
        }

        if cur.weekday() == Weekday::Sun {
            sundays += 1;
        } else if is_off_saturday(cur, &config.saturday_policy) {
            off_saturdays += 1;
        } else {
            let is_vac = day_hols
                .is_some_and(|list| list.iter().any(|h| h.kind == "vacation"));
            let is_gh = day_hols.is_some_and(|list| {
                list.iter()
                    .any(|h| h.kind != "vacation" && is_non_optional_closure(&h.kind, h.is_optional))
            });
            if is_vac {
                vacation_days += 1;
            } else if is_gh {
                gazetted_holidays_on_workdays += 1;
            } else {
                net_instructional_days += 1;
                if exam_dates.contains(&ds) {
                    exam_days += 1;
                }
            }
        }

        cur += Duration::days(1);
    }

    let compliance_status = if net_instructional_days >= config.target_instructional_days {
        "on_track"
    } else {
        "shortfall_warning"
    }
    .to_string();

    Ok(WorkingDaysSummary {
        from_date: from_date.to_string(),
        to_date: to_date.to_string(),
        total_calendar_days,
        sundays,
        off_saturdays,
        gazetted_holidays_on_workdays,
        restricted_holidays_count,
        vacation_days,
        exam_days,
        net_instructional_days,
        target_instructional_days: config.target_instructional_days,
        compliance_status,
    })
}

pub fn check_date_conflict(
    date: &str,
    config: &AcademicCalendarConfig,
    holidays: &[AttendanceHolidayPayload],
    scheduled_exams_count: usize,
    scheduled_assignments_count: usize,
) -> Result<DateConflictCheck, AppError> {
    let day = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| AppError::Validation(format!("Invalid date: {date}")))?;

    let is_sun = day.weekday() == Weekday::Sun;
    let is_off_sat = is_off_saturday(day, &config.saturday_policy);
    let is_weekend = is_sun || is_off_sat;

    let hmap = build_holiday_day_map(holidays, day, day);
    let matching: Vec<AttendanceHolidayPayload> = hmap
        .get(&day)
        .map(|list| list.iter().map(|h| (*h).clone()).collect())
        .unwrap_or_default();

    let closure = matching
        .iter()
        .find(|h| is_non_optional_closure(&h.kind, h.is_optional));
    let is_holiday = closure.is_some();
    let is_working_day = !is_weekend && !is_holiday;

    let warning_message = if let Some(h) = closure {
        let reg = h
            .region_code
            .as_deref()
            .map(region_label)
            .unwrap_or("India");
        Some(format!(
            "{date} is a {} in {} ({}). Scheduling an exam or due date is not recommended.",
            if h.kind == "vacation" {
                "School Vacation"
            } else {
                "Gazetted Holiday"
            },
            reg,
            h.name
        ))
    } else if is_sun {
        Some(format!("{date} is a Sunday (weekend closure)."))
    } else if is_off_sat {
        Some(format!("{date} is an off-Saturday under school policy ({}).", config.saturday_policy))
    } else if let Some(rh) = matching.first() {
        Some(format!("{date} is a Restricted / Optional Holiday ({}).", rh.name))
    } else {
        None
    };

    Ok(DateConflictCheck {
        date: date.to_string(),
        is_working_day,
        is_weekend,
        is_holiday,
        holidays: matching,
        scheduled_exams_count,
        scheduled_assignments_count,
        warning_message,
    })
}

pub fn find_next_holiday(
    holidays: &[AttendanceHolidayPayload],
    today_opt: Option<NaiveDate>,
    include_restricted: bool,
) -> Option<NextHolidayInfo> {
    let today = today_opt.unwrap_or_else(|| Utc::now().date_naive());
    let mut best: Option<(i64, AttendanceHolidayPayload)> = None;
    for h in holidays {
        if !include_restricted && (h.is_optional || h.kind == "restricted_holiday") {
            continue;
        }
        let Ok(hd) = NaiveDate::parse_from_str(&h.date, "%Y-%m-%d") else {
            continue;
        };
        if hd < today {
            continue;
        }
        let diff = (hd - today).num_days();
        match &best {
            Some((best_diff, _)) if diff >= *best_diff => {}
            _ => best = Some((diff, h.clone())),
        }
    }
    best.map(|(days_until, holiday)| NextHolidayInfo {
        holiday,
        days_until,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_second_and_fourth_saturday_rule() {
        // August 2026: Saturdays are 1, 8, 15, 22, 29
        assert!(!is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 1).unwrap(), "second_fourth_off"));
        assert!(is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 8).unwrap(), "second_fourth_off"));
        assert!(!is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 15).unwrap(), "second_fourth_off"));
        assert!(is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 22).unwrap(), "second_fourth_off"));
        assert!(!is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 29).unwrap(), "second_fourth_off"));
        assert!(is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 1).unwrap(), "all_off"));
        assert!(!is_off_saturday(NaiveDate::from_ymd_opt(2026, 8, 8).unwrap(), "working"));
    }

    #[test]
    fn test_working_days_summary_excludes_gazetted_not_restricted() {
        let cfg = AcademicCalendarConfig {
            saturday_policy: "working".into(),
            target_instructional_days: 5,
            ..Default::default()
        };
        // 2026-06-01 (Mon) to 2026-06-07 (Sun) = 7 days, 1 Sunday = 6 workdays
        let holidays = vec![
            AttendanceHolidayPayload {
                date: "2026-06-03".into(), // Wed - Gazetted
                name: "State Foundation Day".into(),
                kind: "gazetted_holiday".into(),
                academic_year: "2026-2027".into(),
                region_code: Some("KA".into()),
                holiday_scope: Some("state".into()),
                source: Some("manual".into()),
                description: None,
                is_optional: false,
                end_date: None,
            },
            AttendanceHolidayPayload {
                date: "2026-06-04".into(), // Thu - Restricted (must NOT reduce net days)
                name: "Optional Observance".into(),
                kind: "restricted_holiday".into(),
                academic_year: "2026-2027".into(),
                region_code: Some("KA".into()),
                holiday_scope: Some("state".into()),
                source: Some("manual".into()),
                description: None,
                is_optional: true,
                end_date: None,
            },
            AttendanceHolidayPayload {
                date: "2026-06-07".into(), // Sun - must NOT double count
                name: "Sunday Holiday".into(),
                kind: "gazetted_holiday".into(),
                academic_year: "2026-2027".into(),
                region_code: Some("CENTRAL".into()),
                holiday_scope: Some("central".into()),
                source: Some("manual".into()),
                description: None,
                is_optional: false,
                end_date: None,
            },
        ];
        let summary =
            compute_working_days_summary("2026-06-01", "2026-06-07", &cfg, &holidays, &HashSet::new())
                .unwrap();
        assert_eq!(summary.total_calendar_days, 7);
        assert_eq!(summary.sundays, 1);
        assert_eq!(summary.gazetted_holidays_on_workdays, 1);
        assert_eq!(summary.restricted_holidays_count, 1);
        assert_eq!(summary.net_instructional_days, 5);
        assert_eq!(summary.compliance_status, "on_track");
    }

    #[test]
    fn test_date_conflict_detects_exam_on_gazetted_holiday() {
        let cfg = AcademicCalendarConfig::default();
        let hols = vec![AttendanceHolidayPayload {
            date: "2026-08-26".into(),
            name: "Onam / Regional Holiday".into(),
            kind: "gazetted_holiday".into(),
            academic_year: "2026-2027".into(),
            region_code: Some("KA".into()),
            holiday_scope: Some("state".into()),
            source: Some("india_calendar_api".into()),
            description: None,
            is_optional: false,
            end_date: None,
        }];
        let chk = check_date_conflict("2026-08-26", &cfg, &hols, 1, 0).unwrap();
        assert!(chk.is_holiday);
        assert!(!chk.is_working_day);
        assert!(chk
            .warning_message
            .as_deref()
            .unwrap_or("")
            .contains("Onam"));
    }

    #[test]
    fn test_offline_national_holiday_fallback() {
        let hols = seed_offline_national_holidays("2026-06-01", "2027-04-30", "2026-2027");
        let dates: Vec<&str> = hols.iter().map(|h| h.date.as_str()).collect();
        assert!(dates.contains(&"2026-08-15"));
        assert!(dates.contains(&"2026-10-02"));
        assert!(dates.contains(&"2027-01-26"));
        assert_eq!(dates.len(), 3);
    }

    #[test]
    fn test_parse_live_render_api_schema() {
        let raw = serde_json::json!({
            "country": "IN",
            "year": 2026,
            "region": "KA",
            "data": [
                {
                    "name": "Muharram",
                    "date": "2026-06-26",
                    "type": "gazetted_holiday",
                    "region": ["IN"],
                    "description": "Gazetted Holiday",
                    "level": "central"
                },
                {
                    "name": "Varamahalakshmi Vrata",
                    "date": "2026-08-21",
                    "type": "restricted_holiday",
                    "region": ["IN"],
                    "description": "Restricted Holiday",
                    "level": "state"
                }
            ]
        });
        let parsed = parse_api_holidays_json(&raw, "2026-2027", "KA");
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].holiday_scope.as_deref(), Some("central"));
        assert_eq!(parsed[0].region_code.as_deref(), Some("KA"));
        assert!(!parsed[0].is_optional);
        assert_eq!(parsed[1].holiday_scope.as_deref(), Some("state"));
        assert_eq!(parsed[1].kind, "restricted_holiday");
        assert!(parsed[1].is_optional);
    }
}
