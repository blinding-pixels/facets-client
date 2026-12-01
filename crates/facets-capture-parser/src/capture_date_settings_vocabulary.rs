use kalandar_dates::capture::{holiday_data, HolidaySetting};
use kalandar_dates::chrono_tz::TZ_VARIANTS;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureHolidayRegion {
    pub code: String,
    pub name: String,
    pub parent_code: Option<String>,
}

pub fn capture_holiday_regions() -> Vec<CaptureHolidayRegion> {
    let data = holiday_data();
    data.regions
        .iter()
        .map(|region| CaptureHolidayRegion {
            code: region.code.clone(),
            name: region.name.clone(),
            parent_code: region
                .parent
                .and_then(|parent| data.regions.get(parent))
                .map(|parent| parent.code.clone()),
        })
        .collect()
}

pub fn capture_holiday_region_for_zone(zone: &str) -> Option<String> {
    let data = holiday_data();
    data.region_for_zone(zone)
        .and_then(|index| data.regions.get(index))
        .map(|region| region.code.clone())
}

pub fn capture_holiday_setting_for_region(code: &str) -> Option<HolidaySetting> {
    let data = holiday_data();
    let region = data.regions.get(data.region(code)?)?;
    let country = match region.parent.and_then(|parent| data.regions.get(parent)) {
        Some(parent) => parent.code.clone(),
        None => {
            return Some(HolidaySetting::Region {
                country: region.code.clone(),
                region: None,
            })
        }
    };
    let subregion = region
        .code
        .strip_prefix(&format!("{country}-"))
        .unwrap_or(&region.code)
        .to_string();
    Some(HolidaySetting::Region {
        country,
        region: Some(subregion),
    })
}

pub fn capture_time_zone_names() -> impl Iterator<Item = &'static str> {
    TZ_VARIANTS.iter().map(|zone| zone.name())
}
