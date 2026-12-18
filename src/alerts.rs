//! Low-battery tracking: decides when to blink the overlay and when to send
//! a desktop notification.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::config::Config;
use crate::model::Controller;

/// How long the overlay blinks after a controller goes low / at each reminder.
const BLINK_FOR: Duration = Duration::from_secs(10);
const BLINK_PERIOD: Duration = Duration::from_millis(450);
const REMIND_EVERY: Duration = Duration::from_secs(5 * 60);
/// A low controller counts as recovered only this many points above the
/// threshold, so a reading flapping between 15% and 25% does not re-alert.
const HYSTERESIS: u8 = 5;

#[derive(Default)]
pub struct Alerts {
    /// Keys of the controllers currently considered low.
    low: HashSet<String>,
    blink_until: Option<Instant>,
    next_reminder: Option<Instant>,
}

impl Alerts {
    /// Updates the state from a new reading and returns the controllers
    /// that just became low (to notify about).
    pub fn update<'a>(
        &mut self,
        controllers: &'a [Controller],
        cfg: &Config,
        now: Instant,
    ) -> Vec<&'a Controller> {
        let mut newly_low = Vec::new();
        self.low.retain(|key| {
            controllers.iter().any(|c| {
                &c.key == key
                    && !c.plugged()
                    && c.percent.is_some_and(|p| p <= cfg.low_threshold.saturating_add(HYSTERESIS))
            })
        });
        for c in controllers {
            if c.is_low(cfg.low_threshold) && self.low.insert(c.key.clone()) {
                newly_low.push(c);
            }
        }
        if !newly_low.is_empty() {
            self.blink_until = Some(now + BLINK_FOR);
            self.next_reminder = Some(now + REMIND_EVERY);
        }
        if self.low.is_empty() {
            self.blink_until = None;
            self.next_reminder = None;
        }
        newly_low
    }

    /// Advances reminders; call every frame.
    pub fn tick(&mut self, now: Instant) {
        if let Some(at) = self.next_reminder
            && now >= at
        {
            self.blink_until = Some(now + BLINK_FOR);
            self.next_reminder = Some(now + REMIND_EVERY);
        }
    }

    pub fn is_low(&self, key: &str) -> bool {
        self.low.contains(key)
    }

    /// Whether low chips are hidden in this frame.
    pub fn blink_off(&self, now: Instant, started: Instant) -> bool {
        self.blink_until.is_some_and(|until| now < until)
            && (now - started).as_millis() / BLINK_PERIOD.as_millis() % 2 == 1
    }

    /// When the UI must wake up next even if nothing else happens.
    pub fn next_wakeup(&self, now: Instant) -> Option<Duration> {
        match self.blink_until {
            Some(until) if now < until => Some(BLINK_PERIOD / 2),
            _ => self.next_reminder.map(|at| at.saturating_duration_since(now)),
        }
    }
}

/// Fire-and-forget desktop notification (off the UI thread: D-Bus/WinRT can block).
pub fn notify_low(c: &Controller) {
    let summary = format!("{} battery low", c.name);
    let body = match c.percent {
        Some(p) if c.approximate => format!("About {p}% left"),
        Some(p) => format!("{p}% left"),
        None => "Battery low".into(),
    };
    std::thread::spawn(move || {
        let result = notify_rust::Notification::new()
            .appname("Battery Monitor")
            .summary(&summary)
            .body(&body)
            .icon("battery-caution")
            .show();
        if let Err(e) = result {
            log::warn!("notification failed: {e}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Charge, Connection, Family};

    fn pad(percent: u8, charge: Charge) -> Controller {
        Controller {
            key: "k".into(),
            name: "Pad".into(),
            family: Family::DualSense,
            connection: Connection::Wireless,
            percent: Some(percent),
            approximate: false,
            charge,
            source: "test",
        }
    }

    #[test]
    fn alerts_once_with_hysteresis() {
        let cfg = Config::default(); // threshold 20
        let mut a = Alerts::default();
        let t = Instant::now();
        assert_eq!(a.update(&[pad(55, Charge::Discharging)], &cfg, t).len(), 0);
        assert_eq!(a.update(&[pad(15, Charge::Discharging)], &cfg, t).len(), 1);
        assert_eq!(a.update(&[pad(15, Charge::Discharging)], &cfg, t).len(), 0);
        // 25% is within the hysteresis band: still low, no new alert.
        assert_eq!(a.update(&[pad(25, Charge::Discharging)], &cfg, t).len(), 0);
        assert_eq!(a.update(&[pad(15, Charge::Discharging)], &cfg, t).len(), 0);
        // Plugging in clears it; unplugging low alerts again.
        assert_eq!(a.update(&[pad(15, Charge::Charging)], &cfg, t).len(), 0);
        assert!(!a.is_low("k"));
        assert_eq!(a.update(&[pad(15, Charge::Discharging)], &cfg, t).len(), 1);
    }

    #[test]
    fn reminder_restarts_blink() {
        let cfg = Config::default();
        let mut a = Alerts::default();
        let t = Instant::now();
        a.update(&[pad(5, Charge::Discharging)], &cfg, t);
        let later = t + REMIND_EVERY + Duration::from_secs(1);
        assert_eq!(a.next_wakeup(t + BLINK_FOR), Some(REMIND_EVERY - BLINK_FOR));
        a.tick(later);
        assert_eq!(a.next_wakeup(later), Some(BLINK_PERIOD / 2));
    }
}
