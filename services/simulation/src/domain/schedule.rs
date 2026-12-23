use serde::{Deserialize, Serialize};

use crate::domain::npc::NpcActivity;
use crate::domain::player::GridCoord;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSlot {
    pub start_hour: u8,
    pub end_hour: u8,
    pub target: GridCoord,
    pub activity: NpcActivity,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DailySchedule {
    pub slots: Vec<ScheduleSlot>,
}

impl DailySchedule {
    pub fn new(slots: Vec<ScheduleSlot>) -> Self {
        Self { slots }
    }

    pub fn active_slot(&self, hour: u8) -> Option<&ScheduleSlot> {
        active_slot(&self.slots, hour)
    }
}

pub fn active_slot(schedule: &[ScheduleSlot], hour: u8) -> Option<&ScheduleSlot> {
    schedule.iter().find(|slot| {
        if slot.start_hour == slot.end_hour {
            // Guard: an empty zero-length slot must never match all 24 hours
            return false;
        }
        if slot.start_hour < slot.end_hour {
            hour >= slot.start_hour && hour < slot.end_hour
        } else {
            // Wraps around midnight
            hour >= slot.start_hour || hour < slot.end_hour
        }
    })
}
