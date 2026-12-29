import {useCallback, useEffect, useRef, useState, type FormEvent, type ReactNode} from 'react'
import {nativeBridge} from './bridge'
import {Icon, type IconName} from './icons'
import {type Bridge, type DeskState, type Commands, type MediaPreview, formatTime, playbackFraction, newerState, validateEndpoint} from './state'

type Page = 'overview' | 'integrations' | 'privacy' | 'settings'
type Language = 'zh' | 'en'
type Theme = 'system' | 'light' | 'dark'
type T = (zh: string, en: string) => string
function preference<T extends string>(key: string, allowed: readonly T[], fallback: T): T {
  try {
    const value = localStorage.getItem(key)
    if (allowed.includes(value as T)) return value as T
  } catch { /* local preferences are optional */ }
  return fallback
}
function storePreference(key: string, value: string) {
  try {localStorage.setItem(key, value)} catch { /* preferences are optional */ }
}
const titles = (t: T) => ({
  overview: t('概览','Overview'), integrations: t('集成','Integrations'),
  privacy: t('隐私','Privacy'), settings: t('设置','Settings')
})
const pageIcons: Record<Page, IconName> = {overview:'home', integrations:'plug', privacy:'shield', settings:'settings'}
const formatError = (err: unknown, t: T) =>
  typeof err === 'string' && err.trim() ? err.slice(0, 300) : t('操作未完成，请重试。','The operation could not be completed. Please try again.')

function Toggle({checked, disabled, onChange, label}: {
  checked: boolean; disabled?: boolean; onChange: (checked: boolean) => void; label: string
}) {
  return <button type="button" className="toggle" role="switch" aria-checked={checked} aria-label={label} disabled={disabled} onClick={() => onChange(!checked)}><span /></button>
}

function Row({icon, title, detail, control, children}: {icon?: IconName; title: string; detail?: string; control?: ReactNode; children?: ReactNode}) {
  return <div className="row">
    {icon && <span className="row-icon"><Icon name={icon} /></span>}
    <div className="row-content"><strong>{title}</strong>{detail && <p>{detail}</p>}{children}</div>
    {control && <div className="row-control">{control}</div>}
  </div>
}

function Section({title, subtitle, children, action}: {title: string; subtitle?: string; children: ReactNode; action?: ReactNode}) {
  return <section className="section"><header className="section-heading"><div><h2>{title}</h2>{subtitle && <p>{subtitle}</p>}</div>{action}</header>{children}</section>
}

function statusLabel(state: DeskState, t: T) {
  const status = state.status.toLowerCase().trim()
  if (['connected','paired','ready','idle'].includes(status)) return t('连接就绪','Connection ready')
  if (['sharing','synced','published','online','active'].includes(status)) return t('同步正常','Sync healthy')
  if (['offline','disconnected','unpaired'].includes(status)) return t('未连接','Not connected')
  if (['paused','disabled','stopped'].includes(status)) return t('已暂停','Paused')
  if (['syncing','connecting','pairing','starting'].includes(status)) return t('处理中','Working')
  if (['retrying','reconnecting','backoff','retry'].includes(status)) return t('等待重连','Reconnecting')
  if (['error','failed','revoked','unauthorized'].includes(status)) return t('需处理','Needs attention')
  return state.status || (state.connected ? t('已连接','Connected') : t('未连接','Not connected'))
}

function StatusBadge({state, t}: {state: DeskState; t:T}) {
  const bad = Boolean(state.error) || Boolean(state.storageFault) || ['error','failed','revoked','unauthorized','reconnecting','retrying','backoff'].includes(state.status.toLowerCase())
  return <span className={'badge '+(bad?'warning':state.sharing&&state.connected?'positive':'neutral')}><span className="status-dot"/>{state.storageFault?t('凭据不可用','Credentials unavailable'):bad?statusLabel(state,t):state.sharing&&state.connected?t('已允许上报','Sharing allowed'):t('共享已暂停','Sharing paused')}</span>
}

function MediaCard({state, onEnable, onRefresh, busy, t}: {state: DeskState; onEnable:()=>void; onRefresh:()=>void; busy:boolean; t:T}) {
  const p = state.preview
  const kind = p?.kind.toLowerCase()
  const mediaKind = kind === 'music' ? t('音乐','Music') : kind === 'podcast' ? t('播客','Podcast') : kind === 'video' ? t('视频','Video') : t('媒体','Media')
  return <section className="media-card" aria-label={t('媒体公开预览','Public media preview')}>
    <div className="preview-heading">
      <div><span className="eyebrow"><Icon name="eye" width="15" height="15" /> {t('公开预览','PUBLIC PREVIEW')}</span><p>{state.sharing?t('允许分享的媒体状态','Media approved for sharing'):t('仅在本机可见','Visible only on this device')}</p></div>
      <button type="button" className="icon-button" aria-label={t('刷新媒体预览','Refresh preview')} title={t('刷新媒体预览','Refresh preview')} disabled={busy||!state.mediaEnabled} onClick={onRefresh}><Icon name="refresh" /></button>
    </div>
    <div className="track">
      <div className={'record '+(p?'record-active':'')} aria-hidden="true">
        <div className="record-rings"><div className="record-center"><Icon name="music" width="28" height="28"/></div></div>
      </div>
      <div className="track-details">
        {p ? <><div className="track-kicker"><span className={'play-indicator '+(p.playing?'active':'')}><Icon name={p.playing?'play':'pause'} width="12" height="12"/></span>{p.playing?t('正在播放','Playing'):t('已暂停','Paused')} · {mediaKind}</div><h2 title={p.title||undefined}>{p.title||t('未提供标题','Untitled media')}</h2><p className="track-artist">{p.artist || t('未提供艺术家','Artist unavailable')}{p.album ? <span> · {p.album}</span>:null}</p></> :
          <><div className="track-kicker">{state.mediaEnabled?t('等待媒体会话','Awaiting a media session'):t('媒体读取已关闭','Media access off')}</div><h2>{state.mediaEnabled?t('此刻没有播放信息','No media information yet'):t('本地媒体预览','Local media preview')}</h2><p className="track-artist">{state.mediaEnabled?t('播放受支持的媒体后，状态将出现在这里。','Play supported media to see its status here.'):t('开启读取权限，先看看将要分享的内容。','Allow media access to preview what can be shared.')}</p>{!state.mediaEnabled&&<button className="small-accent" onClick={onEnable} disabled={busy}>{t('开启本地预览','Enable local preview')}<Icon name="arrow" width="13" height="13"/></button>}</>}
      </div>
    </div>
    {p?<Timeline preview={p} t={t}/>:<div className="no-timeline"><span className="dash-line"/><span>{t('等待播放状态','Waiting for playback')}</span></div>}
    <div className="preview-foot"><Icon name="lock" width="15" height="15"/><span>{t('仅展示经授权的媒体信息，不读取音频内容。','Only approved media metadata is shown. Audio is never captured.')}</span></div>
  </section>
}

function Timeline({preview, t}: {preview: MediaPreview; t:T}) {
  const ratio=playbackFraction(preview), current=formatTime(preview.positionMs), total=formatTime(preview.durationMs)
  return <div className="timeline">
    {ratio !== null ? <div className="timeline-track" role="progressbar" aria-label={t('播放进度','Playback progress')} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(ratio*100)}><span style={{width:`${ratio*100}%`}}/></div>: <div className="timeline-track unavailable" aria-hidden="true"/>}
    <div className="timeline-meta"><span>{current ?? '—:—'}</span><span>{ratio===null ? t('播放器未提供完整进度','Complete progress not available') : t('播放进度','Playback progress')}</span><span>{total ?? '—:—'}</span></div>
  </div>
}

function AppFlow({state, t, onManage}: {state:DeskState; t:T; onManage:()=>void}) {
  return <div className="flow-card"><span className="eyebrow">{t('数据流向','DATA FLOW')}</span><div className="flow">
    <div className="flow-node"><div className={'flow-icon '+(state.mediaEnabled?'on':'')}><Icon name="computer"/></div><span>{t('本地读取','Device')}</span></div><span className="flow-link"/>
    <div className="flow-node"><div className="flow-icon on"><Icon name="shield"/></div><span>{t('隐私过滤','Privacy')}</span></div><span className="flow-link"/>
    <div className="flow-node"><div className={'flow-icon '+(state.sharing&&state.connected?'on':'')}><Icon name="cloud"/></div><span>Live Desk</span></div>
  </div><p>{state.sharing&&state.connected?t('已允许向所连接的站点同步。','Sharing is allowed for the connected site.'):t('公开上报未开启，读取与预览仅在本机。','Sharing is not enabled; preview stays on your device.')}</p><button className="text-button flow-manage" onClick={onManage}>{t('管理连接','Manage connection')}<Icon name="arrow" width="14" height="14"/></button></div>
}

function PairForm({state, busy, onPair, t}: {state:DeskState; busy:boolean; onPair:(data:Commands['pair_device'])=>Promise<boolean>; t:T}) {
  const [apiUrl,setApiUrl]=useState(state.apiUrl ?? '')
  const [deviceName,setDeviceName]=useState(state.deviceName ?? '')
  const [code,setCode]=useState('')
  const [validation,setValidation]=useState('')
  async function submit(e:FormEvent<HTMLFormElement>) {
    e.preventDefault()
    const endpoint=validateEndpoint(apiUrl)
    if(!endpoint) {setValidation(t('请输入 HTTPS API 地址，本机测试可用 HTTP loopback。','Use an HTTPS API URL, or HTTP loopback for local testing.'));return}
    if(!code.trim()||!deviceName.trim()) {setValidation(t('请填写配对码和设备名称。','Enter a pairing code and device name.'));return}
    if (/[\x00-\x1f\x7f]/.test(code)||/[\x00-\x1f\x7f]/.test(deviceName)) {setValidation(t('输入不能包含控制字符。','Control characters are not permitted.'));return}
    setValidation('')
    const oneTime=code.trim()
    setCode('')
    await onPair({apiUrl:endpoint, code:oneTime,deviceName:deviceName.trim()})
  }
  return <form className="pair-form" onSubmit={submit} noValidate>
    <div className="instruction"><span className="step-count">1</span><div><strong>{t('在站点后台生成配对码','Generate a code in your site admin')}</strong><p>{t('打开 Companion 设备管理，生成一次性配对码。配对不等于开启共享。','Open Companion device management and generate a one-time code. Pairing does not enable sharing.')}</p></div></div>
    <div className="instruction"><span className="step-count">2</span><div><strong>{t('填写连接信息','Enter connection details')}</strong><p>{t('使用 Mix Space API 地址（包括 API 路径，如有）。','Use your Mix Space API address, including its API path if required.')}</p></div></div>
    <label className="field"><span>{t('API 地址','API URL')}</span><input type="url" spellCheck={false} autoComplete="off" value={apiUrl} onChange={e=>setApiUrl(e.target.value)} placeholder="https://api.example.com/api/v3" disabled={busy} maxLength={320} required/></label>
    <div className="form-grid">
      <label className="field"><span>{t('设备名称','Device name')}</span><input autoComplete="off" value={deviceName} onChange={e=>setDeviceName(e.target.value)} placeholder={t('我的电脑','My PC')} disabled={busy} maxLength={64} required/></label>
      <label className="field"><span>{t('一次性配对码','One-time pairing code')}</span><input type="password" autoComplete="off" value={code} onChange={e=>setCode(e.target.value)} placeholder={t('输入配对码','Enter pairing code')} disabled={busy} maxLength={128} required/></label>
    </div>
    {validation && <p className="form-error" role="alert">{validation}</p>}
    <div className="form-actions"><span className="muted"><Icon name="lock" width="15" height="15"/>{t('设备凭据由本机安全存储管理','Credentials are handled by secure local storage')}</span><button className="button primary" type="submit" disabled={busy||!apiUrl.trim()||!code.trim()||!deviceName.trim()}>{busy?t('正在配对…','Pairing…'):t('配对设备','Pair device')}<Icon name="arrow" width="16" height="16"/></button></div>
  </form>
}

export function App({bridge=nativeBridge}: {bridge?:Bridge}) {
  const [state,setState] = useState<DeskState|null>(null)
  const [page,setPage] = useState<Page>('overview')
  const [language,setLanguage] = useState<Language>(()=>preference('winddesk.ui.language',['zh','en'], navigator.language.toLowerCase().startsWith('zh')?'zh':'en'))
  const [theme,setTheme] = useState<Theme>(()=>preference('winddesk.ui.theme',['system','light','dark'],'system'))
  const [busy,setBusy] = useState<string|null>(null)
  const busyRef=useRef(false)
  const [localError,setLocalError] = useState('')
  const [confirmDisconnect,setConfirmDisconnect] = useState(false)
  const t:T=useCallback((zh,en)=>language==='zh'?zh:en,[language])
  const update=useCallback((next:DeskState)=>setState(current=>newerState(current,next)),[])
  useEffect(()=>{
    document.documentElement.lang=language==='zh'?'zh-CN':'en'
    storePreference('winddesk.ui.language',language)
  },[language])
  useEffect(()=>{
    document.documentElement.dataset.theme=theme
    storePreference('winddesk.ui.theme',theme)
  },[theme])
  useEffect(()=>{
    let alive=true
    let release:(()=>void)|undefined
    void bridge.subscribe(next=>{if(alive)update(next)}).then(fn=>{if(alive)release=fn;else fn()}).catch(()=>{})
    const read=()=>void bridge.command('get_state',undefined).then(next=>{if(alive){update(next);setLocalError(current=>current==='bridge'?'':current)}}).catch(()=>{if(alive)setLocalError('bridge')})
    read()
    const wake=()=>{if(document.visibilityState==='visible')read()}
    document.addEventListener('visibilitychange',wake)
    window.addEventListener('focus',wake)
    return()=>{alive=false;release?.();document.removeEventListener('visibilitychange',wake);window.removeEventListener('focus',wake)}
  },[bridge,update])
  const run=async<K extends keyof Commands>(command:K,args:Commands[K]):Promise<boolean>=>{
    if(busyRef.current)return false
    busyRef.current=true;setBusy(command);setLocalError('')
    try{update(await bridge.command(command,args));return true}
    catch(err){setLocalError(formatError(err,t));return false}
    finally{busyRef.current=false;setBusy(null)}
  }
  const titleMap=titles(t)
  const selectPage=(next:Page)=>{setPage(next);setConfirmDisconnect(false)}
  const mediaToggle=(enabled:boolean)=>void run('set_media_enabled',{enabled})
  const sharingToggle=(enabled:boolean)=>void run('set_sharing',{enabled})
  const bg=busy!==null
  const switchRows=state&&<div className="rows">
    <Row icon="music" title={t('读取本机媒体','Read local media')} detail={t('仅采集 Windows 媒体会话的歌曲、艺术家和播放状态。','Read track, artist and playback metadata from Windows media sessions.')} control={<Toggle checked={state.mediaEnabled} disabled={bg} onChange={mediaToggle} label={t('读取本机媒体','Read local media')}/>}/>
    <Row icon="signal" title={t('公开上报','Public sharing')} detail={state.connected? t('开启后，将预览中允许的内容同步到你的站点。','When enabled, approved preview content is synced to your site.'):t('请先配对站点，再决定是否公开。','Pair a site first and decide whether to share.')} control={<Toggle checked={state.sharing} disabled={bg||(!state.sharing&&(!state.connected||!state.mediaEnabled||Boolean(state.storageFault)))} onChange={sharingToggle} label={t('公开上报','Public sharing')}/>}/>
  </div>
  return <div className="shell">
    <aside className="sidebar">
      <div className="brand"><span className="brand-mark"><Icon name="logo" width="25" height="25"/></span><div><strong>WindDesk</strong><small>{t('实时状态共享','Real-time presence')}</small></div></div>
      <div className="nav-caption">{t('工作台','WORKSPACE')}</div>
      <nav aria-label={t('主导航','Main navigation')}>
        {(Object.keys(pageIcons) as Page[]).map(item=><button key={item} type="button" className={'nav-item '+(page===item?'selected':'')} aria-label={titleMap[item]} aria-current={page===item?'page':undefined} onClick={()=>selectPage(item)}><Icon name={pageIcons[item]}/><span>{titleMap[item]}</span></button>)}
      </nav>
      <div className="sidebar-bottom"><div className="connection-indicator"><span className={'connection-dot '+(state?.connected?'linked':'')}/><div><strong>{state?.storageFault?t('凭据不可用','Credentials unavailable'):state?.connected?t('站点已配对','Site paired'):t('等待连接','Not paired')}</strong><small>{state?.connected?state.deviceName||'Live Desk':t('本地模式','Local mode')}</small></div></div><span className="version">WindDesk · v0.1.0</span></div>
    </aside>
    <main className="main-pane" tabIndex={-1}>
      <header className="page-heading">
        <div><span className="eyebrow">{t('工作台','WORKSPACE')} <span className="crumb">/</span> {titleMap[page]}</span><h1>{titleMap[page]}</h1><p>{page==='overview'?t('记录此刻，分享由你决定。','Your presence, shared on your terms.'):page==='integrations'?t('管理 WindDesk 与站点之间的连接。','Manage the connection between WindDesk and your site.'):page==='privacy'?t('你看到的，就是允许分享的内容。','See exactly what you allow others to see.'):t('调整桌面应用的使用习惯。','Make the desktop app work the way you like.')}</p></div>
        {state && <StatusBadge state={state} t={t}/>}
      </header>
      {(localError||state?.error)&&<div className="error-banner" role="alert"><Icon name="info"/><div><strong>{t('需要注意','Needs attention')}</strong><p>{localError==='bridge'?t('未连接到本地桌面服务。请通过 WindDesk 桌面程序启动。','The local desktop service is unavailable. Open WindDesk through its desktop app.'):localError||state?.error}</p></div>{localError&&localError!=='bridge'&&<button type="button" className="icon-button" aria-label={t('关闭提示','Dismiss message')} onClick={()=>setLocalError('')}><Icon name="close" width="16" height="16"/></button>}</div>}
      {!state?<section className="loading-card"><Icon name="logo" width="34" height="34"/><h2>{localError==='bridge'?t('桌面服务未就绪','Desktop service unavailable'):t('正在连接本地服务…','Connecting to local service…')}</h2><p>{localError==='bridge'?t('此页面没有模拟数据，等待真实客户端连接。','No simulated data is displayed. A real desktop client is required.'):t('读取当前设置及连接状态。','Loading current settings and connection state.')}</p><button className="button" onClick={()=>void run('get_state',undefined)} disabled={bg}>{t('重试','Retry')}</button></section>:<>
      {page==='overview'&&<>
        <div className="overview-grid">
          <MediaCard state={state} t={t} busy={bg} onEnable={()=>mediaToggle(true)} onRefresh={()=>void run('refresh_preview',undefined)}/>
          <AppFlow state={state} t={t} onManage={()=>selectPage('integrations')}/>
        </div>
        <Section title={t('共享控制','Sharing controls')} subtitle={t('默认关闭，任何公开操作需由你确认。','Off by default. You decide when to share.')} >{switchRows}</Section>

      </>}
      {page==='integrations'&&<>
        <div className="integration-hero"><div className="integration-emblem"><Icon name="logo" width="30" height="30"/></div><div><div className="eyebrow">{t('实时状态共享解决方案','PRESENCE SOLUTION')}</div><h2>Live Desk</h2><p>Mix Space · Companion v2</p></div><span className={'mini-badge '+(state.storageFault?'warning':state.connected?'positive':'neutral')}>{state.storageFault?t('凭据不可用','Credentials unavailable'):state.connected?t('已配对','Paired'):t('未配对','Not paired')}</span></div>
        <Section title={state.storageFault?t('凭据恢复','Credential recovery'):state.connected?t('当前设备','Current device'):t('连接你的站点','Connect your site')} subtitle={state.storageFault?t('本机凭据无法读取，清除后才能重新配对。','The local credentials cannot be read. Clear them before pairing again.'):state.connected?t('连接已配置，公开上报仍可独立启停。','Connection is configured; sharing can be controlled separately.'):t('一次性配对，不需要管理员令牌。','One-time pairing without an administrator token.')}>
          {state.storageFault?<div className="rows"><Row icon="lock" title={t('本机凭据无法读取','Local credentials unavailable')} detail={t('不会使用损坏的凭据或继续上报。清除本机记录后，你可生成新的配对码重新连接。','Unavailable credentials will not be used for sharing. Clear the local record and generate a new pairing code to reconnect.')} control={<button type="button" className="button danger-outline" disabled={bg} onClick={()=>setConfirmDisconnect(true)}>{t('清除不可用凭据','Clear unavailable credentials')}</button>}/>
            {confirmDisconnect&&<div className="confirm-box" role="group" aria-label={t('确认清除不可用凭据','Confirm credential recovery')}><strong>{t('清除当前本机凭据记录？','Clear the current local credential record?')}</strong><p>{t('清除后需要重新配对，当前站点的设备记录可在后台检查。','Pairing will be required again. Review the device record in your site admin if needed.')}</p><div><button type="button" className="button" onClick={()=>setConfirmDisconnect(false)} disabled={bg}>{t('取消','Cancel')}</button><button type="button" className="button danger" disabled={bg} onClick={()=>void run('disconnect_device',undefined).then(ok=>{if(ok)setConfirmDisconnect(false)})}>{t('确认清除','Clear credentials')}</button></div></div>}
          </div>:state.connected?<div className="rows"><Row icon="computer" title={t('设备名称','Device name')} detail={state.deviceName||t('未提供','Unavailable')}/><Row icon="globe" title={t('API 地址','API URL')} detail={state.apiUrl||t('未提供','Unavailable')}/><Row icon="signal" title={t('连接状态','Connection status')} detail={statusLabel(state,t)}/><Row icon="plug" title={t('解除配对','Disconnect')} detail={t('停止该连接的公开上报，清除本机配对信息。','Stop sharing to this connection and clear its local pairing details.')} control={<button type="button" className="button danger-outline" disabled={bg} onClick={()=>setConfirmDisconnect(true)}>{t('解除配对','Disconnect')}</button>}/>
            {confirmDisconnect&&<div className="confirm-box" role="group" aria-label={t('确认解除配对','Confirm disconnection')}><strong>{t('解除当前设备的配对？','Disconnect the current device?')}</strong><p>{t('再次连接时需要新的配对码。','A new pairing code will be needed to connect again.')}</p><div><button type="button" className="button" onClick={()=>setConfirmDisconnect(false)} disabled={bg}>{t('取消','Cancel')}</button><button type="button" className="button danger" disabled={bg} onClick={()=>void run('disconnect_device',undefined).then(ok=>{if(ok)setConfirmDisconnect(false)})}>{t('确认解除','Disconnect')}</button></div></div>}
          </div>:<div className="surface"><PairForm state={state} busy={bg} t={t} onPair={data=>run('pair_device',data)}/></div>}
        </Section>
        <Section title={t('数据来源','Sources')}><div className="rows"><Row icon="music" title={t('Windows 媒体会话','Windows media sessions')} detail={t('歌曲及播放状态，本机系统接口。','Track and playback state from the local system API.')} control={<Toggle checked={state.mediaEnabled} disabled={bg} onChange={mediaToggle} label={t('读取本机媒体','Read local media')}/>}/></div></Section>
      </>}
      {page==='privacy'&&<>
        <div className="privacy-hero"><span className="shield-emblem"><Icon name="shield" width="32" height="32"/></span><div><h2>{t('先授权，再分享','Consent before sharing')}</h2><p>{t('WindDesk 将读取权限、配对与公开上报分开。仅用户允许的内容才会发送到所配对的站点。','Reading permission, pairing and public sharing are independent. Only approved content goes to the paired site.')}</p></div></div>
        <Section title={t('权限与共享','Permissions and sharing')}>{switchRows}</Section>
        <Section title={t('数据边界','Data boundaries')} subtitle={t('真实能力，不默认采集超出范围的内容。','No data collection beyond the documented scope.')}>
          <div className="rows"><Row icon="eye" title={t('媒体信息','Media metadata')} detail={t('标题、艺术家、专辑、播放状态，以及播放器提供的进度。','Title, artist, album, playback state and available progress.')} control={<span className={'mini-badge '+(state.mediaEnabled?'positive':'neutral')}>{state.mediaEnabled?t('已允许','Allowed'):t('已关闭','Off')}</span>}/><Row icon="eyeoff" title={t('应用窗口、文件及路径','App windows, files and paths')} detail={t('当前版本不采集窗口标题、文件路径和进程标识。','This version does not capture window titles, file paths or process IDs.')} control={<span className="mini-badge neutral">{t('不采集','Not collected')}</span>}/><Row icon="lock" title={t('音频与活动历史','Audio and activity history')} detail={t('不录音、不发送原始音频、不建立活动历史。','No recording, raw audio or activity history.')} control={<span className="mini-badge neutral">{t('不采集','Not collected')}</span>}/></div>
        </Section>
      </>}
      {page==='settings'&&<>
        <Section title={t('常规','General')}><div className="rows"><Row icon="computer" title={t('开机启动','Launch at sign-in')} detail={t('允许应用在 Windows 登录后启动。分享权限单独管理。','Allow the app to launch when you sign in. Sharing permission is separate.')} control={<Toggle checked={state.autostart} disabled={bg} label={t('开机启动','Launch at sign-in')} onChange={enabled=>void run('set_autostart',{enabled})}/>}/><Row icon="moon" title={t('外观','Appearance')} detail={t('选择跟随系统、浅色或深色。','Follow the system, light or dark appearance.')} control={<select className="select" aria-label={t('外观','Appearance')} value={theme} onChange={e=>setTheme(e.target.value as Theme)}><option value="system">{t('跟随系统','System')}</option><option value="light">{t('浅色','Light')}</option><option value="dark">{t('深色','Dark')}</option></select>}/><Row icon="globe" title={t('语言','Language')} detail={t('选择界面显示语言。','Choose the interface language.')} control={<select className="select" aria-label={t('语言','Language')} value={language} onChange={e=>setLanguage(e.target.value as Language)}><option value="zh">简体中文</option><option value="en">English</option></select>}/></div></Section>
        <Section title={t('诊断','Diagnostics')}><div className="rows"><Row icon="refresh" title={t('刷新本地状态','Refresh local status')} detail={t('重新读取客户端连接与授权状态。','Read the current client connection and permission state.')} control={<button className="button" disabled={bg} onClick={()=>void run('refresh_preview',undefined)}>{t('刷新','Refresh')}</button>}/><Row icon="info" title={t('同步状态','Sync status')} detail={statusLabel(state,t)} control={<span className="mono">v2</span>}/></div></Section>
        <Section title={t('关于','About')}><div className="about surface"><div className="brand-mark large"><Icon name="logo" width="28" height="28"/></div><div><h2>WindDesk</h2><p>{t('隐私优先的桌面实时状态共享解决方案','Privacy-first desktop presence solution')}</p><p className="about-author">{t("作者","Author")} <strong>hf-wind</strong> · MIT</p><span className="mono">v0.1.0 · Rust / Tauri 2</span></div></div></Section>
      </>}
      </>}
      <footer className="main-footer"><span>WindDesk · hf-wind</span><span>{t('隐私优先，始终由你掌控。','Privacy first. Always in your control.')}</span></footer>
    </main>
  </div>
}
