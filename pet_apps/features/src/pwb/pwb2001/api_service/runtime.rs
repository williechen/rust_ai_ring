//! 管理同一寵物每次開窗的身分、狀態與恢復權限。

use crate::common::domain::{PetCommand, PetMachine, PetSnapshot};
use crate::pml::pml2001::api_service::implementation::{idle_sessions, roam};
use std::{collections::HashMap, sync::Mutex};
use uuid::Uuid;

pub(crate) struct RuntimeWindow {
    instance: Uuid,
    machine: PetMachine,
    failed: bool,
}

impl RuntimeWindow {
    pub(crate) fn new(instance: Uuid) -> Self {
        Self {
            instance,
            machine: PetMachine::default(),
            failed: false,
        }
    }
}

#[derive(Default)]
pub(crate) struct Runtime {
    pub(crate) machines: Mutex<HashMap<String, RuntimeWindow>>,
}

impl Runtime {
    pub(crate) fn snapshot(&self, id: &str) -> Result<PetSnapshot, String> {
        self.machines
            .lock()
            .map_err(|_| "寵物狀態無法使用")?
            .get(id)
            .map(|window| window.machine.snapshot())
            .ok_or_else(|| "寵物尚未出籠".into())
    }

    pub(crate) fn dispatch(&self, id: &str, command: PetCommand) -> Result<PetSnapshot, String> {
        let mut pets = self.machines.lock().map_err(|_| "寵物狀態無法使用")?;
        let pet = pets.get_mut(id).ok_or("寵物尚未出籠")?;
        pet.machine.dispatch(command).map_err(|e| e.to_string())?;
        Ok(pet.machine.snapshot())
    }

    pub(crate) fn instance(&self, id: &str) -> Option<Uuid> {
        self.machines
            .lock()
            .ok()?
            .get(id)
            .map(|window| window.instance)
    }

    /// 記下目前視窗的失敗狀態，拒絕已關閉或已被換代的生活窗。
    pub(crate) fn report_failure(&self, id: &str, instance: Uuid) -> Result<(), String> {
        let mut pets = self.machines.lock().map_err(|_| "寵物狀態無法使用")?;
        let window = pets
            .get_mut(id)
            .filter(|window| window.instance == instance)
            .ok_or("生活窗已關閉或已重新開啟")?;
        window.failed = true;
        Ok(())
    }

    /// 驗證這張失敗提示仍指向目前的生活窗。
    pub(crate) fn require_recovery(&self, id: &str, instance: Uuid) -> Result<(), String> {
        let pets = self.machines.lock().map_err(|_| "寵物狀態無法使用")?;
        if pets
            .get(id)
            .is_some_and(|window| window.instance == instance && window.failed)
        {
            return Ok(());
        }
        Err("生活窗已關閉或已重新開啟".into())
    }

    /// 清除已確認可移除的寵物，包含脫離 Runtime 記錄的舊任務。
    pub(crate) fn remove(&self, id: &str) {
        Self::stop_tasks(id);
        if let Ok(mut pets) = self.machines.lock() {
            pets.remove(id);
        }
    }

    fn stop_tasks(id: &str) {
        idle_sessions::remove(id);
        if let Ok(id) = Uuid::parse_str(id) {
            roam::stop_for_pet(&format!("pet-{}", id.simple()));
        }
    }

    /// 只移除符合開窗識別的狀態。延遲抵達的舊銷毀事件不影響後續視窗。
    pub(crate) fn remove_instance(&self, id: &str, instance: Uuid) -> bool {
        let Ok(mut pets) = self.machines.lock() else {
            return false;
        };
        if !pets
            .get(id)
            .is_some_and(|window| window.instance == instance)
        {
            return false;
        }
        pets.remove(id);
        Self::stop_tasks(id);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pwb2001_unit_001_stale_recovery_and_destroy_leave_reopened_window_intact() {
        let runtime = Runtime::default();
        let id = Uuid::new_v4().to_string();
        let old = Uuid::new_v4();
        let new = Uuid::new_v4();
        let insert = |instance| {
            runtime
                .machines
                .lock()
                .unwrap()
                .insert(id.clone(), RuntimeWindow::new(instance))
        };
        insert(old);
        assert!(runtime.require_recovery(&id, old).is_err());
        runtime.report_failure(&id, old).unwrap();
        runtime.require_recovery(&id, old).unwrap();
        assert!(runtime.remove_instance(&id, old));
        insert(new);
        assert!(!runtime.remove_instance(&id, old));
        assert!(runtime.report_failure(&id, old).is_err());
        assert!(runtime.require_recovery(&id, old).is_err());
        assert_eq!(runtime.instance(&id), Some(new));
    }
}
