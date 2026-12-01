#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubmitCaptureRequest {
    pub client_mutation_id: String,
    pub source_text: String,
    pub draft: CaptureDraft,
    pub now_iso: Option<String>,
    pub timezone: String,
    pub locale: Option<String>,
    pub scope: CaptureScope,
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum CaptureScope {
    DefaultSpace,
    Space {
        space_id: facets_sync::SpaceId,
    },
    Project {
        space_id: facets_sync::SpaceId,
        project_id: String,
    },
}
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub enum CaptureDraft {
    Task {
        title: String,
        due_at: Option<String>,
        due_date: Option<String>,
        due_date_text: Option<String>,
        due_time_text: Option<String>,
        priority: Option<String>,
    },
    Reminder {
        title: String,
        remind_at: Option<String>,
        remind_at_text: Option<String>,
        location: Option<String>,
    },
    Event {
        title: String,
        start_at: Option<String>,
        end_at: Option<String>,
        start_date: Option<String>,
        end_date: Option<String>,
        date_text: Option<String>,
        time_text: Option<String>,
        end_time_text: Option<String>,
        duration_minutes: Option<u32>,
        location: Option<String>,
    },
    Thought {
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureSubmission {
    pub kind: String,
    pub message: String,
    pub shell_state: ShellStateSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomeRead {
    pub notifications: Vec<facets_store::AccountNotification>,
    pub quick_thoughts: Vec<facets_store::QuickThought>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellStateSnapshot {
    pub shell_state_generation: u64,
    pub home: HomeRead,
}
