//! 避免 WebKitGTK 的即時執行緒超過 CPU 上限而令整個程序被核心終止。
//!
//! WebKitGTK 透過 RealtimeKit 提升執行緒優先權，預設在連續使用 CPU 160ms 時
//! 收到警告（SIGXCPU）、200ms 時被 SIGKILL 終止。它有兩個缺口：
//! - 收到警告後由主執行緒降級；主執行緒忙於建立視窗時，40ms 內可能輪不到處理。
//! - 核心每次警告都把整個程序的警告門檻延後 1 秒，其後的執行緒不再收到警告。
//!
//! 因此提早警告、由超時的執行緒自行降級，並在每次警告後重設門檻。網頁子程序
//! 繼承提早的警告門檻，但降級仍由 WebKitGTK 自己處理。

use std::io;
use std::time::Duration;

/// RealtimeKit 接受的預設上限（微秒）；高於此值時 WebKitGTK 會改寫兩個門檻。
const CPU_LIMIT: libc::rlim_t = 200_000;
/// 警告門檻（微秒），保留足夠時間在上限前降級。
const CPU_WARNING: libc::rlim_t = 50_000;

/// 收到警告的執行緒立即把自己降回一般排程，並重設被核心延後的警告門檻。
extern "C" fn demote_current_thread(_: libc::c_int) {
    // SAFETY: 只讀寫目前執行緒的 errno、排程與程序的 CPU 門檻；均為單一系統呼叫，
    // 不配置記憶體也不取得鎖，可在訊號處理中使用。
    unsafe {
        let errno = libc::__errno_location();
        let saved = *errno;
        let param: libc::sched_param = std::mem::zeroed();
        // 已設定的 SCHED_RESET_ON_FORK 不能由一般權限清除，必須保留。
        libc::sched_setscheduler(0, libc::SCHED_OTHER | libc::SCHED_RESET_ON_FORK, &param);
        set_cpu_warning();
        *errno = saved;
    }
}

/// 設定警告門檻；不提高既有上限。回傳系統呼叫結果。
fn set_cpu_warning() -> libc::c_int {
    // SAFETY: limit 完整初始化，只變更目前程序的 RLIMIT_RTTIME。
    unsafe {
        let mut limit: libc::rlimit = std::mem::zeroed();
        let result = libc::getrlimit(libc::RLIMIT_RTTIME, &mut limit);
        if result != 0 {
            return result;
        }
        limit.rlim_max = limit.rlim_max.min(CPU_LIMIT);
        limit.rlim_cur = CPU_WARNING.min(limit.rlim_max);
        libc::setrlimit(libc::RLIMIT_RTTIME, &limit)
    }
}

/// 以獨立執行緒等待 WebKitGTK 裝好處理函式後接手，不受主執行緒忙碌影響。
///
/// WebKitGTK 在首次提升優先權之前安裝處理函式，且只安裝一次；太早接手會被它覆蓋。
pub(super) fn guard_cpu_limit() {
    const INTERVAL: Duration = Duration::from_millis(5);
    const ATTEMPTS: usize = 6_000;
    // 一般執行緒不受此限制，子程序則繼承門檻；須在建立網頁視窗之前設定。
    if let Err(error) = check(set_cpu_warning()) {
        eprintln!("設定即時執行緒警告門檻失敗：{error}");
    }
    std::thread::spawn(|| {
        for _ in 0..ATTEMPTS {
            match is_handler_installed() {
                Ok(false) => std::thread::sleep(INTERVAL),
                Ok(true) => {
                    if let Err(error) = demote_on_cpu_limit() {
                        eprintln!("設定即時執行緒降級失敗：{error}");
                    }
                    return;
                }
                Err(error) => {
                    eprintln!("讀取即時執行緒處理函式失敗：{error}");
                    return;
                }
            }
        }
        eprintln!("WebKitGTK 未安裝即時執行緒處理函式，未啟用降級保護");
    });
}

fn is_handler_installed() -> io::Result<bool> {
    // SAFETY: 不變更處理函式，只讀回目前設定。
    unsafe {
        let mut current: libc::sigaction = std::mem::zeroed();
        check(libc::sigaction(
            libc::SIGXCPU,
            std::ptr::null(),
            &mut current,
        ))?;
        Ok(current.sa_sigaction != libc::SIG_DFL)
    }
}

fn demote_on_cpu_limit() -> io::Result<()> {
    // SAFETY: action 完整初始化，處理函式在程序存續期間均有效。
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = demote_current_thread as *const () as usize;
        action.sa_flags = libc::SA_RESTART;
        libc::sigemptyset(&mut action.sa_mask);
        check(libc::sigaction(
            libc::SIGXCPU,
            &action,
            std::ptr::null_mut(),
        ))
    }
}

fn check(result: libc::c_int) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy() -> libc::c_int {
        // SAFETY: 僅查詢目前執行緒的排程。
        unsafe { libc::sched_getscheduler(0) & !libc::SCHED_RESET_ON_FORK }
    }

    /// 一般權限無法取得即時排程，改以 SCHED_BATCH 代表尚未降級的執行緒。
    fn use_batch_policy() {
        // SAFETY: param 完整初始化，只變更目前執行緒。
        let result = unsafe {
            let param: libc::sched_param = std::mem::zeroed();
            libc::sched_setscheduler(0, libc::SCHED_BATCH, &param)
        };
        assert_eq!(result, 0);
        assert_eq!(policy(), libc::SCHED_BATCH);
    }

    fn cpu_warning() -> libc::rlim_t {
        // SAFETY: limit 完整初始化，僅查詢目前設定。
        unsafe {
            let mut limit: libc::rlimit = std::mem::zeroed();
            assert_eq!(libc::getrlimit(libc::RLIMIT_RTTIME, &mut limit), 0);
            limit.rlim_cur
        }
    }

    /// 模擬核心在送出警告時延後門檻。
    fn postpone_cpu_warning() {
        let limit = libc::rlimit {
            rlim_cur: CPU_LIMIT,
            rlim_max: CPU_LIMIT,
        };
        // SAFETY: limit 完整初始化；一般排程的測試執行緒不受此限制。
        assert_eq!(unsafe { libc::setrlimit(libc::RLIMIT_RTTIME, &limit) }, 0);
    }

    #[test]
    fn pwb2001_unit_002_cpu_limit_warning_demotes_warned_thread_and_rearms() {
        check(set_cpu_warning()).unwrap();
        assert_eq!(cpu_warning(), CPU_WARNING);
        postpone_cpu_warning();
        demote_on_cpu_limit().unwrap();
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (ready, started) = std::sync::mpsc::channel();
        let other = std::thread::spawn(move || {
            use_batch_policy();
            ready.send(()).unwrap();
            wait.recv().unwrap();
            policy()
        });
        started.recv().unwrap();
        let warned = std::thread::spawn(|| {
            use_batch_policy();
            // SAFETY: 對目前執行緒送出已安裝處理函式的訊號。
            assert_eq!(unsafe { libc::raise(libc::SIGXCPU) }, 0);
            policy()
        })
        .join()
        .unwrap();
        release.send(()).unwrap();
        assert_eq!(warned, libc::SCHED_OTHER);
        assert_eq!(cpu_warning(), CPU_WARNING);
        assert_eq!(other.join().unwrap(), libc::SCHED_BATCH);
    }
}
