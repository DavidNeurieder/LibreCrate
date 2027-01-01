#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleLockConfig {
    /// None = automatic locking disabled.
    pub timeout_seconds: Option<u64>,
    /// Lock when system resumes from suspend/sleep (desktop) or when returning after
    /// screen-off/background as configured by platform adapter.
    pub lock_on_suspend: bool,
    /// While enabled, reading interactions count as activity and keep the vault unlocked
    /// during active foreground reading. Background/unfocus/suspend/manual lock still apply.
    pub pause_while_reading: bool,
}

impl Default for IdleLockConfig {
    fn default() -> Self {
        Self {
            timeout_seconds: Some(15 * 60),
            lock_on_suspend: false,
            pause_while_reading: true,
        }
    }
}

impl IdleLockConfig {
    pub fn normalized(self) -> Self {
        Self {
            timeout_seconds: self.timeout_seconds.filter(|s| *s > 0),
            lock_on_suspend: self.lock_on_suspend,
            pause_while_reading: self.pause_while_reading,
        }
    }

    pub fn timeout_ms(&self) -> Option<u64> {
        self.timeout_seconds.map(|s| s.saturating_mul(1000))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LifecycleEvent {
    AppForegrounded,
    AppBackgrounded,
    WindowFocused,
    WindowUnfocused,
    SystemSuspended,
    SystemResumed,
    ScreenOff,
    ScreenOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    Keyboard,
    PointerClick,
    Scroll,
    Navigation,
    TextEdit,
    Search,
    ReadingInteraction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadingEvent {
    Started,
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleLockEvent {
    Activity(ActivityKind),
    Lifecycle(LifecycleEvent),
    Reading(ReadingEvent),
    ManualLock,
    ConfigChanged(IdleLockConfig),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockReason {
    Timeout,
    Manual,
    SuspendResume,
    BackgroundTimeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdleLockAction {
    None,
    ShowWarning { seconds_remaining: u64 },
    HideWarning,
    LockNow { reason: LockReason },
}

/// Hard cap on continuous reading pause before normal inactivity rules apply.
pub const MAX_READING_PAUSE_MS: u64 = 4 * 60 * 60 * 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleLockState {
    config: IdleLockConfig,
    last_activity_ms: u64,
    warning_visible: bool,
    locked: bool,
    foreground: bool,
    focused: bool,
    reading_active: bool,
    reading_started_ms: Option<u64>,
    suspended: bool,
    lock_on_resume: bool,
}

impl IdleLockState {
    pub fn new(config: IdleLockConfig, now_ms: u64) -> Self {
        Self {
            config: config.normalized(),
            last_activity_ms: now_ms,
            warning_visible: false,
            locked: false,
            foreground: true,
            focused: true,
            reading_active: false,
            reading_started_ms: None,
            suspended: false,
            lock_on_resume: false,
        }
    }

    pub fn config(&self) -> IdleLockConfig {
        self.config
    }

    pub fn warning_visible(&self) -> bool {
        self.warning_visible
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn mark_unlocked(&mut self, now_ms: u64) {
        self.locked = false;
        self.warning_visible = false;
        self.last_activity_ms = now_ms;
        self.lock_on_resume = false;
        self.suspended = false;
    }

    pub fn mark_locked(&mut self) {
        self.locked = true;
        self.warning_visible = false;
        self.reading_active = false;
        self.reading_started_ms = None;
        self.lock_on_resume = false;
        self.suspended = false;
    }

    pub fn next_deadline_ms(&self) -> Option<u64> {
        if self.locked {
            return None;
        }
        let timeout = self.config.timeout_ms()?;
        if self.reading_pause_active(self.last_activity_ms) {
            return None;
        }
        Some(self.last_activity_ms.saturating_add(timeout))
    }

    fn reading_pause_active(&self, now_ms: u64) -> bool {
        if !(self.config.pause_while_reading
            && self.reading_active
            && self.foreground
            && self.focused
            && !self.suspended)
        {
            return false;
        }
        match self.reading_started_ms {
            Some(start) => now_ms.saturating_sub(start) < MAX_READING_PAUSE_MS,
            None => false,
        }
    }

    fn warning_threshold_ms(&self) -> Option<u64> {
        self.config
            .timeout_ms()
            .map(|t| t.saturating_sub(60_000.min(t)))
    }

    pub fn handle_event(&mut self, event: IdleLockEvent, now_ms: u64) -> IdleLockAction {
        if self.locked && !matches!(event, IdleLockEvent::ConfigChanged(_)) {
            return IdleLockAction::None;
        }
        match event {
            IdleLockEvent::ConfigChanged(cfg) => {
                self.config = cfg.normalized();
                self.warning_visible = false;
                return self.evaluate(now_ms);
            }
            IdleLockEvent::ManualLock => {
                self.mark_locked();
                return IdleLockAction::LockNow {
                    reason: LockReason::Manual,
                };
            }
            IdleLockEvent::Reading(ReadingEvent::Started) => {
                self.reading_active = true;
                self.reading_started_ms = Some(now_ms);
                // Starting reading is not by itself user activity; keep deadline.
            }
            IdleLockEvent::Reading(ReadingEvent::Stopped) => {
                self.reading_active = false;
                self.reading_started_ms = None;
            }
            IdleLockEvent::Activity(_kind) => {
                // Real user activity resets timer.
                self.last_activity_ms = now_ms;
                if self.warning_visible {
                    self.warning_visible = false;
                    // Deadline also changed; hide warning first.
                    return IdleLockAction::HideWarning;
                }
            }
            IdleLockEvent::Lifecycle(lifecycle) => match lifecycle {
                LifecycleEvent::AppForegrounded => {
                    self.foreground = true;
                    if self.lock_on_resume && self.config.lock_on_suspend {
                        self.mark_locked();
                        return IdleLockAction::LockNow {
                            reason: LockReason::SuspendResume,
                        };
                    }
                }
                LifecycleEvent::AppBackgrounded => {
                    self.foreground = false;
                    // keep last_activity as-is; timeout can elapse while backgrounded.
                }
                LifecycleEvent::WindowFocused => {
                    self.focused = true;
                    if self.lock_on_resume && self.config.lock_on_suspend {
                        self.mark_locked();
                        return IdleLockAction::LockNow {
                            reason: LockReason::SuspendResume,
                        };
                    }
                }
                LifecycleEvent::WindowUnfocused => {
                    self.focused = false;
                }
                LifecycleEvent::SystemSuspended | LifecycleEvent::ScreenOff => {
                    self.suspended = true;
                    if self.config.lock_on_suspend {
                        self.lock_on_resume = true;
                    }
                }
                LifecycleEvent::SystemResumed | LifecycleEvent::ScreenOn => {
                    self.suspended = false;
                    if self.lock_on_resume && self.config.lock_on_suspend {
                        self.mark_locked();
                        return IdleLockAction::LockNow {
                            reason: LockReason::SuspendResume,
                        };
                    }
                }
            },
        }
        self.evaluate(now_ms)
    }

    pub fn evaluate(&mut self, now_ms: u64) -> IdleLockAction {
        if self.locked {
            return IdleLockAction::None;
        }
        if self.lock_on_resume && self.config.lock_on_suspend && !self.suspended {
            self.mark_locked();
            return IdleLockAction::LockNow {
                reason: LockReason::SuspendResume,
            };
        }
        let Some(timeout_ms) = self.config.timeout_ms() else {
            if self.warning_visible {
                self.warning_visible = false;
                return IdleLockAction::HideWarning;
            }
            return IdleLockAction::None;
        };
        if self.reading_pause_active(now_ms) {
            if self.warning_visible {
                self.warning_visible = false;
                return IdleLockAction::HideWarning;
            }
            return IdleLockAction::None;
        }

        let elapsed = now_ms.saturating_sub(self.last_activity_ms);
        if elapsed >= timeout_ms {
            self.mark_locked();
            return IdleLockAction::LockNow {
                reason: if !self.foreground {
                    LockReason::BackgroundTimeout
                } else {
                    LockReason::Timeout
                },
            };
        }

        let remaining = timeout_ms - elapsed;
        let warning_threshold = self.warning_threshold_ms().unwrap_or(timeout_ms);
        let should_warn = timeout_ms >= 60_000 && elapsed >= warning_threshold;
        if should_warn {
            self.warning_visible = true;
            return IdleLockAction::ShowWarning {
                seconds_remaining: remaining.div_ceil(1000).max(1),
            };
        }
        if self.warning_visible {
            self.warning_visible = false;
            return IdleLockAction::HideWarning;
        }
        IdleLockAction::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(minutes: u64) -> IdleLockConfig {
        IdleLockConfig {
            timeout_seconds: Some(minutes * 60),
            lock_on_suspend: true,
            pause_while_reading: true,
        }
    }

    #[test]
    fn locks_after_timeout() {
        let mut s = IdleLockState::new(cfg(15), 0);
        assert_eq!(s.evaluate(13 * 60 * 1000), IdleLockAction::None);
        assert_eq!(
            s.evaluate(14 * 60 * 1000),
            IdleLockAction::ShowWarning {
                seconds_remaining: 60
            }
        );
        assert_eq!(
            s.evaluate(15 * 60 * 1000),
            IdleLockAction::LockNow {
                reason: LockReason::Timeout
            }
        );
    }

    #[test]
    fn activity_resets_timer() {
        let mut s = IdleLockState::new(cfg(15), 0);
        assert_eq!(
            s.evaluate(14 * 60 * 1000),
            IdleLockAction::ShowWarning {
                seconds_remaining: 60
            }
        );
        assert_eq!(
            s.handle_event(
                IdleLockEvent::Activity(ActivityKind::PointerClick),
                14 * 60 * 1000
            ),
            IdleLockAction::HideWarning
        );
        // after reset at 14m, evaluating at 28m means 14m elapsed since activity -> warning
        assert_eq!(
            s.evaluate(28 * 60 * 1000),
            IdleLockAction::ShowWarning {
                seconds_remaining: 60
            }
        );
        assert_eq!(
            s.evaluate(29 * 60 * 1000),
            IdleLockAction::LockNow {
                reason: LockReason::Timeout
            }
        );
    }

    #[test]
    fn manual_lock_overrides_reading() {
        let mut s = IdleLockState::new(cfg(15), 0);
        s.handle_event(IdleLockEvent::Reading(ReadingEvent::Started), 0);
        assert_eq!(
            s.handle_event(IdleLockEvent::ManualLock, 10_000),
            IdleLockAction::LockNow {
                reason: LockReason::Manual
            }
        );
    }

    #[test]
    fn disabled_timeout_never_auto_locks() {
        let mut s = IdleLockState::new(
            IdleLockConfig {
                timeout_seconds: None,
                ..cfg(15)
            },
            0,
        );
        assert_eq!(s.evaluate(24 * 60 * 60 * 1000), IdleLockAction::None);
    }

    #[test]
    fn warning_then_lock() {
        let mut s = IdleLockState::new(cfg(15), 0);
        let action = s.evaluate(14 * 60 * 1000);
        assert_eq!(
            action,
            IdleLockAction::ShowWarning {
                seconds_remaining: 60
            }
        );
        assert_eq!(
            s.evaluate(15 * 60 * 1000),
            IdleLockAction::LockNow {
                reason: LockReason::Timeout
            }
        );
    }

    #[test]
    fn activity_hides_warning() {
        let mut s = IdleLockState::new(cfg(15), 0);
        assert!(matches!(
            s.evaluate(14 * 60 * 1000),
            IdleLockAction::ShowWarning { .. }
        ));
        assert_eq!(
            s.handle_event(
                IdleLockEvent::Activity(ActivityKind::Keyboard),
                14 * 60 * 1000
            ),
            IdleLockAction::HideWarning
        );
    }

    #[test]
    fn reading_pause_only_while_foreground_focused() {
        let mut s = IdleLockState::new(cfg(15), 0);
        s.handle_event(IdleLockEvent::Reading(ReadingEvent::Started), 0);
        assert!(s.reading_active);
        assert!(s.foreground);
        assert!(s.focused);
        assert!(!s.suspended);
        assert!(s.config.pause_while_reading);
        assert!(s.reading_pause_active(0));
        // active reading in foreground/focused pauses timeout
        assert_eq!(s.evaluate(20 * 60 * 1000), IdleLockAction::None);
        // unfocused resumes timeout; evaluate returns lock because elapsed already past deadline
        let action = s.handle_event(
            IdleLockEvent::Lifecycle(LifecycleEvent::WindowUnfocused),
            20 * 60 * 1000,
        );
        assert_eq!(
            action,
            IdleLockAction::LockNow {
                reason: LockReason::Timeout
            }
        );
    }

    #[test]
    fn suspend_resume_locks_when_enabled() {
        let mut s = IdleLockState::new(cfg(15), 0);
        s.handle_event(
            IdleLockEvent::Lifecycle(LifecycleEvent::SystemSuspended),
            1000,
        );
        assert_eq!(
            s.handle_event(
                IdleLockEvent::Lifecycle(LifecycleEvent::SystemResumed),
                100_000
            ),
            IdleLockAction::LockNow {
                reason: LockReason::SuspendResume
            }
        );
    }

    #[test]
    fn reading_pause_has_hard_safety_cap() {
        let mut s = IdleLockState::new(cfg(15), 0);
        s.handle_event(IdleLockEvent::Reading(ReadingEvent::Started), 0);
        assert_eq!(s.evaluate(2 * 60 * 60 * 1000), IdleLockAction::None);
        assert_eq!(
            s.evaluate(MAX_READING_PAUSE_MS),
            IdleLockAction::LockNow {
                reason: LockReason::Timeout
            }
        );
    }

    #[test]
    fn config_change_applies_immediately() {
        let mut s = IdleLockState::new(cfg(15), 0);
        assert_eq!(
            s.handle_event(IdleLockEvent::ConfigChanged(cfg(5)), 6 * 60 * 1000),
            IdleLockAction::LockNow {
                reason: LockReason::Timeout
            }
        );
    }
}
