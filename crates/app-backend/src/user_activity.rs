use std::time::{Duration, Instant};

pub const IDLE_AFTER: Duration = Duration::from_secs(5 * 60);

pub fn latest_input(
    app_input: Option<Instant>,
    system_idle: Option<Duration>,
    now: Instant,
) -> Option<Instant> {
    let system_input = system_idle.and_then(|idle| now.checked_sub(idle));
    app_input.max(system_input)
}

pub fn is_active(last_input: Option<Instant>, now: Instant, idle_after: Duration) -> bool {
    last_input.is_some_and(|last_input| now.saturating_duration_since(last_input) < idle_after)
}

pub fn activity_change(
    previous: bool,
    last_input: Option<Instant>,
    now: Instant,
    idle_after: Duration,
) -> Option<bool> {
    let current = is_active(last_input, now, idle_after);
    (current != previous).then_some(current)
}

#[cfg(windows)]
pub fn system_idle() -> Option<Duration> {
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    let mut info = LASTINPUTINFO {
        cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    unsafe { GetLastInputInfo(&mut info) }.as_bool().then(|| {
        let idle_millis = unsafe { GetTickCount() }.wrapping_sub(info.dwTime);
        Duration::from_millis(u64::from(idle_millis))
    })
}

#[cfg(target_os = "macos")]
pub fn system_idle() -> Option<Duration> {
    idle_from_seconds(macos_idle::seconds_since_last_input())
}

#[cfg(target_os = "macos")]
mod macos_idle {
    const COMBINED_SESSION_STATE: i32 = 0;
    const ANY_INPUT_EVENT_TYPE: u32 = u32::MAX;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(source_state: i32, event_type: u32) -> f64;
    }

    pub fn seconds_since_last_input() -> f64 {
        // SAFETY: plain value arguments, no pointers; the call only reads session state.
        unsafe {
            CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION_STATE, ANY_INPUT_EVENT_TYPE)
        }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn idle_from_seconds(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds).ok()
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn system_idle() -> Option<Duration> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_seconds_convert_only_when_valid() {
        assert_eq!(idle_from_seconds(42.5), Some(Duration::from_millis(42_500)));
        assert_eq!(idle_from_seconds(0.0), Some(Duration::ZERO));
        assert_eq!(idle_from_seconds(-1.0), None);
        assert_eq!(idle_from_seconds(f64::NAN), None);
        assert_eq!(idle_from_seconds(f64::INFINITY), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_reports_a_system_idle_time() {
        assert!(system_idle().is_some());
    }
}
