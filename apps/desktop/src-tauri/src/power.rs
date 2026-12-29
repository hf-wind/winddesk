//! Native lock/sleep notifications attached to the main window.
use winddesk_core::{Action, RuntimeHandle};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    PBT_APMRESUMEAUTOMATIC, PBT_APMRESUMESUSPEND, PBT_APMSUSPEND, WM_NCDESTROY, WM_POWERBROADCAST,
    WM_QUERYENDSESSION, WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
};
const ID: usize = 0x57494e44;
pub fn install(hwnd: HWND, runtime: RuntimeHandle) -> windows::core::Result<()> {
    unsafe {
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION)?;
        let data = Box::into_raw(Box::new(runtime));
        if !SetWindowSubclass(hwnd, Some(callback), ID, data as usize).as_bool() {
            drop(Box::from_raw(data));
            let _ = WTSUnRegisterSessionNotification(hwnd);
            return Err(windows::core::Error::new(
                windows::core::HRESULT(0x80004005u32 as i32),
                "Unable to register Windows system event hook",
            ));
        }
    }
    Ok(())
}
unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    if data != 0 {
        let runtime = unsafe { &*(data as *const RuntimeHandle) };
        if (msg == WM_WTSSESSION_CHANGE && w.0 == WTS_SESSION_LOCK as usize)
            || (msg == WM_POWERBROADCAST && w.0 == PBT_APMSUSPEND as usize)
            || msg == WM_QUERYENDSESSION
        {
            runtime.post(Action::Suspend);
        }
        if (msg == WM_WTSSESSION_CHANGE && w.0 == WTS_SESSION_UNLOCK as usize)
            || (msg == WM_POWERBROADCAST
                && (w.0 == PBT_APMRESUMEAUTOMATIC as usize || w.0 == PBT_APMRESUMESUSPEND as usize))
        {
            runtime.post(Action::ResumeSystem);
        }
        if msg == WM_NCDESTROY {
            unsafe {
                let _ = RemoveWindowSubclass(hwnd, Some(callback), id);
                let _ = WTSUnRegisterSessionNotification(hwnd);
                drop(Box::from_raw(data as *mut RuntimeHandle));
            }
        }
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}
