use chrono::{DateTime, Timelike, Utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertKind {
    Reminder,
    Task,
    Event,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertChoice {
    Done,
    SnoozeFifteenMinutes,
    SnoozeInAnHour,
    SnoozeTomorrow,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Calendar,
    Task,
    Reminder,
    Invite,
    Member,
    Activity,
    File,
    Sync,
    Account,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notification {
    Timed(Timed),
    Notice(Notice),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timed {
    pub kind: AlertKind,
    pub title: String,
    pub space: String,
    pub at: DateTime<Utc>,
    pub dated: bool,
    pub shown_at: Option<DateTime<Utc>>,
    pub clock: AlertClock,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlertClock {
    pub time_zone: String,
    pub twenty_four_hour: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Invite(InviteNotice),
    Member(MemberNotice),
    Activity(Activity),
    FileDeleted {
        document: String,
        by: Option<String>,
    },
    SyncConflict,
    AccountRecovered,
    AlertNotApplied {
        item: AlertKind,
        title: String,
        reason: String,
    },
    Unread,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub author: Option<String>,
    pub assigned_you: bool,
    pub item: AlertKind,
    pub item_id: String,
    pub title: String,
    pub space: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteNotice {
    Received {
        inviter: Option<String>,
        space: Option<String>,
    },
    Accepted {
        space: String,
    },
    SpaceClosed {
        space: String,
    },
    NotSent {
        recipient: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberNotice {
    Joined { member: String, space: String },
    RemovalStuck,
    ChangeNotApplied { action: String, action_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presentation {
    pub title: String,
    pub subtitle: String,
    pub body: String,
    pub category: &'static str,
    pub quiet_category: &'static str,
    pub hidden: String,
}

const ACTIVITY_PREFIX: &str = "teammate-activity:";

const KINDS: [AlertKind; 3] = [AlertKind::Reminder, AlertKind::Task, AlertKind::Event];

const GROUPS: [Group; 9] = [
    Group::Calendar,
    Group::Task,
    Group::Reminder,
    Group::Invite,
    Group::Member,
    Group::Activity,
    Group::File,
    Group::Sync,
    Group::Account,
];

impl AlertKind {
    const fn prefix(self) -> &'static str {
        match self {
            Self::Reminder => "",
            Self::Task => "task:",
            Self::Event => "event:",
        }
    }

    pub fn alert_id(self, item_id: &str) -> String {
        format!("{}{item_id}", self.prefix())
    }

    pub fn of(alert_id: &str) -> (Self, &str) {
        [Self::Task, Self::Event]
            .into_iter()
            .find_map(|kind| Some((kind, alert_id.strip_prefix(kind.prefix())?)))
            .unwrap_or((Self::Reminder, alert_id))
    }

    pub const fn surface(self) -> &'static str {
        match self {
            Self::Reminder => "reminders",
            Self::Task => "tasks",
            Self::Event => "calendar",
        }
    }

    pub const fn group(self) -> Group {
        match self {
            Self::Reminder => Group::Reminder,
            Self::Task => Group::Task,
            Self::Event => Group::Calendar,
        }
    }

    pub const fn alerts_when_missed(self) -> bool {
        !matches!(self, Self::Event)
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::Reminder => "facets.alert.reminder",
            Self::Task => "facets.alert.task",
            Self::Event => "facets.alert.event",
        }
    }

    pub const fn choices(self) -> &'static [AlertChoice] {
        match self {
            Self::Reminder | Self::Task => &[
                AlertChoice::Done,
                AlertChoice::SnoozeFifteenMinutes,
                AlertChoice::SnoozeInAnHour,
                AlertChoice::SnoozeTomorrow,
                AlertChoice::Open,
            ],
            Self::Event => &[
                AlertChoice::SnoozeFifteenMinutes,
                AlertChoice::SnoozeInAnHour,
                AlertChoice::SnoozeTomorrow,
                AlertChoice::Open,
            ],
        }
    }

    pub const fn activity_category(self) -> &'static str {
        match self {
            Self::Reminder => "facets.activity.reminder",
            Self::Task => "facets.activity.task",
            Self::Event => "facets.activity.event",
        }
    }

    const fn activity_choices(self) -> &'static [AlertChoice] {
        match self {
            Self::Reminder | Self::Task => &[AlertChoice::Done, AlertChoice::Open],
            Self::Event => &[AlertChoice::Open],
        }
    }

    pub fn activity_id(self, verb: &str, space_id: &facets_sync::SpaceId, item_id: &str) -> String {
        format!(
            "{ACTIVITY_PREFIX}{verb}:{space_id}:{}",
            self.alert_id(item_id)
        )
    }

    pub fn of_activity(notification_id: &str) -> Option<(facets_sync::SpaceId, &str)> {
        let (_verb, about) = notification_id
            .strip_prefix(ACTIVITY_PREFIX)?
            .split_once(':')?;
        let (space_id, alert_id) = about.split_once(':')?;
        Some((space_id.into(), alert_id))
    }

    pub fn categories() -> impl Iterator<Item = (&'static str, &'static [AlertChoice], Group)> {
        KINDS
            .into_iter()
            .flat_map(|kind| {
                [
                    (kind.category(), kind.choices(), kind.group()),
                    (
                        kind.activity_category(),
                        kind.activity_choices(),
                        Group::Activity,
                    ),
                ]
            })
            .chain(
                GROUPS
                    .into_iter()
                    .map(|group| (group.category(), &[][..], group)),
            )
    }

    pub fn route(
        self,
        space_id: &facets_sync::SpaceId,
        source_project_id: Option<&str>,
        item_id: &str,
    ) -> String {
        let place = match source_project_id {
            Some(project_id) => format!("/spaces/{space_id}/projects/{project_id}"),
            None => format!("/spaces/{space_id}/overview"),
        };
        format!("{place}?surface={}&itemId={item_id}", self.surface())
    }
}

impl Group {
    const fn name(self) -> &'static str {
        match self {
            Self::Calendar => "Calendar",
            Self::Task => "Task",
            Self::Reminder => "Reminder",
            Self::Invite => "Invite",
            Self::Member => "Member",
            Self::Activity => "Activity",
            Self::File => "File",
            Self::Sync => "Sync",
            Self::Account => "Account",
        }
    }

    pub const fn category(self) -> &'static str {
        match self {
            Self::Calendar => "facets.notice.calendar",
            Self::Task => "facets.notice.task",
            Self::Reminder => "facets.notice.reminder",
            Self::Invite => "facets.notice.invite",
            Self::Member => "facets.notice.member",
            Self::Activity => "facets.notice.activity",
            Self::File => "facets.notice.file",
            Self::Sync => "facets.notice.sync",
            Self::Account => "facets.notice.account",
        }
    }

    pub fn placeholder(self) -> String {
        format!("%u new {} notifications", self.name())
    }

    pub fn one(self) -> String {
        format!("1 new {} notification", self.name())
    }
}

impl Notification {
    pub fn group(&self) -> Group {
        match self {
            Self::Timed(timed) => timed.kind.group(),
            Self::Notice(notice) => notice.group(),
        }
    }

    pub fn present(&self) -> Presentation {
        let group = self.group();
        let (title, subtitle, body, category) = match self {
            Self::Timed(timed) => (
                timed.line(),
                timed.space.clone(),
                String::new(),
                timed.kind.category(),
            ),
            Self::Notice(notice) => {
                let (title, body) = notice.words();
                (title, String::new(), body, notice.category())
            }
        };
        Presentation {
            title,
            subtitle,
            body,
            category,
            quiet_category: group.category(),
            hidden: group.one(),
        }
    }

    pub fn locked(&self) -> Presentation {
        let group = self.group();
        Presentation {
            title: String::new(),
            subtitle: String::new(),
            body: group.one(),
            category: self.present().category,
            quiet_category: group.category(),
            hidden: group.one(),
        }
    }
}

impl Timed {
    fn line(&self) -> String {
        let title = &self.title;
        let zone = self
            .clock
            .time_zone
            .parse::<chrono_tz::Tz>()
            .unwrap_or(chrono_tz::UTC);
        let at = self.at.with_timezone(&zone);
        let clock = match (self.clock.twenty_four_hour, at.minute()) {
            (true, _) => at.format("%H:%M"),
            (false, 0) => at.format("%-I %p"),
            (false, _) => at.format("%-I:%M %p"),
        };
        let shown = self.shown_at.map_or(at, |shown| shown.with_timezone(&zone));
        if !self.dated {
            return format!("{title} at {clock}");
        }
        match (shown.date_naive() - at.date_naive()).num_days() {
            0 => format!("{title} at {clock}"),
            1 => format!("{title} at {clock} yesterday"),
            -1 => format!("{title} at {clock} tomorrow"),
            _ => format!("{title} at {clock} on {}", at.format("%-d %b")),
        }
    }
}

impl Notice {
    pub fn group(&self) -> Group {
        match self {
            Self::Invite(_) => Group::Invite,
            Self::Member(_) => Group::Member,
            Self::Activity(_) => Group::Activity,
            Self::FileDeleted { .. } => Group::File,
            Self::SyncConflict => Group::Sync,
            Self::AccountRecovered => Group::Account,
            Self::AlertNotApplied { item, .. } => item.group(),
            Self::Unread => Group::Activity,
        }
    }

    fn category(&self) -> &'static str {
        match self {
            Self::Activity(activity) => activity.item.activity_category(),
            _ => self.group().category(),
        }
    }

    fn words(&self) -> (String, String) {
        match self {
            Self::Invite(InviteNotice::Received { inviter, space }) => {
                let line = match (inviter, space) {
                    (Some(inviter), Some(space)) => format!("{inviter} invited you to {space}"),
                    (Some(inviter), None) => format!("{inviter} invited you to a Space"),
                    (None, Some(space)) => format!("You're invited to {space}"),
                    (None, None) => "You're invited to a Space".to_string(),
                };
                (line, String::new())
            }
            Self::Invite(InviteNotice::Accepted { space }) => {
                (format!("You're joining {space}"), String::new())
            }
            Self::Invite(InviteNotice::SpaceClosed { space }) => (
                format!("{space} was closed before you joined"),
                String::new(),
            ),
            Self::Invite(InviteNotice::NotSent { recipient }) => (
                format!(
                    "Your invite to {} wasn't sent",
                    recipient.as_deref().unwrap_or("a new member")
                ),
                String::new(),
            ),
            Self::Member(MemberNotice::Joined { member, space }) => {
                (format!("{member} joined {space}"), String::new())
            }
            Self::Member(MemberNotice::RemovalStuck) => (
                "Removing a member is taking longer than expected".to_string(),
                String::new(),
            ),
            Self::Member(MemberNotice::ChangeNotApplied { action, .. }) => {
                (format!("Your {action} wasn't applied"), String::new())
            }
            Self::Activity(activity) => (activity.line(), activity.space.clone()),
            Self::FileDeleted { document, by } => (
                match by {
                    Some(name) => format!("{name} deleted a file you linked in {document}"),
                    None => format!("A file you linked in {document} was deleted"),
                },
                String::new(),
            ),
            Self::SyncConflict => (
                "Facets refused conflicting changes from a Space's sync server".to_string(),
                String::new(),
            ),
            Self::AccountRecovered => (
                "Your Facets account was recovered".to_string(),
                String::new(),
            ),
            Self::AlertNotApplied { title, reason, .. } => (title.clone(), reason.clone()),
            Self::Unread => (UNREAD.to_string(), String::new()),
        }
    }

    pub fn bell(&self) -> (String, String) {
        match self {
            Self::Invite(InviteNotice::Received { inviter, .. }) => (
                inviter.as_ref().map_or_else(
                    || "You have a new invite".to_string(),
                    |inviter| format!("{inviter} invited you to a Space"),
                ),
                "Open Facets to accept or decline.".to_string(),
            ),
            Self::Invite(InviteNotice::Accepted { space }) => (
                "Invite accepted".to_string(),
                format!("{space} is waiting for Space authority processing."),
            ),
            Self::Invite(InviteNotice::SpaceClosed { space }) => (
                SPACE_CLOSED.to_string(),
                format!("{space} was closed before you joined."),
            ),
            Self::Invite(InviteNotice::NotSent { recipient }) => (
                "Invite not sent".to_string(),
                format!(
                    "Your invite to {} was not sent because you can no longer invite people to this Space.",
                    recipient.as_deref().unwrap_or("a new member")
                ),
            ),
            Self::Member(MemberNotice::Joined { member, space }) => (
                "New member added".to_string(),
                format!("{member} can now access {space}."),
            ),
            Self::Member(MemberNotice::RemovalStuck) => (
                "Member removal is taking longer than expected".to_string(),
                "Facets is still removing a member from this Space and keeps trying while this device is online. Open the Space's members to check whether it finished.".to_string(),
            ),
            Self::Member(MemberNotice::ChangeNotApplied { action, .. }) => (
                "Membership change was not applied".to_string(),
                format!("Your {action} was not applied. Review the current roster and try again."),
            ),
            Self::Activity(activity) => (activity.line(), activity.space.clone()),
            Self::FileDeleted { document, by } => (
                "Linked file was deleted".to_string(),
                match by {
                    Some(name) => format!(
                        "A file you linked in document {document} was deleted by {name} before it could be attached."
                    ),
                    None => format!(
                        "A file you linked in document {document} was deleted before it could be attached."
                    ),
                },
            ),
            Self::SyncConflict => (
                "Sync refused conflicting updates".to_string(),
                "This Space's sync server sent conflicting versions of the same change, so Facets refused them. Contact the Space owner before you trust new changes in this Space.".to_string(),
            ),
            Self::AccountRecovered => (
                "Facets account recovered".to_string(),
                "Your Facets account was recovered. If this was not you, secure your linked account and contact Facets support.".to_string(),
            ),
            Self::AlertNotApplied { .. } | Self::Unread => self.words(),
        }
    }

    pub fn arrived(
        reason: &str,
        title: &str,
        space: Option<String>,
        member: Option<String>,
    ) -> Option<Self> {
        Some(match reason {
            "space-invite-received" => Self::Invite(InviteNotice::Received {
                inviter: member,
                space,
            }),
            "space-invite-accepted" if title == SPACE_CLOSED => {
                Self::Invite(InviteNotice::SpaceClosed { space: space? })
            }
            "space-invite-accepted" => Self::Invite(InviteNotice::Accepted { space: space? }),
            "space-invite-processed" => Self::Member(MemberNotice::Joined {
                member: member?,
                space: space?,
            }),
            "account-recovered" => Self::AccountRecovered,
            _ => return None,
        })
    }
}

const SPACE_CLOSED: &str = "Space closed";

const UNREAD: &str = "New activity in a shared Space";

impl Activity {
    fn line(&self) -> String {
        let title = &self.title;
        match (self.author.as_deref(), self.assigned_you) {
            (Some(author), false) => format!("{author} added {title}"),
            (Some(author), true) => format!("{author} assigned you {title}"),
            (None, false) => format!("{title} was added"),
            (None, true) => format!("You were assigned {title}"),
        }
    }
}

impl AlertChoice {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Done => "facets.alert.done",
            Self::SnoozeFifteenMinutes => "facets.alert.quarter",
            Self::SnoozeInAnHour => "facets.alert.hour",
            Self::SnoozeTomorrow => "facets.alert.tomorrow",
            Self::Open => "facets.alert.open",
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Done => "Mark done",
            Self::SnoozeFifteenMinutes => "Remind me in 15 minutes",
            Self::SnoozeInAnHour => "Remind me in 1 hour",
            Self::SnoozeTomorrow => "Remind me tomorrow",
            Self::Open => "Open",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        KINDS
            .iter()
            .flat_map(|kind| kind.choices())
            .copied()
            .find(|choice| choice.id() == id)
    }
}
