//! A receipt for an adopted host sample. Never start a monitor or read history here.
use super::{Local, archive::Source};
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

fn now() -> u64 {
    UNIX_EPOCH.elapsed().unwrap_or_default().as_secs()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Summary {
    at: u64,
    state: &'static str,
}

pub(super) struct Evidence {
    device: String,
    pub(super) source: Source,
    started: u64,
    newest: u64,
    last: Option<Summary>,
}

impl Evidence {
    pub(super) fn new(device: &str, source: Source) -> Self {
        Self {
            device: device.into(),
            source,
            started: now(),
            newest: 0,
            last: None,
        }
    }

    fn at(&self, time: u64) -> Option<Summary> {
        let deadline = self.started + 45;
        self.last.or_else(|| {
            (time >= deadline).then_some(Summary {
                at: deadline,
                state: "fail",
            })
        })
    }

    pub(super) fn accept(&mut self, millis: u64) {
        let at = millis / 1000;
        // Denial clears the UI timeline. A replay after reconnect still
        // cannot supersede the last accepted time, even with clock skew.
        if at > self.newest && self.at(now()).is_none_or(|last| at > last.at) {
            self.newest = at;
            self.last = Some(Summary { at, state: "ok" });
        }
    }

    pub(super) fn fail(&mut self) {
        let time = now();
        if self.at(time).is_none_or(|last| last.state != "fail") {
            self.last = Some(Summary {
                at: time,
                state: "fail",
            });
        }
    }
}

impl Local {
    pub fn sync_summary(&self) -> Option<Summary> {
        self.active()?;
        self.sync.as_ref()?.at(now())
    }

    // Stop the subscription and discard credentials even during a transient
    // outage. Only the receipt for this device survives until the next lease.
    pub fn interrupt_host(&mut self, device: &str) {
        let sync = self.sync.take().filter(|s| s.device == device);
        self.sync_host(None);
        self.sync = sync;
    }
}

pub struct Writer {
    folder: PathBuf,
    last: Option<Option<Summary>>,
}

impl Writer {
    pub fn new(app_local_data: &Path) -> Self {
        let mut writer = Self {
            folder: app_local_data.join("supervisor"),
            last: None,
        };
        let _ = writer.publish(None);
        writer
    }

    pub fn publish(&mut self, sample: Option<Summary>) -> io::Result<()> {
        // The user opts in by creating the marker in this app profile.
        let sample = sample.filter(|_| self.folder.join("enabled").is_file());
        if self.last == Some(sample) {
            return Ok(());
        }
        let dest = self.folder.join("sync.json");
        if let Some(value) = sample {
            let mut file = tempfile::NamedTempFile::new_in(&self.folder)?;
            serde_json::to_writer(file.as_file_mut(), &value)?;
            file.persist(dest)?;
        } else if let Err(e) = fs::remove_file(dest)
            && e.kind() != io::ErrorKind::NotFound
        {
            return Err(e);
        }
        self.last = Some(sample);
        Ok(())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.publish(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::{mqtt::Broker, timeline::Point};

    fn lease() -> Option<(String, Broker)> {
        Some((
            "device".into(),
            Broker {
                address: "mqtts://hub.example".into(),
                topic: "host/main/state".into(),
                username: "reader".into(),
                password: "example".into(),
            },
        ))
    }

    fn point(at: u64) -> Point {
        Point {
            at: at * 1000 + 999,
            ..Point::default()
        }
    }

    #[test]
    fn only_a_new_accepted_point_can_recover() {
        let mut local = Local::default();
        let (probe, _, _) = local.sync_host(lease()).unwrap();
        local.host_event(probe, Err("waiting"));
        assert_eq!(local.sync_summary(), None);
        local.start();
        let (epoch, _, _) = local.sync_host(lease()).unwrap();
        local.host_event(probe, Ok(point(now())));
        local.host_event(epoch, Err("waiting"));
        assert_eq!(local.sync_summary(), None);
        let first = now() - 3;
        local.host_event(epoch, Ok(point(first)));
        local.host_event(epoch, Ok(point(first - 1)));
        assert_eq!(
            local.sync_summary(),
            Some(Summary {
                at: first,
                state: "ok"
            })
        );
        local.host_event(epoch, Err("offline"));
        let failed = local.sync_summary().unwrap();
        assert_eq!(failed.state, "fail");
        for state in ["waiting", "invalid", "denied", "waiting"] {
            local.host_event(epoch, Err(state));
            assert_eq!(local.sync_summary(), Some(failed));
        }
        local.host_event(epoch, Ok(point(first)));
        assert_eq!(local.sync_summary(), Some(failed));
        local.host_event(epoch, Ok(point(failed.at + 1)));
        let recovered = local.sync_summary();
        assert_eq!(
            recovered,
            Some(Summary {
                at: failed.at + 1,
                state: "ok"
            })
        );
        local.interrupt_host("device");
        assert!(local.host_lease.is_none());
        assert_eq!(local.sync_summary(), recovered);
        local.host_event(epoch, Err("offline"));
        assert_eq!(local.sync_summary(), recovered);
        local.sync_host(lease()).unwrap();
        assert_eq!(local.sync_summary(), recovered);
        let mut changed = lease();
        changed.as_mut().unwrap().1.topic = "host/new/state".into();
        local.sync_host(changed).unwrap();
        assert_eq!(local.sync_summary(), None);
        local.sync_host(None);
        assert!(local.sync.is_none());
        local.stop();
        assert_eq!(local.sync_summary(), None);
    }

    #[test]
    fn denial_cannot_make_a_replayed_point_new_again() {
        let mut local = Local::default();
        local.start();
        let (epoch, _, _) = local.sync_host(lease()).unwrap();
        let at = now() + 3;
        local.host_event(epoch, Ok(point(at)));
        local.host_event(epoch, Err("denied"));
        local.host_event(epoch, Ok(point(at)));
        assert_eq!(local.sync_summary().unwrap().state, "fail");
        local.host_event(epoch, Ok(point(at + 1)));
        assert_eq!(local.sync_summary().unwrap().state, "ok");
    }

    #[test]
    fn first_sample_deadline_survives_rotation_and_reconnect() {
        let mut local = Local::default();
        local.start();
        let (old, _, _) = local.sync_host(lease()).unwrap();
        let start = now() - 45;
        local.sync.as_mut().unwrap().started = start;
        assert_eq!(local.sync.as_ref().unwrap().at(start + 44), None);
        let mut rotated = lease();
        rotated.as_mut().unwrap().1.password = "rotated".into();
        let (epoch, _, _) = local.sync_host(rotated).unwrap();
        local.host_event(old, Ok(point(start + 46)));
        local.host_event(epoch, Err("waiting"));
        local.host_event(epoch, Ok(point(start + 42)));
        assert_eq!(
            local.sync_summary(),
            Some(Summary {
                at: start + 45,
                state: "fail"
            })
        );
        local.host_event(epoch, Ok(point(start + 46)));
        assert_eq!(local.sync_summary().unwrap().state, "ok");
        local.stop();
        local.host_event(epoch, Ok(point(start + 47)));
        assert_eq!(local.sync_summary(), None);
    }

    #[test]
    fn opt_in_atomic_retry_and_cleanup() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("supervisor");
        fs::create_dir(&folder).unwrap();
        let dest = folder.join("sync.json");
        fs::write(&dest, "previous instance").unwrap();
        let mut out = Writer::new(tmp.path());
        let sample = Some(Summary {
            at: 123,
            state: "ok",
        });
        out.publish(sample).unwrap();
        assert!(!dest.exists());
        fs::write(folder.join("enabled"), "").unwrap();
        fs::create_dir(&dest).unwrap();
        assert!(out.publish(sample).is_err());
        fs::remove_dir(&dest).unwrap();
        out.publish(sample).unwrap();
        assert_eq!(
            fs::read_to_string(&dest).unwrap(),
            r#"{"at":123,"state":"ok"}"#
        );
        let original = folder.join("original");
        fs::hard_link(&dest, &original).unwrap();
        out.publish(Some(Summary {
            at: 124,
            state: "fail",
        }))
        .unwrap();
        assert_eq!(
            fs::read_to_string(&original).unwrap(),
            r#"{"at":123,"state":"ok"}"#
        );
        fs::remove_file(folder.join("enabled")).unwrap();
        out.publish(sample).unwrap();
        assert!(!dest.exists());
        fs::write(folder.join("enabled"), "").unwrap();
        out.publish(sample).unwrap();
        drop(out);
        assert!(!dest.exists());
    }
}
