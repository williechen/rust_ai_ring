use crate::pwb::pwb2001::api_service::position::centered_position;
use tauri::{PhysicalPosition, PhysicalRect, PhysicalSize};

/// 原生視窗轉接器；找回既有生活窗，不重建 WebView 或寵物狀態。
pub(crate) trait RecoveryWindow {
    fn primary_work_area(&self) -> Result<Option<PhysicalRect<i32, u32>>, String>;
    fn outer_size(&self) -> Result<PhysicalSize<u32>, String>;
    fn set_position(&self, position: PhysicalPosition<i32>) -> Result<(), String>;
    fn unminimize(&self) -> Result<(), String>;
    fn show(&self) -> Result<(), String>;
    fn focus(&self) -> Result<(), String>;
}

pub(crate) fn recover(window: &impl RecoveryWindow) -> Result<(), String> {
    // Wayland 可能沒有 primary monitor；位置由 compositor 管理，仍須送出還原與呈現要求。
    if let Some(area) = window.primary_work_area()? {
        window.set_position(centered_position(&area, window.outer_size()?))?;
    }
    window.unminimize()?;
    window.show()?;
    window.focus()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Window {
        area: Option<PhysicalRect<i32, u32>>,
        calls: RefCell<Vec<&'static str>>,
        position: RefCell<Option<PhysicalPosition<i32>>>,
        fail: Option<&'static str>,
    }

    impl Window {
        fn step(&self, name: &'static str) -> Result<(), String> {
            self.calls.borrow_mut().push(name);
            if self.fail == Some(name) {
                Err(format!("{name} failed"))
            } else {
                Ok(())
            }
        }
    }

    impl RecoveryWindow for Window {
        fn primary_work_area(&self) -> Result<Option<PhysicalRect<i32, u32>>, String> {
            self.step("monitor")?;
            Ok(self.area.clone())
        }
        fn outer_size(&self) -> Result<PhysicalSize<u32>, String> {
            self.step("size")?;
            Ok(PhysicalSize::new(200, 200))
        }
        fn set_position(&self, position: PhysicalPosition<i32>) -> Result<(), String> {
            self.step("position")?;
            *self.position.borrow_mut() = Some(position);
            Ok(())
        }
        fn unminimize(&self) -> Result<(), String> {
            self.step("unminimize")
        }
        fn show(&self) -> Result<(), String> {
            self.step("show")
        }
        fn focus(&self) -> Result<(), String> {
            self.step("focus")
        }
    }

    #[test]
    fn no_primary_monitor_still_restores_and_focuses_without_geometry_calls() {
        let window = Window::default();
        recover(&window).unwrap();
        assert_eq!(
            *window.calls.borrow(),
            ["monitor", "unminimize", "show", "focus"]
        );
        assert_eq!(*window.position.borrow(), None);
    }

    #[test]
    fn known_work_area_keeps_centering_at_negative_screen_origin() {
        let window = Window {
            area: Some(PhysicalRect {
                position: PhysicalPosition::new(-1920, -100),
                size: PhysicalSize::new(1920, 1080),
            }),
            ..Window::default()
        };
        recover(&window).unwrap();
        assert_eq!(
            *window.calls.borrow(),
            ["monitor", "size", "position", "unminimize", "show", "focus"]
        );
        assert_eq!(
            *window.position.borrow(),
            Some(PhysicalPosition::new(-1060, 340))
        );
    }

    #[test]
    fn native_errors_are_not_reported_as_success_or_followed_by_focus() {
        for (fail, expected) in [
            ("monitor", vec!["monitor"]),
            ("unminimize", vec!["monitor", "unminimize"]),
            ("show", vec!["monitor", "unminimize", "show"]),
            ("focus", vec!["monitor", "unminimize", "show", "focus"]),
        ] {
            let window = Window {
                fail: Some(fail),
                ..Window::default()
            };
            assert_eq!(recover(&window), Err(format!("{fail} failed")));
            assert_eq!(*window.calls.borrow(), expected);
        }
    }
}
