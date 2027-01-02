//! 重啟時恢復生活窗，並保存失敗紀錄供管理頁讀取。
use crate::pml::pml2001::api_service::implementation::StartupRestoreFailure;
use crate::pml::pml2001::api_service::implementation::restore_each;
use crate::pml::pml2001::api_service::life_window::{LifeDesktops, restore_life_window};
use crate::pml::pml2001::sql_service::store::ActivityStore;
use tauri::{Emitter, Manager, State};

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

/// 逐隻恢復上次出籠的寵物；單一失敗只記錄並通知，不影響其他寵物。
pub(crate) async fn restore_on_startup(app: tauri::AppHandle) {
    let _operation = crate::common::lifecycle::lifecycle_guard().await;
    let store = app.state::<ActivityStore>().inner().clone();
    let desktop = app.state::<LifeDesktops>().0;
    let pets = match store.prepare_idle_startup().await {
        Ok(pets) => pets,
        Err(error) => {
            // DB 失敗時不可誤認沒有寵物，更不可將其標成回籠。
            eprintln!("重啟讀取出籠寵物失敗：{error}");
            return;
        }
    };
    restore_each(
        pets,
        |pet| {
            let (store, app) = (store.clone(), app.clone());
            async move {
                restore_life_window(&store, &pet.id, || desktop(app.clone()).open(&pet)).await
            }
        },
        |pet, reason| {
            let failure = StartupRestoreFailure {
                id: pet.id,
                name: pet.name,
                reason,
            };
            // 先持久於此程序的查詢快照，再發事件以涵蓋 UI 尚未載入的情況。
            if let Err(e) = app
                .state::<StartupRestoreFailures>()
                .record(failure.clone())
            {
                eprintln!("保存寵物 {} 啟動失敗紀錄異常：{e}", failure.id);
            }
            if let Err(e) = app.emit("pet-startup-restore-failed", failure.clone()) {
                eprintln!("通知寵物 {} 啟動失敗異常：{e}", failure.id);
            }
            eprintln!("重啟恢復寵物 {} 失敗：{}", failure.id, failure.reason);
        },
    )
    .await;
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
