//! 啟動恢復失敗的紀錄與讀取入口。
use crate::pml::pml2001::api_service::implementation::StartupRestoreFailure;
use tauri::State;

#[derive(Default)]
pub(crate) struct StartupRestoreFailures(
    std::sync::Mutex<std::collections::HashMap<String, StartupRestoreFailure>>,
);

impl StartupRestoreFailures {
    pub(crate) fn record(&self, failure: StartupRestoreFailure) -> Result<(), String> {
        self.0
            .lock()
            .map_err(|_| "啟動失敗紀錄無法使用".to_owned())?
            .insert(failure.id.clone(), failure);
        Ok(())
    }

    fn snapshot(&self) -> Result<Vec<StartupRestoreFailure>, String> {
        let mut rows: Vec<_> = self
            .0
            .lock()
            .map_err(|_| "啟動失敗紀錄無法使用".to_owned())?
            .values()
            .cloned()
            .collect();
        rows.sort_by(|a, b| a.id.cmp(&b.id));
        Ok(rows)
    }
}

/// 管理頁重開時可讀回先於 WebView 掛載發生的啟動錯誤。
#[tauri::command]
pub(crate) fn startup_restore_failures(
    reports: State<'_, StartupRestoreFailures>,
) -> Result<Vec<StartupRestoreFailure>, String> {
    reports.snapshot()
}

#[cfg(test)]
mod restore_reports_tests {
    use crate::pml::pml2001::api_router::restore_reports::*;
    use std::sync::Arc;
    use std::sync::Mutex;

    fn failure(
        id: &str,
        reason: &str,
    ) -> crate::pml::pml2001::api_service::implementation::StartupRestoreFailure {
        crate::pml::pml2001::api_service::implementation::StartupRestoreFailure {
            id: id.to_owned(),
            name: format!("寵物{id}"),
            reason: reason.to_owned(),
        }
    }

    #[test]
    fn report_snapshot_is_per_uuid_sorted_and_same_uuid_replaces_older_error() {
        let reports = StartupRestoreFailures::default();
        reports.record(failure("b", "開窗失敗")).unwrap();
        reports.record(failure("a", "讀取失敗")).unwrap();
        reports.record(failure("b", "補償失敗")).unwrap();
        let rows = reports.snapshot().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "a");
        assert_eq!(rows[1].id, "b");
        assert_eq!(rows[1].reason, "補償失敗");
    }

    #[tokio::test]
    async fn failed_uuid_is_reported_and_next_uuid_is_still_attempted() {
        let reports = Arc::new(StartupRestoreFailures::default());
        let attempts = Arc::new(Mutex::new(Vec::<String>::new()));
        let for_attempt = attempts.clone();
        let for_report = reports.clone();
        crate::pml::pml2001::api_service::implementation::restore_each(
            vec!["a".to_string(), "b".to_string(), "c".to_string()],
            move |id| {
                let attempts = for_attempt.clone();
                async move {
                    attempts.lock().unwrap().push(id.clone());
                    if id == "b" {
                        Err("原生視窗失敗，活動已回滾".into())
                    } else {
                        Ok(())
                    }
                }
            },
            move |id, reason| {
                for_report.record(failure(&id, &reason)).unwrap();
            },
        )
        .await;
        assert_eq!(*attempts.lock().unwrap(), vec!["a", "b", "c"]);
        let rows = reports.snapshot().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "b");
        assert!(rows[0].reason.contains("已回滾"));
    }
}
