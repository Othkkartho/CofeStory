use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::bean::Bean;
use crate::recipe::Recipe;

/// Sort order for listing fixed recipes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecipeSortBy {
    NameAsc,
    NameDesc,
    #[default]
    CreatedAtDesc,
    CreatedAtAsc,
    UpdatedAtDesc,
    UpdatedAtAsc,
    Custom,
}

impl RecipeSortBy {
    pub const fn all() -> [Self; 7] {
        [
            Self::NameAsc,
            Self::NameDesc,
            Self::CreatedAtDesc,
            Self::CreatedAtAsc,
            Self::UpdatedAtDesc,
            Self::UpdatedAtAsc,
            Self::Custom,
        ]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NameAsc => "name_asc",
            Self::NameDesc => "name_desc",
            Self::CreatedAtDesc => "created_at_desc",
            Self::CreatedAtAsc => "created_at_asc",
            Self::UpdatedAtDesc => "updated_at_desc",
            Self::UpdatedAtAsc => "updated_at_asc",
            Self::Custom => "custom",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::NameAsc => "이름 오름차순",
            Self::NameDesc => "이름 내림차순",
            Self::CreatedAtDesc => "등록 일자 내림차순",
            Self::CreatedAtAsc => "등록 일자 오름차순",
            Self::UpdatedAtDesc => "수정 일자 내림차순",
            Self::UpdatedAtAsc => "수정 일자 오름차순",
            Self::Custom => "사용자 지정",
        }
    }

    pub fn from_str_opt(s: &str) -> Self {
        s.parse().unwrap_or_default()
    }
}

impl fmt::Display for RecipeSortBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for RecipeSortBy {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "name_asc" => Ok(Self::NameAsc),
            "name_desc" => Ok(Self::NameDesc),
            "created_at_desc" => Ok(Self::CreatedAtDesc),
            "created_at_asc" => Ok(Self::CreatedAtAsc),
            "updated_at_desc" => Ok(Self::UpdatedAtDesc),
            "updated_at_asc" => Ok(Self::UpdatedAtAsc),
            "custom" => Ok(Self::Custom),
            _ => Err(()),
        }
    }
}

/// Sort order for listing coffee beans.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeanSortBy {
    #[default]
    RoastDateDesc,
    RoastDateAsc,
    CreatedAtDesc,
    CreatedAtAsc,
    NameAsc,
    NameDesc,
    Custom,
}

impl BeanSortBy {
    pub const fn all() -> [Self; 7] {
        [
            Self::RoastDateDesc,
            Self::RoastDateAsc,
            Self::CreatedAtDesc,
            Self::CreatedAtAsc,
            Self::NameAsc,
            Self::NameDesc,
            Self::Custom,
        ]
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RoastDateDesc => "roast_date_desc",
            Self::RoastDateAsc => "roast_date_asc",
            Self::CreatedAtDesc => "created_at_desc",
            Self::CreatedAtAsc => "created_at_asc",
            Self::NameAsc => "name_asc",
            Self::NameDesc => "name_desc",
            Self::Custom => "custom",
        }
    }

    pub const fn label_ko(self) -> &'static str {
        match self {
            Self::RoastDateDesc => "로스팅 일자 내림차순",
            Self::RoastDateAsc => "로스팅 일자 오름차순",
            Self::CreatedAtDesc => "등록 일자 내림차순",
            Self::CreatedAtAsc => "등록 일자 오름차순",
            Self::NameAsc => "이름 오름차순",
            Self::NameDesc => "이름 내림차순",
            Self::Custom => "사용자 지정",
        }
    }

    pub fn from_str_opt(s: &str) -> Self {
        s.parse().unwrap_or_default()
    }
}

impl fmt::Display for BeanSortBy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for BeanSortBy {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "roast_date_desc" => Ok(Self::RoastDateDesc),
            "roast_date_asc" => Ok(Self::RoastDateAsc),
            "created_at_desc" => Ok(Self::CreatedAtDesc),
            "created_at_asc" => Ok(Self::CreatedAtAsc),
            "name_asc" => Ok(Self::NameAsc),
            "name_desc" => Ok(Self::NameDesc),
            "custom" => Ok(Self::Custom),
            _ => Err(()),
        }
    }
}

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

/// Persisted Recipe list filter and sort state so settings survive app/server restarts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecipeFilterState {
    pub search_q: String,
    /// `""` | `"hot"` | `"iced"`
    pub filter_style: String,
    pub sort_by: RecipeSortBy,
    pub custom_order: Vec<Uuid>,
}

/// Persisted Bean Management filter and sort state so filters survive app/server restarts.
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
    pub sort_by: BeanSortBy,
    pub custom_order: Vec<Uuid>,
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
            sort_by: BeanSortBy::default(),
            custom_order: Vec::new(),
        }
    }
}

/// Cross-restart user preferences persisted in SQLite (`user_preferences` table).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserPreferences {
    pub bean_fields: BeanFieldConfig,
    pub bean_filter: BeanFilterState,
    pub recipe_filter: RecipeFilterState,
    /// Optional public HTTPS origin (`https://...`) for remote MCP / OpenAPI snippets.
    pub remote_mcp_url: Option<String>,
    pub updated_at: Option<String>,
}

/// Sorts recipes in place according to the selected sort mode and custom order list.
pub fn sort_recipes(items: &mut [Recipe], sort_by: RecipeSortBy, custom_order: &[Uuid]) {
    items.sort_by(|a, b| match sort_by {
        RecipeSortBy::NameAsc => a
            .name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| b.created_at.cmp(&a.created_at)),
        RecipeSortBy::NameDesc => b
            .name
            .to_lowercase()
            .cmp(&a.name.to_lowercase())
            .then_with(|| b.created_at.cmp(&a.created_at)),
        RecipeSortBy::CreatedAtDesc => b
            .created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id)),
        RecipeSortBy::CreatedAtAsc => a
            .created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id)),
        RecipeSortBy::UpdatedAtDesc => b
            .updated_at
            .cmp(&a.updated_at)
            .then_with(|| b.created_at.cmp(&a.created_at)),
        RecipeSortBy::UpdatedAtAsc => a
            .updated_at
            .cmp(&b.updated_at)
            .then_with(|| b.created_at.cmp(&a.created_at)),
        RecipeSortBy::Custom => {
            let pos_a = custom_order.iter().position(|id| *id == a.id);
            let pos_b = custom_order.iter().position(|id| *id == b.id);
            match (pos_a, pos_b) {
                (Some(pa), Some(pb)) => pa.cmp(&pb),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => b.created_at.cmp(&a.created_at),
            }
        }
    });
}

/// Sorts beans in place according to the selected sort mode and custom order list.
///
/// Missing (`None`) roast dates always sink to the bottom in both ascending and descending modes.
pub fn sort_beans(items: &mut [Bean], sort_by: BeanSortBy, custom_order: &[Uuid]) {
    items.sort_by(|a, b| match sort_by {
        BeanSortBy::RoastDateDesc => match (a.roast_date.as_deref(), b.roast_date.as_deref()) {
            (Some(da), Some(db)) => db.cmp(da).then_with(|| b.created_at.cmp(&a.created_at)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.created_at.cmp(&a.created_at),
        },
        BeanSortBy::RoastDateAsc => match (a.roast_date.as_deref(), b.roast_date.as_deref()) {
            (Some(da), Some(db)) => da.cmp(db).then_with(|| b.created_at.cmp(&a.created_at)),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => b.created_at.cmp(&a.created_at),
        },
        BeanSortBy::CreatedAtDesc => b
            .created_at
            .cmp(&a.created_at)
            .then_with(|| b.id.cmp(&a.id)),
        BeanSortBy::CreatedAtAsc => a
            .created_at
            .cmp(&b.created_at)
            .then_with(|| a.id.cmp(&b.id)),
        BeanSortBy::NameAsc => a
            .name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| b.created_at.cmp(&a.created_at)),
        BeanSortBy::NameDesc => b
            .name
            .to_lowercase()
            .cmp(&a.name.to_lowercase())
            .then_with(|| b.created_at.cmp(&a.created_at)),
        BeanSortBy::Custom => {
            let pos_a = custom_order.iter().position(|id| *id == a.id);
            let pos_b = custom_order.iter().position(|id| *id == b.id);
            match (pos_a, pos_b) {
                (Some(pa), Some(pb)) => pa.cmp(&pb),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => b.created_at.cmp(&a.created_at),
            }
        }
    });
}

/// Moves `target_id` one slot up or down relative to the currently visible ordered IDs,
/// preserving the relative order of any hidden/filtered items in `existing_order`.
pub fn reorder_custom_ids(
    visible_ids: &[Uuid],
    existing_order: &[Uuid],
    target_id: Uuid,
    move_up: bool,
) -> Vec<Uuid> {
    let mut order = Vec::with_capacity(existing_order.len() + visible_ids.len());
    for &id in existing_order {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    for &id in visible_ids {
        if !order.contains(&id) {
            order.push(id);
        }
    }

    let Some(vis_idx) = visible_ids.iter().position(|id| *id == target_id) else {
        return order;
    };
    let neighbor_id = if move_up {
        if vis_idx == 0 {
            return order;
        }
        visible_ids[vis_idx - 1]
    } else {
        if vis_idx + 1 >= visible_ids.len() {
            return order;
        }
        visible_ids[vis_idx + 1]
    };

    if let (Some(pos_a), Some(pos_b)) = (
        order.iter().position(|id| *id == target_id),
        order.iter().position(|id| *id == neighbor_id),
    ) {
        order.swap(pos_a, pos_b);
    }
    order
}
