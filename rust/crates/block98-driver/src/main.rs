use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use block98_hid::{
    acquire_driver_lock, check_permissions, enumerate_devices_lite, frontmost_bundle_id,
    frontmost_psn_u64, trim_malloc_memory, with_autorelease_pool, Block98ConnectOptions,
    Block98DeviceInfo, Block98Session, DaemonRunLoopSupport, HidInputMonitor,
    LiveHidMonitorState, TransportKind,
};

#[cfg(target_os = "macos")]
mod sig {
    use std::sync::atomic::{AtomicBool, Ordering};

    static STOP_FLAG: AtomicBool = AtomicBool::new(false);

    extern "C" fn handle_sig(_sig: i32) {
        STOP_FLAG.store(true, Ordering::Release);
    }

    extern "C" {
        fn signal(sig: i32, handler: extern "C" fn(i32)) -> usize;
    }

    pub fn install() {
        unsafe {
            signal(15, handle_sig); // SIGTERM
            signal(2, handle_sig);  // SIGINT
        }
    }

    pub fn requested() -> bool {
        STOP_FLAG.load(Ordering::Acquire)
    }
}

fn preferred_device(found: &[Block98DeviceInfo]) -> Option<&Block98DeviceInfo> {
    found
        .iter()
        .find(|d| d.transport == TransportKind::UsbWired)
        .or_else(|| found.iter().find(|d| d.transport == TransportKind::Wireless24G))
        .or_else(|| found.iter().find(|d| d.transport == TransportKind::BluetoothLe))
        .or_else(|| found.first())
}

fn connect_preferred(opts: Block98ConnectOptions) -> Option<Block98Session> {
    let found = enumerate_devices_lite();
    let target = preferred_device(&found)?;
    let mut sess = Block98Session::connect_with_options(
        Some(&target.id),
        opts.manage_driver,
        opts.record_samples,
    )
    .ok()?;
    if sess.config.auto_switch_by_app {
        if let Some(bid) = frontmost_bundle_id() {
            let _ = sess.notify_frontmost_bundle(&bid);
        }
    }
    block98_hid::trim_malloc_memory();
    Some(sess)
}

fn main() {
    let Some(_lock_guard) = acquire_driver_lock() else {
        return;
    };

    #[cfg(target_os = "macos")]
    sig::install();

    let reload_flag = Arc::new(AtomicBool::new(false));
    let wake_flag = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::new(AtomicBool::new(false));

    #[cfg(target_os = "macos")]
    let _rl_support = DaemonRunLoopSupport::install(
        Arc::clone(&reload_flag),
        Arc::clone(&wake_flag),
        Arc::clone(&stop_flag),
    );

    let daemon_opts = Block98ConnectOptions {
        manage_driver: true,
        record_samples: false,
    };

    let mut session = with_autorelease_pool(|| connect_preferred(daemon_opts));
    #[cfg(target_os = "macos")]
    let main_rl_raw = DaemonRunLoopSupport::current_run_loop_raw();
    #[cfg(not(target_os = "macos"))]
    let main_rl_raw = 0usize;

    if let Some(ref sess) = session {
        sess.set_notify_run_loop(main_rl_raw);
    }
    let mut standby_monitor: Option<HidInputMonitor> = if session.is_none() {
        let st = LiveHidMonitorState::new_with_recording(false);
        st.set_notify_run_loop(main_rl_raw);
        Some(HidInputMonitor::start(None, st))
    } else {
        None
    };

    trim_malloc_memory();
    let mut last_psn: Option<u64> = None;
    let mut last_perms = check_permissions();
    let mut last_hid_gen = session.as_ref().map(|s| s.hid_device_generation()).unwrap_or(0);
    let mut tick: u32 = 0;

    while !stop_flag.load(Ordering::Acquire) {
        #[cfg(target_os = "macos")]
        {
            if sig::requested() {
                break;
            }
            DaemonRunLoopSupport::run_loop_wait(0.4);
            if sig::requested() || stop_flag.load(Ordering::Acquire) {
                break;
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            thread::sleep(Duration::from_millis(400));
        }

        tick = tick.wrapping_add(1);

        if reload_flag.swap(false, Ordering::AcqRel) {
            with_autorelease_pool(|| {
                if let Some(ref mut sess) = session {
                    let _ = sess.reload_from_disk();
                } else {
                    standby_monitor = None;
                    session = connect_preferred(daemon_opts);
                    if let Some(ref sess) = session {
                        sess.set_notify_run_loop(main_rl_raw);
                    } else {
                        let st = LiveHidMonitorState::new_with_recording(false);
                        st.set_notify_run_loop(main_rl_raw);
                        standby_monitor = Some(HidInputMonitor::start(None, st));
                    }
                }
            });
            last_hid_gen = session.as_ref().map(|s| s.hid_device_generation()).unwrap_or(0);
            last_psn = None;
            trim_malloc_memory();
        }

        if wake_flag.swap(false, Ordering::AcqRel) {
            thread::sleep(Duration::from_millis(350));
            with_autorelease_pool(|| {
                let found = enumerate_devices_lite();
                if let Some(ref mut sess) = session {
                    if !found.iter().any(|d| d.id == sess.device.id) {
                        session = None;
                    } else {
                        sess.restart_hid_monitor();
                        sess.set_notify_run_loop(main_rl_raw);
                        sess.sync_health(true);
                    }
                }
                if session.is_none() {
                    standby_monitor = None;
                    session = connect_preferred(daemon_opts);
                    if let Some(ref sess) = session {
                        sess.set_notify_run_loop(main_rl_raw);
                    } else {
                        let st = LiveHidMonitorState::new_with_recording(false);
                        st.set_notify_run_loop(main_rl_raw);
                        standby_monitor = Some(HidInputMonitor::start(None, st));
                    }
                }
            });
            last_hid_gen = session.as_ref().map(|s| s.hid_device_generation()).unwrap_or(0);
            trim_malloc_memory();
        }

        // Fast zero-allocation frontmost PSN check every ~400ms
        if let Some(ref mut sess) = session {
            if sess.config.auto_switch_by_app {
                if let Some(psn) = frontmost_psn_u64() {
                    if Some(psn) != last_psn {
                        last_psn = Some(psn);
                        with_autorelease_pool(|| {
                            if let Some(bid) = frontmost_bundle_id() {
                                let _ = sess.notify_frontmost_bundle(&bid);
                            }
                        });
                        trim_malloc_memory();
                    }
                }
            }
        }

        let standby_detected = standby_monitor
            .as_ref()
            .is_some_and(|m| m.state.running.load(Ordering::Relaxed));
        let cur_hid_gen = session.as_ref().map(|s| s.hid_device_generation()).unwrap_or(0);
        let hid_changed = cur_hid_gen != last_hid_gen;
        if hid_changed {
            last_hid_gen = cur_hid_gen;
        }
        let lost_hid = session.as_ref().is_some_and(|s| !s.hid_monitor_running());

        if standby_detected || hid_changed || (lost_hid && tick % 5 == 0) || tick % 25 == 0 {
            let mut touched_iokit = false;
            with_autorelease_pool(|| {
                let cur_perms = check_permissions();
                let im_newly_granted =
                    cur_perms.input_monitoring_granted && !last_perms.input_monitoring_granted;
                let ax_newly_granted =
                    cur_perms.accessibility_granted && !last_perms.accessibility_granted;
                last_perms = cur_perms;

                touched_iokit = true;
                let found = enumerate_devices_lite();
                if let Some(ref cur) = session {
                    if !found.iter().any(|d| d.id == cur.device.id)
                        || (cur.device.transport == TransportKind::BluetoothLe
                            && found.iter().any(|d| d.transport == TransportKind::UsbWired))
                    {
                        session = None;
                    }
                }
                if session.is_none() && !found.is_empty() {
                    standby_monitor = None;
                    session = connect_preferred(daemon_opts);
                    if let Some(ref sess) = session {
                        sess.set_notify_run_loop(main_rl_raw);
                    }
                } else if let Some(ref mut sess) = session {
                    if im_newly_granted {
                        sess.restart_hid_monitor();
                        sess.set_notify_run_loop(main_rl_raw);
                    }
                    sess.sync_health(ax_newly_granted || hid_changed);
                }

                if session.is_none() && standby_monitor.is_none() {
                    let st = LiveHidMonitorState::new_with_recording(false);
                    st.set_notify_run_loop(main_rl_raw);
                    standby_monitor = Some(HidInputMonitor::start(None, st));
                }
            });
            last_hid_gen = session.as_ref().map(|s| s.hid_device_generation()).unwrap_or(0);
            if touched_iokit {
                trim_malloc_memory();
            }
        }
    }
}
