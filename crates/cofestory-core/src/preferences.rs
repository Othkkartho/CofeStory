use serde::{Deserialize, Serialize};

/// Controls which optional bean metadata fields are visible in forms and detail views.
///
/// Defaults reflect fields that everyday home-brewing consumers commonly check,
/// while specialist roaster/lab fields start hidden and can be toggled on via "필드 편집".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeanFieldConfig {
    // Crop Info (생두 · 산지 정보)
    pub crop_country: bool,
    pub crop_region: bool,
    pub crop_farm_producer: bool,
    pub crop_variety: bool,
    pub crop_process: bool,
    pub crop_altitude: bool,
    pub crop_lot_id: bool,
    pub crop_year: bool,
    pub crop_harvest_date: bool,

    // Roast Info (로스팅 정보)
    pub roast_date: bool,
    pub roast_roaster_name: bool,
    pub roast_roaster_type: bool,
    pub roast_level: bool,
    pub roast_lot_id: bool,
    pub roast_duration: bool,
    pub roast_recommended_degassing_date: bool,

    // Bean Qualities (원두 품질 지표)
    pub quality_roaster_indicators: bool,
    pub quality_roast_color: bool,
    pub quality_moisture: bool,
    pub quality_bulk_density: bool,
    pub quality_true_density: bool,
    pub quality_avg_bean_diameter: bool,
    pub quality_screen_size: bool,
    pub quality_size_grade: bool,
}

impl Default for BeanFieldConfig {
    fn default() -> Self {
        Self {
            // Everyday consumer defaults for Crop Info
            crop_country: true,
            crop_region: true,
            crop_farm_producer: true,
            crop_variety: true,
            crop_process: true,
            crop_altitude: true,
            crop_lot_id: false,
            crop_year: false,
            crop_harvest_date: false,

            // Everyday consumer defaults for Roast Info
            roast_date: true,
            roast_roaster_name: true,
            roast_roaster_type: false,
            roast_level: true,
            roast_lot_id: false,
            roast_duration: false,
            roast_recommended_degassing_date: true,

            // Everyday consumer defaults for Bean Qualities
            quality_roaster_indicators: true,
            quality_roast_color: false,
            quality_moisture: false,
            quality_bulk_density: false,
            quality_true_density: false,
            quality_avg_bean_diameter: false,
            quality_screen_size: false,
            quality_size_grade: true,
        }
    }
}

/// Persisted Bean Management filter state so filters survive app/server restarts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeanFilterState {
    /// `"active"` | `"archived"` | `"all"`
    pub list_filter: String,
    /// `"all"` | `"name"` | `"roastery"` | `"flavor"`
    pub search_field: String,
    pub search_q: String,
    pub filter_roast: String,
    pub filter_type: String,
    pub filter_roast_from: String,
    pub filter_roast_to: String,
}

impl Default for BeanFilterState {
    fn default() -> Self {
        Self {
            list_filter: "active".to_string(),
            search_field: "all".to_string(),
            search_q: String::new(),
            filter_roast: String::new(),
            filter_type: String::new(),
            filter_roast_from: String::new(),
            filter_roast_to: String::new(),
        }
    }
}

/// Cross-restart user preferences persisted in SQLite (`user_preferences` table).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPreferences {
    pub bean_fields: BeanFieldConfig,
    pub bean_filter: BeanFilterState,
    pub updated_at: Option<String>,
}
