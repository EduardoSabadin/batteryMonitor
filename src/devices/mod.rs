//! Controller discovery.
//!
//! A [`Backend`] is one way of asking the OS about controllers (Linux sysfs,
//! raw HID reports, XInput...). The [`Scanner`] runs the enabled backends in
//! priority order and drops controllers an earlier backend already reported,
//! and [`Monitor`] does that periodically on a background thread.

pub mod catalog;
pub mod hid;
#[cfg(target_os = "linux")]
pub mod sysfs;
#[cfg(windows)]
pub mod xinput;

use std::collections::HashSet;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use crate::model::Controller;

pub trait Backend: Send {
    fn name(&self) -> &'static str;

    /// Appends the controllers this backend can see to `out`.
    ///
    /// `seen` holds the keys already reported by higher-priority backends:
    /// skip those (ideally before doing any expensive I/O on them) and add
    /// the keys you report.
    fn poll(&mut self, seen: &mut HashSet<String>, out: &mut Vec<Controller>);
}

/// Backend names accepted by `--backend`, in default priority order.
pub fn available_backends() -> &'static [&'static str] {
    #[cfg(target_os = "linux")]
    return &["sysfs", "hid"];
    #[cfg(windows)]
    return &["hid", "xinput"];
    #[cfg(not(any(target_os = "linux", windows)))]
    return &["hid"];
}

/// Backends used when none are requested explicitly.
///
/// On Linux the kernel drivers (hid-playstation, xpadneo, hid-nintendo...)
/// already decode the battery and publish it in sysfs, which also needs no
/// device permissions, so raw HID is only an opt-in fallback there.
pub fn default_backend_names() -> &'static [&'static str] {
    #[cfg(target_os = "linux")]
    return &["sysfs"];
    #[cfg(not(target_os = "linux"))]
    return available_backends();
}

pub fn create_backend(name: &str) -> Option<Box<dyn Backend>> {
    match name {
        #[cfg(target_os = "linux")]
        "sysfs" => Some(Box::new(sysfs::SysfsBackend::new())),
        "hid" => Some(Box::new(hid::HidBackend::new())),
        #[cfg(windows)]
        "xinput" => Some(Box::new(xinput::XInputBackend)),
        _ => None,
    }
}

pub struct Scanner {
    backends: Vec<Box<dyn Backend>>,
}

impl Scanner {
    pub fn new(names: &[impl AsRef<str>]) -> Result<Self, String> {
        let backends = names
            .iter()
            .map(|n| {
                create_backend(n.as_ref()).ok_or_else(|| {
                    format!(
                        "unknown backend '{}' (available: {})",
                        n.as_ref(),
                        available_backends().join(", ")
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { backends })
    }

    pub fn scan(&mut self) -> Vec<Controller> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for backend in &mut self.backends {
            let before = out.len();
            backend.poll(&mut seen, &mut out);
            log::trace!("{}: {} controller(s)", backend.name(), out.len() - before);
        }
        // Stable order so "P1/P2" don't swap between polls.
        out.sort_by(|a, b| a.key.cmp(&b.key));
        out
    }
}

enum MonitorMsg {
    Refresh,
    SetInterval(Duration),
}

/// Polls the [`Scanner`] on a background thread. Dropping it stops the thread.
pub struct Monitor {
    tx: Sender<MonitorMsg>,
}

impl Monitor {
    /// `on_update` is called from the monitor thread after every scan whose
    /// result differs from the previous one (and once at startup).
    pub fn spawn(
        mut scanner: Scanner,
        interval: Duration,
        on_update: impl Fn(Vec<Controller>) + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("controller-monitor".into())
            .spawn(move || {
                let mut interval = interval;
                let mut last: Option<Vec<Controller>> = None;
                loop {
                    let now = scanner.scan();
                    if last.as_ref() != Some(&now) {
                        on_update(now.clone());
                        last = Some(now);
                    }
                    match rx.recv_timeout(interval) {
                        Ok(MonitorMsg::Refresh) | Err(RecvTimeoutError::Timeout) => {}
                        Ok(MonitorMsg::SetInterval(d)) => interval = d,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .expect("spawn monitor thread");
        Self { tx }
    }

    pub fn refresh(&self) {
        let _ = self.tx.send(MonitorMsg::Refresh);
    }

    pub fn set_interval(&self, interval: Duration) {
        let _ = self.tx.send(MonitorMsg::SetInterval(interval));
    }
}
