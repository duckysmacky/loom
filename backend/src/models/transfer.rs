//! The export file and the import endpoints' shapes. The file structs are
//! deliberately separate from the API responses: files outlive releases, so
//! their fields only change together with `EXPORT_VERSION`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

use super::canvas::CanvasSide;
use super::edge::EdgeKind;
use super::node::{NodeFocus, NodeKind, NodeStatus};
use super::planner::TaskStatus;

pub const EXPORT_FORMAT: &str = "loom-export";
/// Bump on any change to the file structs below, so an older Loom refuses a
/// newer file instead of silently dropping fields.
pub const EXPORT_VERSION: u32 = 1;

fn included() -> bool {
    true
}

/// Which optional parts to export; nodes, edges and checklists always are.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
pub struct ExportQuery {
    #[serde(default = "included")]
    pub topics: bool,
    #[serde(default = "included")]
    pub pokes: bool,
    #[serde(default = "included")]
    pub periods: bool,
    #[serde(default = "included")]
    pub layout: bool,
    #[serde(default = "included")]
    pub planner: bool,
}

/// Read before the rest, to name the problem with a foreign or newer file.
#[derive(Debug, Deserialize)]
pub struct ExportHeader {
    pub format: String,
    pub version: u32,
}

/// An absent optional section wasn't exported; an empty one was.
#[derive(Debug, Serialize, Deserialize)]
pub struct ExportFile {
    pub format: String,
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    pub nodes: Vec<ExportNode>,
    pub edges: Vec<ExportEdge>,
    pub checklist: Vec<ExportChecklistItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub topics: Option<ExportTopics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pokes: Option<Vec<ExportPoke>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub periods: Option<Vec<ExportPeriod>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<ExportLayout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planner: Option<ExportPlanner>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportNode {
    pub id: Uuid,
    pub kind: NodeKind,
    pub status: Option<NodeStatus>,
    pub focus: Option<NodeFocus>,
    pub title: String,
    pub progress_current: Option<i32>,
    pub progress_total: Option<i32>,
    pub progress_unit: Option<String>,
    pub color: Option<String>,
    pub notes: Option<String>,
    pub archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportEdge {
    pub from_node_id: Uuid,
    pub to_node_id: Uuid,
    pub kind: EdgeKind,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportChecklistItem {
    pub node_id: Uuid,
    pub title: String,
    pub done: bool,
    pub position: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportTopics {
    pub items: Vec<ExportTopic>,
    pub links: Vec<ExportTopicLink>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportTopic {
    pub id: Uuid,
    pub name: String,
    pub color: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportTopicLink {
    pub node_id: Uuid,
    pub topic_id: Uuid,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportPoke {
    pub node_id: Uuid,
    pub poked_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportPeriod {
    pub node_id: Uuid,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub focus: NodeFocus,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportLayout {
    /// Only nodes with something to say; the rest are unplaced and unranked.
    pub nodes: Vec<ExportNodeLayout>,
    pub notes: Vec<ExportNote>,
    pub arrows: Vec<ExportArrow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportNodeLayout {
    pub node_id: Uuid,
    pub canvas_x: Option<f64>,
    pub canvas_y: Option<f64>,
    pub canvas_width: Option<f64>,
    pub canvas_height: Option<f64>,
    pub sort_order: Option<i32>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportNote {
    pub id: Uuid,
    pub body: String,
    pub canvas_x: f64,
    pub canvas_y: f64,
    pub canvas_width: f64,
    pub canvas_height: f64,
    pub path_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportArrow {
    pub from_node_id: Option<Uuid>,
    pub from_note_id: Option<Uuid>,
    pub to_node_id: Option<Uuid>,
    pub to_note_id: Option<Uuid>,
    pub from_side: CanvasSide,
    pub to_side: CanvasSide,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportPlanner {
    pub now_unit: i32,
    pub sections: Vec<ExportSection>,
    pub rows: Vec<ExportRow>,
    pub tasks: Vec<ExportTask>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportSection {
    pub id: Uuid,
    pub title: String,
    pub position: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportRow {
    pub id: Uuid,
    pub section_id: Option<Uuid>,
    pub title: String,
    pub position: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportTask {
    pub node_id: Uuid,
    pub row_id: Option<Uuid>,
    pub title: String,
    pub description: String,
    pub color: Option<String>,
    pub status: TaskStatus,
    pub start_unit: Option<i32>,
    pub duration: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// What to do with items that already exist in the account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum OnClash {
    /// Keep the account's item, with everything on it, as it is.
    Skip,
    /// Make the account's item match the file.
    Override,
}

#[derive(Debug, Deserialize)]
pub struct ImportQuery {
    pub on_clash: Option<OnClash>,
}

/// What a file holds and which of it the account already has.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ImportPreview {
    pub exported_at: DateTime<Utc>,
    pub nodes: usize,
    pub topics: usize,
    pub pokes: usize,
    pub periods: usize,
    pub notes: usize,
    pub tasks: usize,
    pub clashing_nodes: Vec<ImportClash>,
    pub clashing_topics: Vec<String>,
    /// Sticky notes, planner sections and planner rows.
    pub other_clashes: usize,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ImportClash {
    pub kind: NodeKind,
    pub title: String,
}

#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct ImportResult {
    pub nodes_added: usize,
    pub nodes_replaced: usize,
    pub nodes_kept: usize,
    /// Tasks whose place in a row was already taken.
    pub tasks_unplaced: usize,
}
