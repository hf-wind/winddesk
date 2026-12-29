//! Serialized local runtime. UI commands never receive device tokens or raw source data.
use chrono::Utc;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, RwLock,
    },
    thread,
    time::{Duration, Instant, SystemTime},
};
use uuid::Uuid;
use winddesk_platform_store::Store;
use winddesk_plugin_api::{sanitize_media, Consent, MediaObservation, PublicSnapshot};
use winddesk_sink_yohaku::{
    encode_clear, encode_presence,
    transport::{ApiClient, ApiError, PairRecord},
    ClearReason, Negotiated, RequestContext,
};
use winddesk_source_windows::windows_source::MediaSource;
use zeroize::Zeroizing;

#[derive(Clone, Debug, Serialize, Default, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    kind: String,
    playing: bool,
    position_ms: Option<u64>,
    duration_ms: Option<u64>,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ViewState {
    pub connected: bool,
    pub storage_fault: bool,
    pub api_url: Option<String>,
    pub device_name: Option<String>,
    pub media_enabled: bool,
    pub sharing: bool,
    pub autostart: bool,
    pub status: String,
    pub error: Option<String>,
    pub preview: Option<Preview>,
    pub revision: u64,
}
impl Default for ViewState {
    fn default() -> Self {
        Self {
            connected: false,
            storage_fault: false,
            api_url: None,
            device_name: None,
            media_enabled: false,
            sharing: false,
            autostart: false,
            status: "尚未连接".into(),
            error: None,
            preview: None,
            revision: 0,
        }
    }
}
pub enum Action {
    Pair {
        api_url: String,
        code: Zeroizing<String>,
        device_name: String,
    },
    Media(bool),
    Sharing(bool),
    Disconnect,
    Refresh,
    Visibility(bool),
    Autostart(bool),
    Suspend,
    ResumeSystem,
    Shutdown,
}
struct Message {
    action: Action,
    intent: u64,
    reply: Option<mpsc::SyncSender<Result<ViewState, String>>>,
}
#[derive(Clone)]
pub struct RuntimeHandle {
    tx: mpsc::Sender<Message>,
    state: Arc<RwLock<ViewState>>,
    intent: Arc<AtomicU64>,
    gate: Arc<AtomicBool>,
}
impl RuntimeHandle {
    pub fn start(
        path: PathBuf,
        autostart: bool,
        notify: impl Fn(ViewState) + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let state = Arc::new(RwLock::new(ViewState {
            autostart,
            ..ViewState::default()
        }));
        let intent = Arc::new(AtomicU64::new(0));
        let gate = Arc::new(AtomicBool::new(false));
        let handle = Self {
            tx,
            state: state.clone(),
            intent: intent.clone(),
            gate: gate.clone(),
        };
        thread::Builder::new()
            .name("winddesk-presence".into())
            .spawn(move || Actor::new(path, state, intent, gate, Box::new(notify)).run(rx))
            .expect("presence worker");
        handle
    }
    pub fn state(&self) -> ViewState {
        self.state.read().map(|s| s.clone()).unwrap_or_default()
    }
    fn message(
        &self,
        action: Action,
        reply: Option<mpsc::SyncSender<Result<ViewState, String>>>,
    ) -> Result<(), String> {
        let changes = matches!(
            action,
            Action::Sharing(_)
                | Action::Media(false)
                | Action::Disconnect
                | Action::Suspend
                | Action::Shutdown
        );
        let intent = if changes {
            self.gate.store(false, Ordering::SeqCst);
            self.intent.fetch_add(1, Ordering::SeqCst) + 1
        } else {
            self.intent.load(Ordering::SeqCst)
        };
        self.tx
            .send(Message {
                action,
                intent,
                reply,
            })
            .map_err(|_| "后台任务已停止。".into())
    }
    pub fn dispatch(&self, action: Action) -> Result<ViewState, String> {
        let (tx, rx) = mpsc::sync_channel(1);
        self.message(action, Some(tx))?;
        rx.recv_timeout(Duration::from_secs(20))
            .map_err(|_| "后台任务响应超时，请查看当前状态。".to_string())?
    }
    pub fn post(&self, action: Action) {
        let _ = self.message(action, None);
    }
}

#[derive(Clone, PartialEq, Eq)]
struct TrackKey(Option<String>, Option<String>, Option<String>, String);
#[derive(Clone, PartialEq)]
struct StatusKey(TrackKey, bool, f64);
#[derive(Default)]
struct NativeSource {
    source: Option<MediaSource>,
    dirty: Arc<AtomicBool>,
    #[cfg(test)]
    fixture: Option<Option<MediaObservation>>,
}
impl NativeSource {
    fn stop(&mut self) {
        self.source = None;
        self.dirty.store(false, Ordering::Release);
    }
    fn capture(&mut self) -> Result<Option<MediaObservation>, String> {
        #[cfg(test)]
        if let Some(fixture) = &self.fixture {
            return Ok(fixture.clone());
        }
        let consent = Consent { media: true };
        if self.source.is_none() {
            let mut src = MediaSource::new(consent)
                .map_err(|_| "Windows 媒体接口暂不可用。".to_string())?
                .ok_or_else(|| "媒体权限未开启。".to_string())?;
            src.watch_changes(self.dirty.clone())
                .map_err(|_| "媒体事件订阅失败。".to_string())?;
            self.source = Some(src);
        }
        self.dirty.store(false, Ordering::Release);
        let source = self
            .source
            .as_mut()
            .ok_or_else(|| "媒体接口未初始化。".to_string())?;
        source
            .refresh_watch()
            .map_err(|_| "媒体会话更新失败。".to_string())?;
        source
            .capture_current(consent)
            .map_err(|_| "媒体信息读取失败。".to_string())
    }
}

struct Actor {
    store: Store,
    store_path: PathBuf,
    store_fault: bool,
    state: Arc<RwLock<ViewState>>,
    intent: Arc<AtomicU64>,
    gate: Arc<AtomicBool>,
    notify: Box<dyn Fn(ViewState) + Send>,
    record: Option<PairRecord>,
    api: Option<ApiClient>,
    caps: Option<Negotiated>,
    source: NativeSource,
    snapshot: PublicSnapshot,
    track: Option<TrackKey>,
    session: Option<Uuid>,
    last_sent: Option<StatusKey>,
    active_intent: u64,
    visible: bool,
    suspended: bool,
    had_presence: bool,
    next_heartbeat: Instant,
    next_preview: Instant,
    next_send: Instant,
    retry: Duration,
    last_wall: SystemTime,
}
impl Actor {
    fn new(
        path: PathBuf,
        state: Arc<RwLock<ViewState>>,
        intent: Arc<AtomicU64>,
        gate: Arc<AtomicBool>,
        notify: Box<dyn Fn(ViewState) + Send>,
    ) -> Self {
        let now = Instant::now();
        let mut a = Self {
            store: Store::new(path.clone()),
            store_path: path,
            store_fault: false,
            state,
            intent,
            gate,
            notify,
            record: None,
            api: None,
            caps: None,
            source: NativeSource::default(),
            snapshot: PublicSnapshot::default(),
            track: None,
            session: None,
            last_sent: None,
            active_intent: 0,
            visible: true,
            suspended: false,
            had_presence: false,
            next_heartbeat: now,
            next_preview: now,
            next_send: now,
            retry: Duration::from_secs(2),
            last_wall: SystemTime::now(),
        };
        match a.store.load::<PairRecord>() {
            Ok(Some(r)) if r.valid() => {
                let api = ApiClient::new(&r.api_url);
                if let Ok(api) = api {
                    a.api = Some(api);
                    a.record = Some(r);
                    a.set_connection_view();
                }
            }
            Ok(Some(_)) | Err(_) => {
                a.store_fault = true;
                a.update(|s| {
                    s.storage_fault = true;
                    s.status = "凭据不可用".into();
                    s.error = Some("安全凭据无法读取，请先解除本地连接再重新配对。".into());
                });
            }
            Ok(None) => {}
        }
        a
    }
    fn read(&self) -> ViewState {
        self.state.read().expect("state").clone()
    }
    fn update(&self, f: impl FnOnce(&mut ViewState)) {
        let mut current = self.state.write().expect("state");
        let before = current.clone();
        f(&mut current);
        if *current != before {
            current.revision = current.revision.saturating_add(1);
            let state = current.clone();
            drop(current);
            (self.notify)(state);
        }
    }
    fn set_connection_view(&self) {
        let r = self.record.as_ref();
        self.update(|s| {
            s.connected = r.is_some();
            s.storage_fault = self.store_fault;
            s.api_url = r.map(|r| r.api_url.clone());
            s.device_name = r.map(|r| r.device_name.clone());
            s.sharing = false;
            s.status = if r.is_some() {
                "已配对 · 共享关闭"
            } else {
                "尚未连接"
            }
            .into();
            s.error = None;
        });
    }
    fn is_active(&self) -> bool {
        self.gate.load(Ordering::SeqCst)
            && self.active_intent == self.intent.load(Ordering::SeqCst)
            && self.read().sharing
    }
    fn capture(&mut self) {
        let s = self.read();
        if self.suspended || !s.media_enabled || (!self.visible && !s.sharing) {
            self.source.stop();
            self.snapshot = PublicSnapshot::default();
            self.update(|v| v.preview = None);
            return;
        }
        match self.source.capture() {
            Ok(raw) => {
                self.snapshot = sanitize_media(raw, Consent { media: true });
                let key = self.snapshot.media().map(|m| {
                    TrackKey(
                        m.title().map(str::to_owned),
                        m.artist().map(str::to_owned),
                        m.album().map(str::to_owned),
                        m.kind().as_str().into(),
                    )
                });
                if self.track != key {
                    self.track = key.clone();
                    self.session = key.as_ref().map(|_| Uuid::new_v4());
                }
                let preview = self.snapshot.media().map(|m| Preview {
                    title: m.title().map(str::to_owned),
                    artist: m.artist().map(str::to_owned),
                    album: m.album().map(str::to_owned),
                    kind: m.kind().as_str().into(),
                    playing: m.playing(),
                    position_ms: m.position_ms(),
                    duration_ms: m.duration_ms(),
                });
                self.update(|v| v.preview = preview);
            }
            Err(error) => {
                self.source.stop();
                self.snapshot = PublicSnapshot::default();
                self.track = None;
                self.session = None;
                self.update(|v| {
                    v.preview = None;
                    v.error = Some(error);
                });
            }
        }
        self.next_preview = Instant::now() + Duration::from_secs(5);
    }
    fn reserve(&mut self) -> Result<RequestContext, String> {
        let r = self.record.as_mut().ok_or("设备尚未配对。")?;
        if r.next_sequence >= 9_007_199_254_740_991 {
            return Err("设备序号已耗尽，请重新配对。".into());
        }
        let context = RequestContext {
            request_id: Uuid::new_v4(),
            device_id: r.device_id,
            sequence: r.next_sequence,
            observed_at: Utc::now(),
        };
        r.next_sequence += 1;
        self.store
            .save(r)
            .map_err(|_| "安全凭据写入失败，未发送任何新状态。".to_string())?;
        Ok(context)
    }
    fn send(&mut self, clear: Option<ClearReason>) -> Result<(), ApiError> {
        if clear.is_none() && !self.is_active() {
            return Ok(());
        }
        let caps = self.caps.clone().ok_or(ApiError::Unavailable)?;
        let context = self.reserve().map_err(|_| ApiError::InvalidResponse)?;
        let body = match clear {
            Some(reason) => encode_clear(&context, &caps, reason),
            None => {
                let ttl = caps
                    .lease_min
                    .max(caps.heartbeat_seconds.saturating_mul(2))
                    .min(caps.lease_max);
                encode_presence(&context, &caps, ttl, &self.snapshot, self.session)
            }
        }
        .map_err(|_| ApiError::InvalidResponse)?;
        let client = self.api.as_ref().ok_or(ApiError::Unavailable)?;
        let record = self.record.as_ref().ok_or(ApiError::Unavailable)?;
        if clear.is_none() && !self.is_active() {
            return Ok(());
        }
        let mut result = client.mutate(record, &context, &body, clear.is_some());
        // Retain exact context and body only while the same user intent is valid.
        if matches!(result, Err(ApiError::Network | ApiError::Timeout))
            && (clear.is_some() || self.is_active())
        {
            result = client.mutate(record, &context, &body, clear.is_some());
        }
        result.map(|_| ())
    }
    fn pause(&mut self, reason: ClearReason) {
        let was_sharing = self.read().sharing || self.had_presence;
        self.gate.store(false, Ordering::SeqCst);
        self.update(|s| {
            s.sharing = false;
            s.status = if s.connected {
                "已连接 · 共享关闭"
            } else {
                "尚未连接"
            }
            .into();
            s.error = None;
        });
        if was_sharing && self.record.is_some() && self.caps.is_some() {
            match self.send(Some(reason)) {
                Ok(()) => {
                    self.had_presence = false;
                    self.last_sent = None;
                }
                Err(_) => self.update(|s| {
                    s.error =
                        Some("本地共享已停止；远端清除暂未确认，将由服务器租约到期兜底。".into())
                }),
            }
        }
        if !self.visible {
            self.source.stop();
            self.snapshot = PublicSnapshot::default();
            self.track = None;
            self.session = None;
            self.update(|state| state.preview = None);
        }
    }
    fn failure(&mut self, error: ApiError) {
        let stop = matches!(
            error,
            ApiError::Revoked
                | ApiError::ScopeDenied
                | ApiError::SequenceRejected(_)
                | ApiError::Unavailable
                | ApiError::InvalidResponse
        );
        if let ApiError::SequenceRejected(accepted) = error {
            if let Some(record) = self.record.as_mut() {
                record.next_sequence = record.next_sequence.max(accepted.saturating_add(1));
                let _ = self.store.save(record);
            }
        }
        if stop {
            self.gate.store(false, Ordering::SeqCst);
            self.update(|s| {
                s.sharing = false;
                s.status = "共享已停止".into();
                s.error = Some(error.user_message().into());
            });
        } else {
            let delay = match error {
                ApiError::RateLimited(ms) => Duration::from_millis(ms),
                _ => self.retry,
            };
            self.next_send = Instant::now() + delay;
            self.retry = (self.retry * 2).min(Duration::from_secs(60));
            self.update(|s| {
                s.status = "等待重连".into();
                s.error = Some(error.user_message().into());
            });
        }
    }
    fn tick(&mut self) {
        let now = Instant::now();
        let s = self.read();
        // Catch a long suspension even if the OS notification was missed.
        let wall = SystemTime::now();
        if wall
            .duration_since(self.last_wall)
            .is_ok_and(|d| d > Duration::from_secs(15))
            && s.sharing
        {
            self.pause(ClearReason::Sleep);
        }
        self.last_wall = wall;
        if !self.suspended
            && s.media_enabled
            && (self.visible || s.sharing)
            && (self.source.dirty.load(Ordering::Acquire) || now >= self.next_preview)
        {
            // Native change events trigger fresh samples. The bounded 2 s fallback
            // also covers providers that omit timeline/session callbacks.
            self.capture();
        }
        if !self.is_active() || now < self.next_send {
            return;
        }
        let key = self.snapshot.media().and_then(|m| {
            self.track
                .clone()
                .map(|t| StatusKey(t, m.playing(), m.rate()))
        });
        if key.is_none() && !self.had_presence {
            self.update(|s| s.status = "等待媒体状态".into());
            return;
        }
        if key == self.last_sent && now < self.next_heartbeat {
            return;
        }
        let clear = if key.is_none() {
            Some(ClearReason::Paused)
        } else {
            None
        };
        let interval = self
            .caps
            .as_ref()
            .map(|c| Duration::from_millis(60_000_u64.div_ceil(u64::from(c.requests_per_minute))))
            .unwrap_or(Duration::from_secs(2));
        self.next_send = now + interval;
        // A network error can be ambiguous: retain the need to clear even if no receipt.
        if clear.is_none() {
            self.had_presence = true;
        }
        match self.send(clear) {
            Ok(()) => {
                self.had_presence = key.is_some();
                self.last_sent = key;
                self.retry = Duration::from_secs(2);
                self.next_heartbeat = Instant::now()
                    + Duration::from_secs(u64::from(
                        self.caps.as_ref().map_or(30, |c| c.heartbeat_seconds),
                    ));
                self.update(|s| {
                    s.status = if s.preview.is_some() {
                        "正在共享"
                    } else {
                        "等待媒体状态"
                    }
                    .into();
                    s.error = None;
                });
            }
            Err(error) => self.failure(error),
        }
    }
    fn action(&mut self, action: Action, intent: u64) -> Result<(), String> {
        match action {
            Action::Pair {
                api_url,
                code,
                device_name,
            } => {
                if self.record.is_some() || self.store_fault {
                    return Err("请先解除现有连接。".into());
                }
                let api = ApiClient::new(&api_url).map_err(|e| e.to_string())?;
                // Prove store access before consuming a one-time code. A disconnected
                // record never contains a real token; delete the probe before claim.
                let preflight = Store::new(
                    self.store_path
                        .with_extension(format!("probe-{}", Uuid::new_v4())),
                );
                preflight
                    .save(&"winddesk-storage-preflight")
                    .map_err(|_| "无法使用 Windows 安全凭据存储。".to_string())?;
                preflight
                    .delete()
                    .map_err(|_| "无法清理安全存储测试。".to_string())?;
                let record = api.pair(&code, &device_name).map_err(|e| e.to_string())?;
                if let Err(_e) = self.store.save(&record) {
                    return Err("配对成功但凭据存储失败；请在后台撤销此次设备后重试。".into());
                }
                self.api = Some(api);
                self.record = Some(record);
                self.caps = None;
                self.set_connection_view();
            }
            Action::Media(enabled) => {
                if !enabled {
                    self.pause(ClearReason::PrivacyChanged);
                    self.source.stop();
                    self.snapshot = PublicSnapshot::default();
                    self.track = None;
                    self.session = None;
                    self.update(|s| {
                        s.media_enabled = false;
                        s.preview = None;
                    });
                } else {
                    self.update(|s| {
                        s.media_enabled = true;
                        s.error = None;
                    });
                    self.capture();
                }
            }
            Action::Sharing(enabled) => {
                if !enabled {
                    self.pause(ClearReason::Paused);
                } else {
                    if self.suspended {
                        return Err("系统已锁屏或休眠，请解锁后再开启共享。".into());
                    }
                    if !self.read().media_enabled {
                        return Err("请先允许读取本机媒体并查看公开预览。".into());
                    }
                    let api = self.api.as_ref().ok_or("请先配对设备。")?;
                    let caps = api.capabilities().map_err(|e| e.to_string())?;
                    if !caps.media_timeline {
                        return Err("服务器尚不支持音乐时间线。".into());
                    }
                    self.caps = Some(caps);
                    self.capture();
                    if intent != self.intent.load(Ordering::SeqCst) {
                        return Err("操作已被更新的指令取消。".into());
                    }
                    self.active_intent = intent;
                    self.gate.store(true, Ordering::SeqCst);
                    self.last_sent = None;
                    self.next_send = Instant::now();
                    self.next_heartbeat = Instant::now();
                    self.update(|s| {
                        s.sharing = true;
                        s.status = "等待同步".into();
                        s.error = None;
                    });
                }
            }
            Action::Disconnect => {
                if self.record.is_some() {
                    if self.caps.is_none() {
                        self.caps = self.api.as_ref().and_then(|a| a.capabilities().ok());
                    }
                    self.had_presence = true;
                }
                self.pause(ClearReason::ConnectionRemoved);
                let remote_pending = self.had_presence;
                self.store
                    .delete()
                    .map_err(|_| "无法删除本地凭据；共享仍然关闭。".to_string())?;
                self.record = None;
                self.store_fault = false;
                self.api = None;
                self.caps = None;
                self.had_presence = false;
                self.last_sent = None;
                self.set_connection_view();
                self.update(|s| s.error = Some((if remote_pending {"本地凭据已删除，远端清除未确认，服务器租约将到期。请在 Mix Space 后台撤销设备。"} else {"本地凭据已删除。如需撤销远端设备权限，请在 Mix Space 后台 Companion 页面删除该设备。"}).into()));
            }
            Action::Refresh => self.capture(),
            Action::Visibility(visible) => {
                self.visible = visible;
                if !visible && !self.read().sharing {
                    self.source.stop();
                    self.snapshot = PublicSnapshot::default();
                    self.track = None;
                    self.session = None;
                    self.update(|s| s.preview = None);
                } else if visible {
                    self.capture();
                }
            }
            Action::Autostart(enabled) => self.update(|s| s.autostart = enabled),
            Action::Suspend => {
                self.suspended = true;
                self.pause(ClearReason::Sleep);
                self.source.stop();
                self.snapshot = PublicSnapshot::default();
                self.track = None;
                self.session = None;
                self.update(|s| s.preview = None);
            }
            Action::ResumeSystem => {
                self.suspended = false;
                if self.visible && self.read().media_enabled {
                    self.capture();
                }
            }
            Action::Shutdown => {
                self.pause(ClearReason::Shutdown);
                self.source.stop();
            }
        }
        Ok(())
    }
    fn run(mut self, rx: mpsc::Receiver<Message>) {
        loop {
            match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(msg) => {
                    let shutdown = matches!(msg.action, Action::Shutdown);
                    let result = self.action(msg.action, msg.intent).map(|_| self.read());
                    if let Err(error) = &result {
                        let error = error.clone();
                        self.update(|s| s.error = Some(error));
                    }
                    if let Some(reply) = msg.reply {
                        let _ = reply.send(result);
                    }
                    if shutdown {
                        break;
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    self.pause(ClearReason::Shutdown);
                    break;
                }
            }
            self.tick();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use std::fs;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{TcpListener, TcpStream};
    use std::sync::Mutex;
    #[derive(Default)]
    struct FixtureState {
        claims: usize,
        writes: Vec<Vec<u8>>,
        clears: Vec<Vec<u8>>,
        drop_first: bool,
        drop_done: bool,
        violations: Vec<String>,
    }
    struct Fixture {
        url: String,
        state: Arc<Mutex<FixtureState>>,
        stop: Arc<AtomicBool>,
        thread: Option<thread::JoinHandle<()>>,
    }
    impl Fixture {
        fn start(drop_first: bool) -> Self {
            let server = TcpListener::bind("127.0.0.1:0").unwrap();
            server.set_nonblocking(true).unwrap();
            let url = format!("http://{}/api/v3/", server.local_addr().unwrap());
            let state = Arc::new(Mutex::new(FixtureState {
                drop_first,
                ..FixtureState::default()
            }));
            let stop = Arc::new(AtomicBool::new(false));
            let s = state.clone();
            let done = stop.clone();
            let worker = thread::spawn(move || {
                while !done.load(Ordering::Acquire) {
                    match server.accept() {
                        Ok((stream, _)) => serve(stream, &s),
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                url,
                state,
                stop,
                thread: Some(worker),
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Release);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }
    const ID: &str = "b0ce73ba-69c5-45cd-a22f-61cd34b02123";
    fn token() -> String {
        format!("yhc_{ID}.{}", "x".repeat(43))
    }
    fn fixture_caps() -> Value {
        json!({"meta":{"schema":"yohaku.companion.presence","schemaVersion":2,"serverTime":Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis,true)},"data":{"minimumClientVersion":"1.7.3","presenceSchemaVersions":[2],"features":{"liveDesk":true,"mediaTimeline":true,"mediaArtwork":false},"limits":{"presencePayloadBytes":32768,"presenceRequestsPerMinute":30,"presenceLeaseMinSeconds":30,"presenceLeaseMaxSeconds":120,"recommendedHeartbeatSeconds":30,"maximumClockSkewSeconds":30}}})
    }
    fn serve(mut stream: TcpStream, state: &Mutex<FixtureState>) {
        // Windows accepted sockets may inherit a nonblocking listener mode.
        // Explicitly switch the fixture connection to blocking before reading headers.
        if stream.set_nonblocking(false).is_err() {
            return;
        }
        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
        let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
        let mut first = String::new();
        let mut r = BufReader::new(&stream);
        if r.read_line(&mut first).is_err() {
            return;
        }
        let mut headers = String::new();
        let mut length = 0;
        loop {
            let mut line = String::new();
            if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                break;
            }
            if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = v.trim().parse().unwrap_or(0);
            }
            headers += &line;
        }
        if length > 64000 {
            return;
        }
        let mut bytes = vec![0; length];
        if r.read_exact(&mut bytes).is_err() {
            return;
        }
        drop(r);
        let mut state = state.lock().unwrap();
        let path = first.split_ascii_whitespace().nth(1).unwrap_or("");
        let value: Value = serde_json::from_slice(&bytes).unwrap_or_default();
        let response = match path {
            "/api/v3/companion/capabilities" => fixture_caps(),
            "/api/v3/companion/pairings/claim" => {
                state.claims += 1;
                if value["pairingCode"] != "TEST-PAIR"
                    || value["deviceName"] != "test fixture"
                    || headers.to_ascii_lowercase().contains("authorization:")
                {
                    state.violations.push("invalid pair shape".into());
                }
                json!({"data":{"deviceId":ID,"deviceToken":token(),"scopes":["companion:presence:write"],"nextSequence":0}})
            }
            "/api/v3/companion/presence" | "/api/v3/companion/presence/clear" => {
                if !headers.lines().any(|line| {
                    line.eq_ignore_ascii_case(&format!("authorization: Bearer {}", token()))
                }) || !headers
                    .to_ascii_lowercase()
                    .contains("x-yohaku-companion-version: 1.7.3")
                {
                    state
                        .violations
                        .push("missing authentication/version".into());
                }
                if value["meta"]["deviceId"] != ID {
                    state.violations.push("device binding".into());
                }
                let clear = path.ends_with("/clear");
                if clear {
                    state.clears.push(bytes.clone());
                } else {
                    state.writes.push(bytes.clone());
                }
                if !clear && state.drop_first && !state.drop_done {
                    state.drop_done = true;
                    return;
                }
                json!({"meta":{"schema":"yohaku.companion.presence","schemaVersion":2,"requestId":value["meta"]["requestId"]},"data":{"acceptedSequence":value["meta"]["sequence"],"state":{"schemaVersion":2,"revision":1}}})
            }
            _ => {
                state.violations.push(format!("unknown route {path}"));
                json!({})
            }
        };
        let body = serde_json::to_vec(&response).unwrap();
        let _=write!(stream,"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len());
        let _ = stream.write_all(&body);
    }
    fn test_actor(path: PathBuf) -> Actor {
        Actor::new(
            path,
            Arc::new(RwLock::new(ViewState::default())),
            Arc::new(AtomicU64::new(0)),
            Arc::new(AtomicBool::new(false)),
            Box::new(|_| {}),
        )
    }
    fn temp() -> PathBuf {
        // A fully unique directory; deliberately under the Rust test TEMP root.
        let dir = std::env::temp_dir().join(format!("winddesk-core-test-{}", Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        dir.join("connection.dpapi")
    }
    fn pair(a: &mut Actor, f: &Fixture) {
        a.action(
            Action::Pair {
                api_url: f.url.clone(),
                code: Zeroizing::new("TEST-PAIR".into()),
                device_name: "test fixture".into(),
            },
            0,
        )
        .unwrap();
    }
    #[test]
    fn pairing_is_inert_and_dpapi_survives_restart() {
        let f = Fixture::start(false);
        let path = temp();
        let mut a = test_actor(path.clone());
        pair(&mut a, &f);
        assert!(a.read().connected);
        assert!(!a.read().sharing);
        assert_eq!(f.state.lock().unwrap().writes.len(), 0);
        let encrypted = fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&encrypted).contains(&token()));
        drop(a);
        let mut restarted = test_actor(path.clone());
        assert!(restarted.read().connected);
        assert!(!restarted.read().sharing);
        restarted.action(Action::Disconnect, 0).unwrap();
        assert!(!path.exists());
        fs::remove_dir(path.parent().unwrap()).unwrap();
        assert!(f.state.lock().unwrap().violations.is_empty());
    }
    #[test]
    fn real_http_fixture_exact_retry_clear_and_durable_sequence() {
        let f = Fixture::start(true);
        let path = temp();
        let mut a = test_actor(path.clone());
        pair(&mut a, &f);
        a.source.fixture = Some(Some(MediaObservation {
            title: Some("Synthetic test track".into()),
            artist: Some("Synthetic artist".into()),
            playing: Some(true),
            ..Default::default()
        }));
        a.action(Action::Media(true), 0).unwrap();
        assert_eq!(f.state.lock().unwrap().writes.len(), 0);
        a.intent.store(1, Ordering::SeqCst);
        a.action(Action::Sharing(true), 1).unwrap();
        a.tick();
        {
            let state = f.state.lock().unwrap();
            assert_eq!(
                state.writes.len(),
                2,
                "runtime status: {}, error: {:?}; dropped: {}, violations: {:?}",
                a.read().status,
                a.read().error,
                state.drop_done,
                state.violations
            );
            assert_eq!(state.writes[0], state.writes[1]);
            assert!(state.violations.is_empty());
            let v: Value = serde_json::from_slice(&state.writes[0]).unwrap();
            assert_eq!(v["data"]["media"]["title"], "Synthetic test track");
        }
        let record: PairRecord = Store::new(path.clone()).load().unwrap().unwrap();
        assert_eq!(record.next_sequence, 1);
        drop(record);
        a.intent.store(2, Ordering::SeqCst);
        a.gate.store(false, Ordering::SeqCst);
        a.action(Action::Sharing(false), 2).unwrap();
        a.tick();
        let state = f.state.lock().unwrap();
        assert_eq!(
            state.writes.len(),
            2,
            "runtime status: {}, error: {:?}; dropped: {}, violations: {:?}",
            a.read().status,
            a.read().error,
            state.drop_done,
            state.violations
        );
        assert_eq!(state.clears.len(), 1);
        let clear: Value = serde_json::from_slice(&state.clears[0]).unwrap();
        assert_eq!(clear["meta"]["sequence"], 1);
        assert_eq!(clear["data"]["reason"], "paused");
        drop(state);
        assert!(!a.read().sharing);
        a.action(Action::Disconnect, 3).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
    #[test]
    fn stale_enable_cannot_reopen_share_gate() {
        let f = Fixture::start(false);
        let path = temp();
        let mut a = test_actor(path.clone());
        pair(&mut a, &f);
        a.source.fixture = Some(Some(MediaObservation {
            title: Some("Synthetic".into()),
            playing: Some(true),
            ..Default::default()
        }));
        a.action(Action::Media(true), 0).unwrap();
        a.intent.store(2, Ordering::SeqCst);
        assert!(a.action(Action::Sharing(true), 1).is_err());
        a.tick();
        assert!(!a.is_active());
        assert!(f.state.lock().unwrap().writes.is_empty());
        a.action(Action::Disconnect, 2).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn heartbeat_suspend_resume_do_not_restart_public_sharing() {
        let f = Fixture::start(false);
        let path = temp();
        let mut a = test_actor(path.clone());
        pair(&mut a, &f);
        a.source.fixture = Some(Some(MediaObservation {
            title: Some("Synthetic heartbeat".into()),
            playing: Some(true),
            ..Default::default()
        }));
        a.action(Action::Media(true), 0).unwrap();
        a.intent.store(1, Ordering::SeqCst);
        a.action(Action::Sharing(true), 1).unwrap();
        a.tick();
        a.next_send = Instant::now();
        a.next_heartbeat = Instant::now();
        a.tick();
        {
            let fixture = f.state.lock().unwrap();
            assert_eq!(fixture.writes.len(), 2);
            let first: Value = serde_json::from_slice(&fixture.writes[0]).unwrap();
            let second: Value = serde_json::from_slice(&fixture.writes[1]).unwrap();
            assert_eq!(first["meta"]["sequence"], 0);
            assert_eq!(second["meta"]["sequence"], 1);
            assert_eq!(
                first["data"]["media"]["sessionId"],
                second["data"]["media"]["sessionId"]
            );
        }
        a.intent.store(2, Ordering::SeqCst);
        a.gate.store(false, Ordering::SeqCst);
        a.action(Action::Suspend, 2).unwrap();
        a.capture();
        assert!(a.read().preview.is_none());
        assert!(!a.read().sharing);
        assert!(a.action(Action::Sharing(true), 2).is_err());
        a.action(Action::ResumeSystem, 2).unwrap();
        assert!(a.read().preview.is_some());
        a.tick();
        assert!(!a.read().sharing);
        {
            let fixture = f.state.lock().unwrap();
            assert_eq!(fixture.writes.len(), 2);
            assert_eq!(fixture.clears.len(), 1);
        }
        a.action(Action::Disconnect, 3).unwrap();
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn damaged_local_storage_requires_explicit_reset() {
        let f = Fixture::start(false);
        let path = temp();
        fs::write(&path, b"invalid storage fixture").unwrap();
        let mut a = test_actor(path.clone());
        assert!(a.read().storage_fault);
        assert!(!a.read().connected);
        assert!(a
            .action(
                Action::Pair {
                    api_url: f.url.clone(),
                    code: Zeroizing::new("TEST-PAIR".into()),
                    device_name: "test fixture".into()
                },
                0
            )
            .is_err());
        assert_eq!(fs::read(&path).unwrap(), b"invalid storage fixture");
        assert_eq!(f.state.lock().unwrap().claims, 0);
        a.action(Action::Disconnect, 1).unwrap();
        assert!(!a.read().storage_fault);
        assert!(!path.exists());
        fs::remove_dir(path.parent().unwrap()).unwrap();
    }
}
