use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

type Active = Arc<Mutex<Option<(String, Arc<AtomicBool>)>>>;

#[derive(Default)]
pub(crate) struct ScanJobs(Active);

pub(crate) struct ScanJob {
    active: Active,
    cancelled: Arc<AtomicBool>,
}

/// SCM2001 只依賴掃描能力；檔案走訪與授權根由原生組裝位置接入。
pub(crate) trait ScanPort {
    type Preview;

    fn scan(&self, cancelled: &dyn Fn() -> bool) -> Result<Self::Preview, ScanFailure>;
}

pub(crate) enum ScanFailure {
    Cancelled,
    Failed(String),
}

impl ScanJobs {
    /// 註冊一個一般掃描；主視窗同時只有一份工作。
    pub(crate) fn start(&self, id: String) -> Result<ScanJob, String> {
        let mut slot = self.0.lock().map_err(|_| "無法讀取掃描狀態")?;
        if slot.is_some() {
            return Err("已有掃描正在執行".into());
        }
        let cancelled = Arc::new(AtomicBool::new(false));
        *slot = Some((id, cancelled.clone()));
        Ok(ScanJob {
            active: self.0.clone(),
            cancelled,
        })
    }

    /// 僅通知目前對應的工作，遲來的要求不終止新的掃描。
    pub(crate) fn cancel(&self, id: &str) -> bool {
        let Ok(slot) = self.0.lock() else {
            return false;
        };
        if let Some((current, flag)) = slot.as_ref().filter(|(current, _)| current == id) {
            debug_assert_eq!(current, id);
            flag.store(true, Ordering::Relaxed);
            true
        } else {
            false
        }
    }
}

impl ScanJob {
    pub(crate) fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub(crate) fn run<P: ScanPort>(&self, port: &P) -> Result<Option<P::Preview>, String> {
        match port.scan(&|| self.cancelled()) {
            Ok(_) if self.cancelled() => Ok(None),
            Ok(preview) => Ok(Some(preview)),
            Err(ScanFailure::Cancelled) => Ok(None),
            Err(ScanFailure::Failed(message)) => Err(message),
        }
    }
}

impl Drop for ScanJob {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.active.lock() {
            *slot = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ScanFailure, ScanJobs, ScanPort};

    struct CancelDuringScan<'a>(&'a ScanJobs);

    impl ScanPort for CancelDuringScan<'_> {
        type Preview = &'static str;

        fn scan(&self, cancelled: &dyn Fn() -> bool) -> Result<Self::Preview, ScanFailure> {
            assert!(!cancelled());
            assert!(self.0.cancel("7"));
            Ok("partial preview")
        }
    }

    #[test]
    fn scm2001_unit_004_cancelled_job_discards_late_preview_and_releases_slot() {
        let jobs = ScanJobs::default();
        let job = jobs.start("7".into()).unwrap();
        assert_eq!(job.run(&CancelDuringScan(&jobs)).unwrap(), None);
        drop(job);
        assert!(jobs.start("8".into()).is_ok());
    }
}
