use chatsvc::{Attendee, Repeat, ShowAs};
use chrono::{DateTime, Duration, FixedOffset, NaiveDateTime, Utc};

const AGENDA_DAYS: i64 = 7;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invitee {
    pub user_id: String,
    pub name: String,
    pub mail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeetingDraft {
    pub subject: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub local_start: NaiveDateTime,
    pub local_end: NaiveDateTime,
    pub time_zone_name: Option<String>,
    /// Days the mailbox-zone date is ahead of the picked date, see `chatsvc::NewEvent`.
    pub day_shift: i64,
    pub repeat: Repeat,
    pub details: String,
    pub show_as: ShowAs,
    pub people: Vec<Invitee>,
}

impl MeetingDraft {
    /// Rune learns the mailbox zone after the form has been submitted.
    pub fn with_mailbox_zone(mut self, zone: Option<String>) -> Self {
        let local = |moment: DateTime<Utc>| {
            let name = zone.as_deref()?;
            teams_core::local_time(name, moment)
                .map(|local| local.naive_local())
                .or_else(|| {
                    chatsvc::ical::resolve_tzid(name)
                        .map(|zone| moment.with_timezone(&zone).naive_local())
                })
        };
        if let (Some(start), Some(end)) = (local(self.start), local(self.end)) {
            self.day_shift += (start.date() - self.local_start.date()).num_days();
            self.local_start = start;
            self.local_end = end;
        }
        self.time_zone_name = zone;
        self
    }
}

pub fn attendee_for(invitee: &Invitee, looked_up: Option<String>) -> Result<Attendee, String> {
    let address = invitee.mail.clone().or(looked_up).ok_or_else(|| {
        crate::ui_locale::tr_with(
            "calls.meeting.err_no_email",
            &[("name", invitee.name.as_str())],
        )
    })?;
    Ok(Attendee {
        name: invitee.name.clone(),
        address,
    })
}

pub fn fetch_window(now: DateTime<Utc>, offset: FixedOffset) -> (DateTime<Utc>, DateTime<Utc>) {
    let midnight = now
        .with_timezone(&offset)
        .date_naive()
        .and_hms_opt(0, 0, 0)
        .and_then(|local| local.and_local_timezone(offset).single())
        .map_or(now, |local| local.with_timezone(&Utc));
    (midnight, midnight + Duration::days(AGENDA_DAYS))
}
