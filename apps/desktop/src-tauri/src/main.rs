#![cfg_attr(windows, windows_subsystem = "windows")]
mod power;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};
use tauri_plugin_autostart::ManagerExt;
use winddesk_core::{Action, RuntimeHandle, ViewState};
use zeroize::Zeroizing;

struct DesktopState {
    runtime: RuntimeHandle,
    system_watch: bool,
    exiting: AtomicBool,
}
#[tauri::command]
fn get_state(state: State<DesktopState>) -> ViewState {
    state.runtime.state()
}
async fn call(state: &DesktopState, action: Action) -> Result<ViewState, String> {
    let handle = state.runtime.clone();
    tauri::async_runtime::spawn_blocking(move || handle.dispatch(action))
        .await
        .map_err(|_| "后台任务已停止。".to_string())?
}
#[tauri::command]
async fn pair_device(
    state: State<'_, DesktopState>,
    api_url: String,
    code: String,
    device_name: String,
) -> Result<ViewState, String> {
    call(
        &state,
        Action::Pair {
            api_url,
            code: Zeroizing::new(code),
            device_name,
        },
    )
    .await
}
#[tauri::command]
async fn set_media_enabled(
    state: State<'_, DesktopState>,
    enabled: bool,
) -> Result<ViewState, String> {
    call(&state, Action::Media(enabled)).await
}
#[tauri::command]
async fn set_sharing(state: State<'_, DesktopState>, enabled: bool) -> Result<ViewState, String> {
    if enabled && !state.system_watch {
        return Err("Windows 锁屏/睡眠事件无法注册，已禁止对外共享以保护隐私。".into());
    }
    call(&state, Action::Sharing(enabled)).await
}
#[tauri::command]
async fn disconnect_device(state: State<'_, DesktopState>) -> Result<ViewState, String> {
    call(&state, Action::Disconnect).await
}
#[tauri::command]
async fn refresh_preview(state: State<'_, DesktopState>) -> Result<ViewState, String> {
    call(&state, Action::Refresh).await
}
#[tauri::command]
async fn set_autostart(
    app: AppHandle,
    state: State<'_, DesktopState>,
    enabled: bool,
) -> Result<ViewState, String> {
    let result = if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    };
    result.map_err(|_| "无法修改开机启动设置。".to_string())?;
    let actual = app
        .autolaunch()
        .is_enabled()
        .map_err(|_| "无法读取开机启动状态。".to_string())?;
    call(&state, Action::Autostart(actual)).await
}
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    if let Some(s) = app.try_state::<DesktopState>() {
        s.runtime.post(Action::Visibility(true));
    }
}
fn quit(app: &AppHandle) {
    let Some(s) = app.try_state::<DesktopState>() else {
        app.exit(0);
        return;
    };
    if s.exiting.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = s.runtime.clone();
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = handle.dispatch(Action::Shutdown);
        app.exit(0);
    });
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--background"])
                .build(),
        )
        .setup(|app| {
            // Credential path is trusted app-specific LocalAppData; never configurable via UI.
            let path = app.path().app_local_data_dir()?.join("connection.dpapi");
            let autostart = app.autolaunch().is_enabled().unwrap_or(false);
            let emitter = app.handle().clone();
            let runtime = RuntimeHandle::start(path, autostart, move |state| {
                let _ = emitter.emit("winddesk-state", state);
            });
            let watch = app
                .get_webview_window("main")
                .and_then(|w| w.hwnd().ok())
                .is_some_and(|hwnd| {
                    power::install(
                        windows::Win32::Foundation::HWND(hwnd.0 as _),
                        runtime.clone(),
                    )
                    .is_ok()
                });
            app.manage(DesktopState {
                runtime,
                system_watch: watch,
                exiting: AtomicBool::new(false),
            });
            let open = MenuItem::with_id(app, "show", "打开 WindDesk", true, None::<&str>)?;
            let pause = MenuItem::with_id(app, "pause", "暂停共享", true, None::<&str>)?;
            let resume = MenuItem::with_id(app, "resume", "恢复共享", true, None::<&str>)?;
            let divider = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &pause, &resume, &divider, &quit_item])?;
            let mut tray = TrayIconBuilder::with_id("winddesk")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .tooltip("WindDesk · 本地媒体状态");
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.on_menu_event(|app, event| match event.id().as_ref() {
                "show" => show(app),
                "pause" => {
                    if let Some(s) = app.try_state::<DesktopState>() {
                        s.runtime.post(Action::Sharing(false));
                    }
                }
                "resume" => {
                    if let Some(s) = app.try_state::<DesktopState>() {
                        if s.system_watch {
                            s.runtime.post(Action::Sharing(true));
                        } else {
                            show(app);
                        }
                    }
                }
                "quit" => quit(app),
                _ => {}
            })
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } = event
                {
                    show(tray.app_handle());
                }
            })
            .build(app)?;
            if std::env::args().any(|arg| arg == "--background") {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
                app.state::<DesktopState>()
                    .runtime
                    .post(Action::Visibility(false));
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                if let Some(state) = window.app_handle().try_state::<DesktopState>() {
                    if !state.exiting.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = window.hide();
                        state.runtime.post(Action::Visibility(false));
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            pair_device,
            set_media_enabled,
            set_sharing,
            disconnect_device,
            set_autostart,
            refresh_preview
        ])
        .build(tauri::generate_context!())
        .expect("WindDesk failed to start")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                    quit(app);
                }
            }
        });
}
