//! NC workspace preset for internal builds (Alex handoff).
//!
//! Data-source ids are baked in so first-run can skip hunting for links.
//! Paste override always wins — wizard and Réglages write the same `Draft` inputs.

use crate::{Fields, Person};

/// Pre-filled Time Tracking + Projects data sources for Notion Consulting.
pub const NC_TIME_DS: &str = "5b702df7-8422-824a-b67f-877f8fdfec04";
pub const NC_PROJECTS_DS: &str = "30802df7-8422-80b3-9057-000b24ed59df";
pub const NC_TIME_TITLE: &str = "DB NC - Time Tracking";
pub const NC_PROJECTS_TITLE: &str = "DB NC - Projects";
pub const NC_TIME_URL: &str = "https://www.notion.so/33302df784228278860481bd9986153c";
pub const NC_PROJECTS_URL: &str = "https://www.notion.so/30802df7842280229375c82d592bf2a8";

/// Owned form for JSON / UI (camelCase).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NcPreset {
    pub time_ds: String,
    pub projects_ds: String,
    pub time_title: String,
    pub projects_title: String,
    pub time_url: String,
    pub projects_url: String,
    pub fields: Fields,
    pub people: Vec<Person>,
}

/// Runtime NC preset with default field names and people hints.
pub fn nc_preset() -> NcPreset {
    NcPreset {
        time_ds: NC_TIME_DS.into(),
        projects_ds: NC_PROJECTS_DS.into(),
        time_title: NC_TIME_TITLE.into(),
        projects_title: NC_PROJECTS_TITLE.into(),
        time_url: NC_TIME_URL.into(),
        projects_url: NC_PROJECTS_URL.into(),
        fields: Fields::default(),
        people: vec![
            Person {
                name: "Alex".into(),
                id: "31fd872b-594c-8163-a8a5-0002f90625ce".into(),
            },
            Person {
                name: "Demian".into(),
                id: "973295c4-7b8c-4041-ba70-2beb5e4d93f6".into(),
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notion_id_from_input;

    #[test]
    fn nc_preset_ids_parse() {
        let preset = nc_preset();
        assert_eq!(
            notion_id_from_input(&preset.time_ds).as_deref(),
            Some(NC_TIME_DS)
        );
        assert_eq!(
            notion_id_from_input(&preset.projects_ds).as_deref(),
            Some(NC_PROJECTS_DS)
        );
        assert_eq!(preset.people.len(), 2);
        assert_eq!(preset.fields.entry_id, "Entry ID");
    }
}
