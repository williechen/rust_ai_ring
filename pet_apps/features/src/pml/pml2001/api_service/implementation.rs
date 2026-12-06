use crate::pml::pml2001::api_dto::implementation::IdleAction;
use std::future::Future;

/// 籠內狀態讀取由應用層契約隔離儲存細節。
pub trait CageQuery {
    fn read(&self, id: &str) -> impl Future<Output = Result<bool, String>> + Send;
}

pub async fn read(store: &impl CageQuery, id: &str) -> Result<bool, String> {
    store.read(id).await
}

pub const INITIAL_IDLE_SECONDS: u64 = 300;

#[derive(Clone, Debug)]
pub struct Schedule {
    pub action: IdleAction,
    pub selections: u64,
    pub deadline: u64,
}

impl Schedule {
    pub fn new(now: u64) -> Self {
        Self {
            action: IdleAction::Idle,
            selections: 0,
            deadline: now.saturating_add(INITIAL_IDLE_SECONDS),
        }
    }

    pub fn response(&mut self, now: u64) {
        *self = Self::new(now);
    }

    fn reconcile_choice(&mut self, choice: &str) -> bool {
        match self.action {
            IdleAction::Walk if choice != "walk" => self.action = IdleAction::Idle,
            IdleAction::Sit if choice != "sit" => self.action = IdleAction::Idle,
            _ => return false,
        }
        true
    }

    /// 只使用單調時鐘計算閒置時間，候選活動與亂數熵由外層轉接器提供。
    pub fn poll(
        &mut self,
        now: u64,
        walk: bool,
        sit: bool,
        choice: u128,
        delay: u128,
    ) -> Option<IdleAction> {
        if now < self.deadline {
            return None;
        }
        let mut pool = vec![IdleAction::Idle, IdleAction::Sleep];
        if sit {
            pool.push(IdleAction::Sit);
        } else if walk {
            pool.push(IdleAction::Walk);
        }
        self.action = pool[(choice % pool.len() as u128) as usize];
        self.selections = self.selections.saturating_add(1);
        self.deadline = now.saturating_add((5 + (delay % 11) as u64) * 60);
        Some(self.action)
    }
}

#[cfg(test)]
mod tests {
    use crate::pml::pml2001::api_service::implementation::*;

    #[test]
    fn pml2001_unit_001_first_selection_at_five_minutes_and_response_restarts() {
        let mut s = Schedule::new(10);
        assert_eq!(s.poll(309, true, false, 2, 0), None);
        assert_eq!(s.poll(310, true, false, 2, 0), Some(IdleAction::Walk));
        s.response(400);
        assert_eq!(s.deadline, 700);
        assert_eq!(s.selections, 0);
        assert_eq!(s.poll(699, false, true, 2, 10), None);
        assert_eq!(s.poll(700, false, true, 2, 10), Some(IdleAction::Sit));
        assert_eq!(s.deadline, 1600);
    }

    #[test]
    fn pml2001_unit_004_disabling_active_choice_keeps_existing_schedule() {
        for (walk, sit, previous, next) in [
            (true, false, "walk", "none"),
            (true, false, "walk", "sit"),
            (false, true, "sit", "walk"),
        ] {
            let mut schedule = Schedule::new(0);
            assert!(matches!(
                schedule.poll(300, walk, sit, 2, 0),
                Some(IdleAction::Walk | IdleAction::Sit)
            ));
            assert!(!schedule.reconcile_choice(previous));
            assert!(schedule.reconcile_choice(next));
            assert_eq!(schedule.action, IdleAction::Idle);
            assert_eq!(schedule.selections, 1);
            assert_eq!(schedule.deadline, 600);
            assert_eq!(schedule.poll(301, !walk, !sit, 2, 0), None);
        }
    }

    #[test]
    fn pml2001_unit_002_random_schedule_is_inclusive_five_to_fifteen_and_only_eligible_actions() {
        for seed in 0..110 {
            for (walk, sit) in [(false, false), (true, false), (false, true), (true, true)] {
                let mut s = Schedule::new(0);
                let action = s.poll(300, walk, sit, seed, seed).unwrap();
                assert!((300..=900).contains(&(s.deadline - 300)));
                if !walk || sit {
                    assert_ne!(action, IdleAction::Walk);
                }
                if !sit {
                    assert_ne!(action, IdleAction::Sit);
                }
            }
        }
    }
}

/// 以持久化與視窗操作閉包隔離外部作用，應用用例不依賴 Tauri 或 SQLx 型別。
pub async fn persist_then_open<W, F, O>(
    old_caged: bool,
    mut write: W,
    open_window: O,
) -> Result<(), String>
where
    W: FnMut(bool) -> F,
    F: std::future::Future<Output = Result<(), String>>,
    O: FnOnce() -> Result<(), String>,
{
    write(false).await?;
    if let Err(error) = open_window() {
        return match write(old_caged).await {
            Ok(()) => Err(format!("開窗失敗，已恢復原回籠值：{error}")),
            Err(rollback) => Err(format!("開窗失敗：{error}；DB 補償失敗：{rollback}")),
        };
    }
    Ok(())
}

pub async fn persist_then_close<W, F, C>(mut write: W, close_window: C) -> Result<(), String>
where
    W: FnMut(bool) -> F,
    F: std::future::Future<Output = Result<(), String>>,
    C: FnOnce() -> Result<(), String>,
{
    write(true).await?;
    if let Err(error) = close_window() {
        return match write(false).await {
            Ok(()) => Err(format!("關閉寵物視窗失敗，已恢復出籠狀態：{error}")),
            Err(rollback) => Err(format!(
                "關閉寵物視窗失敗：{error}；回復資料庫亦失敗：{rollback}"
            )),
        };
    }
    Ok(())
}

/// 原生操作失敗時還原完整活動快照，不能只用回籠布林值替代，
/// 否則會遺失坐下或同時存在的其他活動狀態。
pub async fn persist_then_apply<W, WF, A, R, RF>(
    write: W,
    apply: A,
    restore: R,
) -> Result<(), String>
where
    W: FnOnce() -> WF,
    WF: std::future::Future<Output = Result<(), String>>,
    A: FnOnce() -> Result<(), String>,
    R: FnOnce() -> RF,
    RF: std::future::Future<Output = Result<(), String>>,
{
    write().await?;
    if let Err(error) = apply() {
        return match restore().await {
            Ok(()) => Err(format!("原生操作失敗，已恢復活動狀態：{error}")),
            Err(rollback) => Err(format!("原生操作失敗：{error}；活動補償失敗：{rollback}")),
        };
    }
    Ok(())
}

/// 逐隻恢復，保留每個失敗的診斷，單一 UUID 不阻止下一隻。
pub async fn restore_each<P, Run, Fut, Failure>(pets: Vec<P>, mut restore: Run, mut report: Failure)
where
    P: Clone,
    Run: FnMut(P) -> Fut,
    Fut: std::future::Future<Output = Result<(), String>>,
    Failure: FnMut(P, String),
{
    for pet in pets {
        let target = pet.clone();
        if let Err(error) = restore(pet).await {
            report(target, error);
        }
    }
}

/// 管理頁的啟動恢復失敗通知；僅攜帶寵物識別及不含憑證的錯誤訊息。
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StartupRestoreFailure {
    pub id: String,
    pub name: String,
    pub reason: String,
}

#[cfg(test)]
mod lifecycle_contract_tests {
    use crate::pml::pml2001::api_service::implementation::*;
    use std::cell::Cell;
    use std::cell::RefCell;
    use std::future::Future;
    use std::future::ready;
    use std::task::Context;
    use std::task::Poll;
    use std::task::Waker;

    // 測試閉包只提供立即就緒的結果；若仍在等待，必須明確失敗，
    // 不能假裝已由正式非同步執行器完成。
    fn complete_ready<F: Future>(future: F) -> F::Output {
        let mut future = std::pin::pin!(future);
        match future
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()))
        {
            Poll::Ready(value) => value,
            Poll::Pending => panic!("fixture unexpectedly yielded"),
        }
    }
    #[test]
    fn persist_failure_never_opens_or_closes_a_window() {
        complete_ready(async {
            let opened = Cell::new(false);
            let writes = RefCell::new(Vec::new());
            let result = persist_then_open(
                true,
                |flag| {
                    writes.borrow_mut().push(flag);
                    ready(Err("DB".into()))
                },
                || {
                    opened.set(true);
                    Ok(())
                },
            )
            .await;
            assert!(result.is_err());
            assert!(!opened.get());
            assert_eq!(*writes.borrow(), vec![false]);
        });
    }

    #[test]
    fn open_failure_restores_the_actual_old_flag() {
        complete_ready(async {
            for old in [true, false] {
                let writes = RefCell::new(Vec::new());
                let result = persist_then_open(
                    old,
                    |flag| {
                        writes.borrow_mut().push(flag);
                        ready(Ok(()))
                    },
                    || Err("native".into()),
                )
                .await;
                assert!(result.unwrap_err().contains("native"));
                assert_eq!(*writes.borrow(), vec![false, old]);
            }
        });
    }

    #[test]
    fn success_writes_once_and_rollback_error_is_visible() {
        complete_ready(async {
            let writes = RefCell::new(Vec::new());
            persist_then_open(
                true,
                |flag| {
                    writes.borrow_mut().push(flag);
                    ready(Ok(()))
                },
                || Ok(()),
            )
            .await
            .unwrap();
            assert_eq!(*writes.borrow(), vec![false]);
            let calls = Cell::new(0);
            let error = persist_then_open(
                true,
                |_| {
                    calls.set(calls.get() + 1);
                    ready(if calls.get() == 1 {
                        Ok(())
                    } else {
                        Err("rollback".into())
                    })
                },
                || Err("native".into()),
            )
            .await
            .unwrap_err();
            assert!(error.contains("native") && error.contains("rollback"));
        });
    }

    #[test]
    fn caging_does_not_close_when_db_write_fails() {
        complete_ready(async {
            let closed = Cell::new(false);
            let writes = RefCell::new(Vec::new());
            let result = persist_then_close(
                |flag| {
                    writes.borrow_mut().push(flag);
                    ready(Err("db".into()))
                },
                || {
                    closed.set(true);
                    Ok(())
                },
            )
            .await;
            assert!(result.is_err());
            assert!(!closed.get());
            assert_eq!(*writes.borrow(), vec![true]);
        });
    }

    #[test]
    fn native_close_failure_restores_uncaged_or_reports_rollback_failure() {
        complete_ready(async {
            for fail_rollback in [false, true] {
                let writes = RefCell::new(Vec::new());
                let result = persist_then_close(
                    |flag| {
                        writes.borrow_mut().push(flag);
                        ready(if !flag && fail_rollback {
                            Err("rollback".into())
                        } else {
                            Ok(())
                        })
                    },
                    || Err("native".into()),
                )
                .await
                .unwrap_err();
                assert_eq!(*writes.borrow(), vec![true, false]);
                assert!(result.contains("native"));
                assert_eq!(result.contains("rollback"), fail_rollback);
            }
        });
    }

    #[test]
    fn successful_cage_writes_once_then_closes_once() {
        complete_ready(async {
            let closed = Cell::new(0);
            let writes = RefCell::new(Vec::new());
            persist_then_close(
                |flag| {
                    writes.borrow_mut().push(flag);
                    ready(Ok(()))
                },
                || {
                    closed.set(closed.get() + 1);
                    Ok(())
                },
            )
            .await
            .unwrap();
            assert_eq!(*writes.borrow(), vec![true]);
            assert_eq!(closed.get(), 1);
        });
    }

    #[test]
    fn close_runs_after_persist_and_rollback_runs_after_failed_close() {
        complete_ready(async {
            let events = RefCell::new(Vec::new());
            let error = persist_then_close(
                |flag| {
                    events.borrow_mut().push(if flag {
                        "persist-caged"
                    } else {
                        "restore-uncaged"
                    });
                    ready(Ok(()))
                },
                || {
                    events.borrow_mut().push("close");
                    Err("native".into())
                },
            )
            .await
            .unwrap_err();
            assert_eq!(
                *events.borrow(),
                vec!["persist-caged", "close", "restore-uncaged"]
            );
            assert_eq!(error, "關閉寵物視窗失敗，已恢復出籠狀態：native");
        });
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// 以目前 SQLite 資格、排程與生活窗狀態決定位移。
pub(crate) async fn desktop_step_allowed(
    store: &impl crate::pml::pml2001::sql_mapper::RoamEligibilityStore,
    id: &str,
    schedule_walking: bool,
    state: Option<crate::common::domain::PetState>,
) -> Result<bool, String> {
    let enabled = store.walk_enabled(id).await?;
    Ok(enabled
        && schedule_walking
        && state.is_some_and(|state| state != crate::common::domain::PetState::Sleeping))
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod desktop_roam_eligibility_tests {
    use super::desktop_step_allowed;
    use crate::common::domain::PetState;
    use crate::pml::pml2001::sql_mapper::RoamEligibilityStore;

    struct Choice(Option<bool>);
    impl RoamEligibilityStore for Choice {
        async fn walk_enabled(&self, id: &str) -> Result<bool, String> {
            assert_eq!(id, "pet-a");
            self.0.ok_or_else(|| "活動讀取失敗".into())
        }
    }

    #[tokio::test]
    async fn pml2001_unit_003_desktop_step_requires_current_walk_choice_and_live_awake_pet() {
        let awake = Some(PetState::Idle);
        assert!(
            desktop_step_allowed(&Choice(Some(true)), "pet-a", true, awake)
                .await
                .unwrap()
        );
        assert!(
            !desktop_step_allowed(&Choice(Some(false)), "pet-a", true, awake)
                .await
                .unwrap()
        );
        assert!(
            !desktop_step_allowed(&Choice(Some(true)), "pet-a", false, awake)
                .await
                .unwrap()
        );
        assert!(
            !desktop_step_allowed(&Choice(Some(true)), "pet-a", true, None)
                .await
                .unwrap()
        );
        assert!(
            !desktop_step_allowed(&Choice(Some(true)), "pet-a", true, Some(PetState::Sleeping))
                .await
                .unwrap()
        );
        assert!(
            desktop_step_allowed(&Choice(None), "pet-a", true, awake)
                .await
                .is_err()
        );
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod idle_sessions {
    use super::Schedule;
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    use std::time::Instant;
    pub(crate) struct Entry {
        pub(crate) started: Instant,
        pub(crate) token: uuid::Uuid,
        pub(crate) model: Schedule,
        #[cfg(feature = "e2e-tests")]
        pub(crate) offset: u64,
    }

    impl Entry {
        pub(crate) fn now(&self) -> u64 {
            #[cfg(feature = "e2e-tests")]
            if std::env::var("RING_TEST_CLOCK").ok().as_deref() == Some("1") {
                return self.offset;
            }
            self.started.elapsed().as_secs()
        }
    }

    pub(crate) fn entries() -> &'static Mutex<HashMap<String, Entry>> {
        static ENTRIES: OnceLock<Mutex<HashMap<String, Entry>>> = OnceLock::new();
        ENTRIES.get_or_init(Mutex::default)
    }

    pub(crate) fn remove(id: &str) {
        if let Ok(mut all) = entries().lock() {
            all.remove(id);
        }
    }

    pub(crate) fn walking(id: &str) -> bool {
        entries().lock().is_ok_and(|all| {
            all.get(id).is_some_and(|e| {
                e.model.action == crate::pml::pml2001::api_dto::implementation::IdleAction::Walk
            })
        })
    }

    use crate::common::domain::{PetCommand, PetState};
    use crate::pml::pml2001::api_dto::implementation::{IdleAction, IdleStatus};
    use crate::pml::pml2001::sql_mapper::{IdleChoiceStore, LifeWindowStore};

    pub(crate) trait IdleWindow: Sync {
        fn is_open(&self, id: &str) -> Result<bool, String>;
        fn state(&self, id: &str) -> Result<PetState, String>;
        fn dispatch(&self, id: &str, command: PetCommand) -> Result<(), String>;
        fn publish(&self, status: IdleStatus);
    }

    fn status(id: &str) -> Result<IdleStatus, String> {
        let all = entries().lock().map_err(|_| "自然活動狀態無法使用")?;
        Ok(match all.get(id) {
            Some(e) => IdleStatus {
                pet_id: id.into(),
                outside: true,
                action: Some(e.model.action),
                selection_revision: e.model.selections,
                next_in_seconds: Some(e.model.deadline.saturating_sub(e.now())),
            },
            None => IdleStatus {
                pet_id: id.into(),
                outside: false,
                action: None,
                selection_revision: 0,
                next_in_seconds: None,
            },
        })
    }

    pub(crate) async fn read(store: &impl LifeWindowStore, id: &str) -> Result<IdleStatus, String> {
        store.load_profile(id).await?;
        status(id)
    }

    fn publish(id: &str, window: &impl IdleWindow) {
        if let Ok(snapshot) = status(id) {
            window.publish(snapshot);
        }
    }

    fn apply(window: &impl IdleWindow, id: &str, action: IdleAction) -> Result<(), String> {
        let state = window.state(id)?;
        if state == PetState::Sleeping && action != IdleAction::Sleep {
            window.dispatch(id, PetCommand::Wake)?;
        }
        if state == PetState::Interacting {
            window.dispatch(id, PetCommand::FinishInteraction)?;
        }
        if action == IdleAction::Sleep && window.state(id)? != PetState::Sleeping {
            window.dispatch(id, PetCommand::Sleep)?;
        }
        publish(id, window);
        Ok(())
    }

    pub(crate) fn start(id: &str, window: &impl IdleWindow) -> Option<uuid::Uuid> {
        let token = uuid::Uuid::new_v4();
        {
            let mut all = entries().lock().ok()?;
            if all.contains_key(id) {
                return None;
            }
            all.insert(
                id.into(),
                Entry {
                    started: std::time::Instant::now(),
                    token,
                    model: super::Schedule::new(0),
                    #[cfg(feature = "e2e-tests")]
                    offset: 0,
                },
            );
        }
        publish(id, window);
        Some(token)
    }

    pub(crate) async fn run(
        store: &impl IdleChoiceStore,
        window: &impl IdleWindow,
        id: &str,
        token: uuid::Uuid,
    ) {
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            // 同一把鎖涵蓋 token 核對與本輪副作用，舊工作不能推進重開後的新生活窗。
            let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
            if !entries()
                .lock()
                .is_ok_and(|all| all.get(id).is_some_and(|e| e.token == token))
            {
                break;
            }
            if let Err(error) = poll(store, window, id).await {
                eprintln!("自然活動暫停：{error}");
            }
        }
    }

    async fn poll(
        store: &impl IdleChoiceStore,
        window: &impl IdleWindow,
        id: &str,
    ) -> Result<(), String> {
        if !window.is_open(id)? {
            remove(id);
            return Ok(());
        }
        let due = entries()
            .lock()
            .map_err(|_| "自然活動鎖無法使用")?
            .get(id)
            .is_some_and(|e| e.now() >= e.model.deadline);
        if !due {
            return Ok(());
        }
        let eligible = store.read_choice(id, true).await?;
        let selected = entries()
            .lock()
            .map_err(|_| "自然活動鎖無法使用")?
            .get_mut(id)
            .and_then(|e| {
                e.model.poll(
                    e.now(),
                    eligible.roaming,
                    eligible.sitting,
                    uuid::Uuid::new_v4().as_u128(),
                    uuid::Uuid::new_v4().as_u128(),
                )
            });
        if let Some(action) = selected {
            apply(window, id, action)?;
        }
        Ok(())
    }

    pub(crate) fn response(window: &impl IdleWindow, id: &str) -> Result<(), String> {
        let exists = {
            let mut all = entries().lock().map_err(|_| "自然活動鎖無法使用")?;
            all.get_mut(id).map(|e| e.model.response(e.now())).is_some()
        };
        if exists {
            apply(window, id, IdleAction::Idle)?;
        }
        Ok(())
    }

    /// 資格提交後立即取消已失去資格的動作；自然排程的期限與選取計數維持原值。
    pub(crate) fn reconcile_choice(window: &impl IdleWindow, id: &str, choice: &str) {
        let changed = entries().lock().is_ok_and(|mut all| {
            all.get_mut(id)
                .is_some_and(|entry| entry.model.reconcile_choice(choice))
        });
        if changed {
            publish(id, window);
        }
    }

    #[cfg(feature = "e2e-tests")]
    pub(crate) async fn advance(
        store: &(impl IdleChoiceStore + LifeWindowStore),
        window: &impl IdleWindow,
        id: &str,
        seconds: u64,
    ) -> Result<IdleStatus, String> {
        let _operation = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
        store.load_profile(id).await?;
        if let Some(e) = entries()
            .lock()
            .map_err(|_| "自然活動鎖無法使用")?
            .get_mut(id)
        {
            e.offset = e.offset.saturating_add(seconds);
        }
        poll(store, window, id).await?;
        status(id)
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod roam {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::Duration;

    use super::desktop_step_allowed;
    use crate::common::domain::PetState;
    use crate::pml::pml2001::sql_mapper::RoamEligibilityStore;

    const ROAM_INTERVAL: Duration = Duration::from_millis(50);
    const ROAM_VERIFY_INTERVAL: Duration = Duration::from_millis(200);
    const ROAM_STALL_LIMIT: u8 = 3;
    const UNEXPECTED_MOVE_TOLERANCE: i64 = 32;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct Position {
        pub(crate) x: i32,
        pub(crate) y: i32,
    }

    pub(crate) struct Size {
        pub(crate) width: u32,
        pub(crate) height: u32,
    }

    pub(crate) struct WorkArea {
        pub(crate) position: Position,
        pub(crate) size: Size,
    }

    /// 取得原生窗幾何資訊與執行指定位置。
    pub(crate) trait RoamWindow: Send {
        fn position(&self) -> Result<Position, String>;
        fn size(&self) -> Result<Size, String>;
        fn work_area(&self) -> Result<WorkArea, String>;
        fn move_to(&self, requested: Position) -> Result<(), String>;
    }

    /// 對指定寵物提供視窗與目前的執行狀態。
    pub(crate) trait RoamDesktop: Send + Sync {
        type Window: RoamWindow;
        fn window(&self, label: &str) -> Option<Self::Window>;
        fn state(&self, id: &str) -> Option<PetState>;
    }

    fn roam_tasks() -> &'static Mutex<HashMap<String, Arc<AtomicBool>>> {
        static TASKS: OnceLock<Mutex<HashMap<String, Arc<AtomicBool>>>> = OnceLock::new();
        TASKS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(crate) fn register_task(label: &str) -> Option<Arc<AtomicBool>> {
        let mut tasks = roam_tasks().lock().ok()?;
        let active = Arc::new(AtomicBool::new(true));
        if let Some(previous) = tasks.insert(label.to_owned(), active.clone()) {
            previous.store(false, Ordering::Release);
        }
        Some(active)
    }

    fn finish_task(label: &str, active: &Arc<AtomicBool>) {
        if let Ok(mut tasks) = roam_tasks().lock()
            && tasks
                .get(label)
                .is_some_and(|current| Arc::ptr_eq(current, active))
        {
            tasks.remove(label);
        }
    }

    pub(crate) fn stop_for_pet(label: &str) {
        if let Ok(tasks) = roam_tasks().lock()
            && let Some(active) = tasks.get(label)
        {
            active.store(false, Ordering::Release);
        }
    }
    pub(crate) fn no_roaming_space(dx: i32, dy: i32) -> bool {
        dx == 0 && dy == 0
    }
    /// 由寵物漫遊模組判斷是否允許啟動原生位移。
    pub(crate) fn roam_enabled_value(value: Option<&str>) -> bool {
        matches!(value, Some("true" | "1"))
    }

    /// 執行每隻寵物的漫遊工作。工作重開或視窗關閉時取消舊工作。
    pub(crate) async fn run(
        store: &(impl RoamEligibilityStore + Sync),
        desktop: &impl RoamDesktop,
        id: &str,
        label: &str,
        active: Arc<AtomicBool>,
    ) {
        if let Err(error) = run_steps(store, desktop, id, label, &active).await {
            eprintln!("停止漫遊：{error}");
        }
        finish_task(label, &active);
    }

    async fn run_steps<Desktop: RoamDesktop>(
        store: &(impl RoamEligibilityStore + Sync),
        desktop: &Desktop,
        id: &str,
        label: &str,
        active: &AtomicBool,
    ) -> Result<(), String> {
        let (mut dx, mut dy) = (2, 1);
        let mut stalled = 0_u8;
        while active.load(Ordering::Acquire) {
            let lifecycle = crate::pml::pml2001::api_service::life_window::lifecycle_guard().await;
            if !active.load(Ordering::Acquire) {
                break;
            }
            let window = desktop.window(label).ok_or("找不到寵物生活窗")?;
            let walking = super::idle_sessions::walking(id);
            if desktop_step_allowed(store, id, walking, desktop.state(id)).await? {
                let before = window.position()?;
                let requested = bounded_next_position(
                    before,
                    window.size()?,
                    &window.work_area()?,
                    &mut dx,
                    &mut dy,
                );
                if !active.load(Ordering::Acquire) {
                    break;
                }
                window.move_to(requested)?;
                if no_roaming_space(dx, dy) {
                    break;
                }
                tokio::time::sleep(ROAM_VERIFY_INTERVAL).await;
                if !active.load(Ordering::Acquire) {
                    break;
                }
                let after = window.position()?;
                if unexpected_displacement(requested, after) {
                    break;
                }
                stalled = if after == before { stalled + 1 } else { 0 };
                if stalled >= ROAM_STALL_LIMIT {
                    break;
                }
            }
            drop(lifecycle);
            tokio::time::sleep(ROAM_INTERVAL).await;
        }
        Ok(())
    }

    #[cfg(test)]
    mod roam_policy_refactor_tests {
        use super::roam_enabled_value;
        #[test]
        fn explicit_opt_in_and_fail_closed_inputs_remain_stable() {
            for value in [None, Some(""), Some("false"), Some("TRUE"), Some("0")] {
                assert!(!roam_enabled_value(value));
            }
            for value in [Some("true"), Some("1")] {
                assert!(roam_enabled_value(value));
            }
        }
    }
    #[cfg(test)]
    mod task_tests {
        use super::*;

        #[test]
        fn runtime_cleanup_cancels_only_the_removed_pet() {
            let a = uuid::Uuid::new_v4().to_string();
            let b = uuid::Uuid::new_v4().to_string();
            let la = crate::pwb::pwb2001::api_router::windows::label(&a).unwrap();
            let lb = crate::pwb::pwb2001::api_router::windows::label(&b).unwrap();
            let aa = register_task(&la).unwrap();
            let bb = register_task(&lb).unwrap();
            let runtime = crate::pwb::pwb2001::api_service::runtime::Runtime::default();
            runtime.remove(&a);
            assert!(!aa.load(Ordering::Acquire));
            assert!(bb.load(Ordering::Acquire));
            stop_for_pet(&lb);
            finish_task(&la, &aa);
            finish_task(&lb, &bb);
        }

        #[test]
        fn find_cancels_only_target_pet_roaming() {
            let a = format!("pet-{}", uuid::Uuid::new_v4().simple());
            let b = format!("pet-{}", uuid::Uuid::new_v4().simple());
            let first = register_task(&a).unwrap();
            let other = register_task(&b).unwrap();
            stop_for_pet(&a);
            assert!(!first.load(Ordering::Acquire));
            assert!(other.load(Ordering::Acquire));
            finish_task(&a, &first);
            finish_task(&b, &other);
        }

        #[test]
        fn reopen_cancels_only_previous_task_for_same_label() {
            use std::sync::atomic::Ordering;
            let a = format!("pet-{}", uuid::Uuid::new_v4().simple());
            let b = format!("pet-{}", uuid::Uuid::new_v4().simple());
            let first = register_task(&a).unwrap();
            let other = register_task(&b).unwrap();
            let second = register_task(&a).unwrap();
            assert!(!first.load(Ordering::Acquire));
            assert!(second.load(Ordering::Acquire));
            assert!(other.load(Ordering::Acquire));
            finish_task(&a, &first);
            assert!(roam_tasks().lock().unwrap().contains_key(&a));
            finish_task(&a, &second);
            finish_task(&b, &other);
            assert!(!roam_tasks().lock().unwrap().contains_key(&a));
            assert!(!roam_tasks().lock().unwrap().contains_key(&b));
        }
    }

    fn unexpected_displacement(requested: Position, observed: Position) -> bool {
        let dx = (i64::from(observed.x) - i64::from(requested.x)).abs();
        let dy = (i64::from(observed.y) - i64::from(requested.y)).abs();
        dx > UNEXPECTED_MOVE_TOLERANCE || dy > UNEXPECTED_MOVE_TOLERANCE
    }

    // 計算下一個受限位置
    fn bounded_next_position(
        before: Position,
        window_size: Size,
        work_area: &WorkArea,
        dx: &mut i32,
        dy: &mut i32,
    ) -> Position {
        let min_x = i64::from(work_area.position.x);
        let min_y = i64::from(work_area.position.y);

        let area_width = i64::from(work_area.size.width);
        let area_height = i64::from(work_area.size.height);
        let window_width = i64::from(window_size.width);
        let window_height = i64::from(window_size.height);

        let max_x = min_x + area_width - window_width;
        let max_y = min_y + area_height - window_height;

        let mut next_x = i64::from(before.x) + i64::from(*dx);
        let mut next_y = i64::from(before.y) + i64::from(*dy);

        if max_x <= min_x {
            next_x = min_x;
            *dx = 0;
        } else if next_x < min_x {
            next_x = min_x;
            *dx = dx.saturating_abs();
        } else if next_x > max_x {
            next_x = max_x;
            *dx = -dx.saturating_abs();
        }

        if max_y <= min_y {
            next_y = min_y;
            *dy = 0;
        } else if next_y < min_y {
            next_y = min_y;
            *dy = dy.saturating_abs();
        } else if next_y > max_y {
            next_y = max_y;
            *dy = -dy.saturating_abs();
        }

        Position {
            x: next_x.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
            y: next_y.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn displacement_threshold_axes_and_extremes() {
            let p = |x, y| Position { x, y };
            assert!(!unexpected_displacement(p(-100, -100), p(-68, -132)));
            assert!(unexpected_displacement(p(-100, -100), p(-67, -100)));
            assert!(unexpected_displacement(p(-100, -100), p(-100, -133)));
            assert!(!unexpected_displacement(p(0, 0), p(23, 23)));
            assert!(unexpected_displacement(p(i32::MIN, 0), p(i32::MAX, 0)));
            assert!(unexpected_displacement(p(0, i32::MAX), p(0, i32::MIN)));
        }

        #[test]
        fn large_external_reposition_stops_roam() {
            assert!(unexpected_displacement(
                Position { x: 100, y: 100 },
                Position { x: 400, y: 100 },
            ));
            assert!(!unexpected_displacement(
                Position { x: 100, y: 100 },
                Position { x: 102, y: 99 },
            ));
        }

        fn area(x: i32, y: i32, width: u32, height: u32) -> WorkArea {
            WorkArea {
                position: Position { x, y },
                size: Size { width, height },
            }
        }

        #[test]
        fn moves_inside_work_area() {
            let mut dx = 2;
            let mut dy = 1;
            let next = bounded_next_position(
                Position { x: 100, y: 100 },
                Size {
                    width: 320,
                    height: 360,
                },
                &area(0, 0, 1920, 1080),
                &mut dx,
                &mut dy,
            );
            assert_eq!(next, Position { x: 102, y: 101 });
            assert_eq!((dx, dy), (2, 1));
        }

        #[test]
        fn bounces_at_right_and_bottom_edges() {
            let mut dx = 2;
            let mut dy = 1;
            let next = bounded_next_position(
                Position { x: 1599, y: 719 },
                Size {
                    width: 320,
                    height: 360,
                },
                &area(0, 0, 1920, 1080),
                &mut dx,
                &mut dy,
            );
            assert_eq!(next, Position { x: 1600, y: 720 });
            assert_eq!((dx, dy), (-2, 1));
        }

        #[test]
        fn supports_negative_monitor_origin() {
            let mut dx = -2;
            let mut dy = -1;
            let next = bounded_next_position(
                Position { x: -1600, y: 0 },
                Size {
                    width: 320,
                    height: 360,
                },
                &area(-1920, 0, 1920, 1080),
                &mut dx,
                &mut dy,
            );
            assert_eq!(next, Position { x: -1602, y: 0 });
            assert_eq!((dx, dy), (-2, 1));
        }

        #[test]
        fn oversized_window_is_pinned_without_panicking() {
            let mut dx = 2;
            let mut dy = 1;
            let next = bounded_next_position(
                Position { x: 10, y: 20 },
                Size {
                    width: 1000,
                    height: 900,
                },
                &area(-100, -50, 800, 600),
                &mut dx,
                &mut dy,
            );
            assert_eq!(next, Position { x: -100, y: -50 });
            assert_eq!((dx, dy), (0, 0));
        }

        #[test]
        fn window_label_is_per_pet_not_control_or_fixed_pet() {
            let id = uuid::Uuid::new_v4().to_string();
            let label = crate::pwb::pwb2001::api_router::windows::label(&id).unwrap();
            assert_eq!(
                label,
                format!("pet-{}", uuid::Uuid::parse_str(&id).unwrap().simple())
            );
            assert_ne!(label, "pet");
            assert_ne!(label, "main");
        }

        #[test]
        fn stops_only_when_both_axes_are_blocked() {
            assert!(no_roaming_space(0, 0));
            assert!(!no_roaming_space(0, 1));
            assert!(!no_roaming_space(2, 0));
            assert!(!no_roaming_space(-1, 2));
        }

        #[test]
        fn oversized_window_is_pinned_and_stops() {
            let mut dx = 2;
            let mut dy = 1;
            let next = bounded_next_position(
                Position { x: 20, y: 50 },
                Size {
                    width: 900,
                    height: 1000,
                },
                &area(-100, -50, 800, 600),
                &mut dx,
                &mut dy,
            );
            assert_eq!(next, Position { x: -100, y: -50 });
            assert!(no_roaming_space(dx, dy));
        }

        #[test]
        fn single_axis_can_still_roam() {
            let mut dx = 2;
            let mut dy = 1;
            let next = bounded_next_position(
                Position { x: 10, y: 10 },
                Size {
                    width: 900,
                    height: 100,
                },
                &area(0, 0, 800, 600),
                &mut dx,
                &mut dy,
            );
            assert_eq!(next.x, 0);
            assert_eq!(next.y, 11);
            assert_eq!(dx, 0);
            assert_eq!(dy, 1);
            assert!(!no_roaming_space(dx, dy));
        }
    }
}
