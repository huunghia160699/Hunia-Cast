import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Monitor, MonitorPlay, AppWindow as WindowIcon, RefreshCw, Search, Settings, CircleAlert, ArrowDownToLine, X, Plus, Film, ChevronDown, Upload, Maximize, Minimize, Trash2, Presentation } from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { Transport } from './transport';
import { WindowFeed } from './window-feed';
import { usePowerPoint, PptPreview, PptControls } from './ppt-controls';
import { ProjectionView } from './projection';
import { Soundboard } from './soundboard';
import { desktop, native, defaults, identity, type Display, type AppWindow, type Preferences, type UpdateConfiguration, type UpdateInfo, type ProjectionFrame, type ProjectionStatus, type VideoControl } from './native';
import './style.css';

const errorMessage = (e: unknown) => String(e);
function App() {
  const [displays, setDisplays] = useState<Display[]>([]);
  const [windows, setWindows] = useState<AppWindow[]>([]);
  const [icons, setIcons] = useState<Record<string, string | null>>({});
  const iconRequests = useRef(new Set<string>());
  const [prefs, setPrefs] = useState<Preferences>(defaults);
  const [prefsReady, setPrefsReady] = useState(false);
  const [savingPrefs, setSavingPrefs] = useState(false);
  const [selectedDisplay, setSelectedDisplay] = useState('');
  const [selectedWindow, setSelectedWindow] = useState('');
  const [query, setQuery] = useState('');
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [media, setMedia] = useState<{id: string; name: string; url: string; type: 'image' | 'video' | 'ppt'; file?: File}[]>([]);
  const [selectedMedia, setSelectedMedia] = useState('');
  const [videoPicking, setVideoPicking] = useState(false);
  const [videoVolume, setVideoVolume] = useState(100);
  const [localVideo, setLocalVideo] = useState({ time: 0, duration: 0, paused: true });
  const [projection, setProjection] = useState<ProjectionStatus>({ active: false, ready: false, displayId: null, kind: null });
  const [projectionBusy, setProjectionBusy] = useState(false);
  useEffect(() => {
    if (!desktop) return;
    let alive = true;
    const poll = async () => {
      try { const status = await native.projectionStatus(); if (alive) { setProjection(status); if (status.error) setNotice(status.error); } } catch { /* app shutting down */ }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 600);
    return () => { alive = false; clearInterval(timer); };
  }, []);
  const [dragging, setDragging] = useState(false);
  useEffect(() => {
    if (!desktop) return;
    let alive = true;
    const registrations = [
      listen<string[]>('media-dropped', async ({payload}) => {
        if (!alive) return;
        setDragging(false);
        const items = await Promise.allSettled(payload.map(path => native.importDropped(crypto.randomUUID(), path)));
        if (!alive) return;
        const accepted = items.flatMap(item => item.status === 'fulfilled' ? [{ ...item.value, type: item.value.kind }] : []);
        if (accepted.length) {
          setMedia(prev => [...prev, ...accepted]);
          setSelectedMedia(accepted[0].id); setSelectedWindow('');
        }
        if (accepted.length !== items.length) setNotice('Một số tệp không hỗ trợ hoặc không đọc được.');
      }),
      listen('tauri://drag-enter', () => setDragging(true)),
      listen('tauri://drag-leave', () => setDragging(false)),
      listen('tauri://drag-drop', () => setDragging(false)),
    ];
    return () => { alive = false; for (const sub of registrations) void sub.then(unlisten => unlisten()).catch(() => {}); };
  }, []);
  const [fit, setFit] = useState<'contain' | 'cover'>('contain');
  const mediaInput = useRef<HTMLInputElement>(null);
  const previewRef = useRef<HTMLDivElement>(null);
  const [controlFullscreen, setControlFullscreen] = useState(false);
  const fullscreenBusy = useRef(false);
  const toggleControlFullscreen = useCallback(async () => {
    if (fullscreenBusy.current) return;
    fullscreenBusy.current = true;
    try {
      if (desktop) {
        const control = getCurrentWindow();
        if (control.label !== 'main') return;
        const next = !(await control.isFullscreen());
        await control.setFullscreen(next);
        setControlFullscreen(next);
      } else if (document.fullscreenElement) {
        await document.exitFullscreen();
      } else {
        await document.documentElement.requestFullscreen();
      }
    } catch (e) { setNotice('Toàn màn hình: ' + errorMessage(e)); }
    finally { fullscreenBusy.current = false; }
  }, []);
  useEffect(() => {
    let active = true;
    const sync = () => {
      if (desktop) void getCurrentWindow().isFullscreen().then(value => {
        if (active) setControlFullscreen(value);
      }).catch(() => {});
      else setControlFullscreen(!!document.fullscreenElement);
    };
    sync();
    const resize = desktop ? getCurrentWindow().onResized(sync) : null;
    document.addEventListener('fullscreenchange', sync);
    return () => {
      active = false;
      document.removeEventListener('fullscreenchange', sync);
      if (resize) void resize.then(unlisten => unlisten()).catch(() => {});
    };
  }, []);
  useEffect(() => {
    const exit = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && controlFullscreen && !settingsOpen) {
        event.preventDefault();
        if (desktop) void toggleControlFullscreen();
      }
    };
    window.addEventListener('keydown', exit);
    return () => window.removeEventListener('keydown', exit);
  }, [controlFullscreen, settingsOpen, toggleControlFullscreen]);
  const previewVideoRef = useRef<HTMLVideoElement>(null);
  const mediaUrls = useRef(new Set<string>());
  useEffect(() => () => { for (const url of mediaUrls.current) URL.revokeObjectURL(url); mediaUrls.current.clear(); }, []);
  useEffect(() => {
    // Prevent an accidental drop outside the sources panel from navigating away.
    const prevent = (e: DragEvent) => { if (e.dataTransfer?.types.includes('Files')) e.preventDefault(); };
    window.addEventListener('dragover', prevent);
    window.addEventListener('drop', prevent);
    return () => { window.removeEventListener('dragover', prevent); window.removeEventListener('drop', prevent); };
  }, []);
  useEffect(() => {
    if (!settingsOpen) return;
    const close = (e: KeyboardEvent) => { if (e.key === 'Escape') setSettingsOpen(false); };
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [settingsOpen]);
  const [refreshing, setRefreshing] = useState(false);
  const [inventoryErrors, setInventoryErrors] = useState<string[]>([]);
  const [notice, setNotice] = useState('');
  const [config, setConfig] = useState<UpdateConfiguration | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const [logDir, setLogDir] = useState('');
  const busy = useRef(false);

  const refresh = useCallback(async () => {
    if (!desktop || busy.current) return;
    busy.current = true;
    setRefreshing(true);
    const errors: string[] = [];
    try {
      const results = await Promise.allSettled([native.displays(), native.windows()]);
      if (results[0].status === 'fulfilled') {
        const data = results[0].value;
        setDisplays(data);
        setSelectedDisplay(prev => data.some(d => d.id === prev && !d.primary) ? prev : data.find(d => !d.primary)?.id ?? '');
      } else { setDisplays([]); setSelectedDisplay(''); errors.push('Màn hình: ' + errorMessage(results[0].reason)); }
      if (results[1].status === 'fulfilled') {
        const data = results[1].value;
        const existing = new Set(data.map(identity));
        setWindows(data);
        setSelectedWindow(prev => existing.has(prev) ? prev : '');
        setIcons(prev => Object.fromEntries(Object.entries(prev).filter(([key]) => existing.has(key))));
        for (const key of iconRequests.current) if (!existing.has(key)) iconRequests.current.delete(key);
      } else { setWindows([]); setSelectedWindow(''); errors.push('Ứng dụng: ' + errorMessage(results[1].reason)); }
      setInventoryErrors(errors);
    } finally { busy.current = false; setRefreshing(false); }
  }, []);

  useEffect(() => {
    if (!desktop) return;
    void native.preferences().then(setPrefs).catch(e => setNotice(errorMessage(e))).finally(() => setPrefsReady(true));
    void native.updateConfiguration().then(setConfig).catch(e => setNotice(errorMessage(e)));
    void native.logDirectory().then(setLogDir).catch(e => setNotice(errorMessage(e)));
  }, []);
  useEffect(() => {
    void refresh();
    const interval = window.setInterval(() => void refresh(), prefs.refreshSeconds * 1000);
    return () => clearInterval(interval);
  }, [refresh, prefs.refreshSeconds]);

  const checkUpdate = useCallback(async () => {
    if (!desktop || !config?.configured || config.development) return;
    setChecking(true);
    try {
      const result = await native.checkUpdate();
      setUpdate(result);
      setNotice(result.available ? 'Có bản cập nhật ' + result.version : 'Bạn đang dùng phiên bản mới nhất.');
    } catch (e) { setNotice('Cập nhật: ' + errorMessage(e)); }
    finally { setChecking(false); }
  }, [config?.configured, config?.development]);
  // Cache one icon per window identity, with bounded concurrency.
  useEffect(() => {
    if (!desktop) return;
    const batch = windows.filter(w => !(identity(w) in icons) && !iconRequests.current.has(identity(w))).slice(0, 12);
    if (!batch.length) return;
    let cancelled = false;
    for (const w of batch) iconRequests.current.add(identity(w));
    void Promise.all(batch.map(async w => [identity(w), await native.icon(w.id, w.pid).catch(() => null)] as const))
      .then(values => {
        for (const w of batch) iconRequests.current.delete(identity(w));
        if (!cancelled) setIcons(prev => ({ ...prev, ...Object.fromEntries(values) }));
      });
    return () => { cancelled = true; for (const w of batch) iconRequests.current.delete(identity(w)); };
  }, [windows, icons]);

  async function savePrefs(next: Preferences) {
    if (!desktop) { setNotice('Mở ứng dụng Windows để lưu cấu hình.'); return; }
    setSavingPrefs(true);
    try { await native.save(next); setPrefs(next); setNotice('Đã lưu cấu hình.'); }
    catch (e) { setNotice('Không lưu được: ' + errorMessage(e)); }
    finally { setSavingPrefs(false); }
  }
  async function install() {
    if (!update?.version || !window.confirm('Cài bản cập nhật ' + update.version + '? Hunia Cast có thể đóng để cài đặt.')) return;
    setChecking(true);
    try { await native.installUpdate(update.version); }
    catch (e) { setNotice('Không thể cài cập nhật: ' + errorMessage(e)); }
    finally { setChecking(false); }
  }
  const filtered = windows.filter(w => (prefs.showMinimized || !w.minimized) && (w.title + ' ' + w.appName).toLocaleLowerCase().includes(query.toLocaleLowerCase()));
  const chosenWindow = windows.find(w => identity(w) === selectedWindow);
  const chosenDisplay = displays.find(d => d.id === selectedDisplay && !d.primary);
  const chosenMedia = media.find(m => m.id === selectedMedia);
  const ppt = usePowerPoint(chosenMedia?.type === 'ppt' ? chosenMedia.id : undefined, projection.kind === 'ppt' && projection.ready, setNotice);
  useEffect(() => {
    if (chosenMedia?.type !== 'ppt' || ppt.index !== 1 || !ppt.slide || chosenMedia.url) return;
    const url = ppt.slide.url;
    setMedia(prev => prev.map(m => m.id === chosenMedia.id ? {...m,url} : m));
  },[chosenMedia?.id,chosenMedia?.type,chosenMedia?.url,ppt.index,ppt.slide]);
  useEffect(() => {
    if (!ppt.active || settingsOpen) return;
    const key = (event: KeyboardEvent) => {
      if (event.altKey || event.ctrlKey || event.metaKey || event.target instanceof HTMLInputElement ||
          event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLSelectElement ||
          (event.target instanceof HTMLElement && event.target.isContentEditable)) return;
      if (['ArrowRight','PageDown','ArrowLeft','PageUp'].includes(event.key)) {
        event.preventDefault();
        void ppt.navigate(['ArrowRight','PageDown'].includes(event.key) ? 'next' : 'previous');
      }
    };
    window.addEventListener('keydown',key);
    return () => window.removeEventListener('keydown',key);
  },[ppt.active,ppt.index,ppt.navigate,settingsOpen]);
  const [windowCapture, setWindowCapture] = useState<{ selection: string; token: string } | null>(null);
  const [windowCaptureReady, setWindowCaptureReady] = useState(false);
  const [windowCaptureError, setWindowCaptureError] = useState('');
  const [captureRetry, setCaptureRetry] = useState(0);
  const captureId = chosenWindow?.id;
  const capturePid = chosenWindow?.pid;
  const captureMinimized = chosenWindow?.minimized;
  useEffect(() => {
    let cancelled = false;
    setWindowCapture(null);
    setWindowCaptureReady(false);
    setWindowCaptureError('');
    if (!desktop || !captureId || !capturePid) return;
    if (captureMinimized) { setWindowCaptureError('Hãy khôi phục cửa sổ đang thu nhỏ.'); return; }
    const token = crypto.randomUUID();
    void native.captureStart(token, captureId, capturePid).then(() => {
      if (!cancelled) setWindowCapture({ selection: selectedWindow, token });
    }).catch(error => { if (!cancelled) setWindowCaptureError(String(error)); });
    return () => { cancelled = true; };
  }, [captureId, capturePid, captureMinimized, selectedWindow, captureRetry]);
  const captureToken = windowCapture?.selection === selectedWindow ? windowCapture?.token : undefined;

  const previewRatio = chosenDisplay && chosenDisplay.width > 0 && chosenDisplay.height > 0
    ? chosenDisplay.width / chosenDisplay.height : 16 / 9;
  const liveVideo = projection.ready && projection.kind === 'video' ? projection.video : null;
  const isLiveVideoPreview = !!(liveVideo && chosenMedia?.type === 'video' && projection.videoUrl === chosenMedia.url);
  useEffect(() => { if (!isLiveVideoPreview) previewVideoRef.current?.pause(); }, [isLiveVideoPreview, chosenMedia?.id]);
  useEffect(() => {
    const video = previewVideoRef.current;
    if (!video || !isLiveVideoPreview || !liveVideo || video.readyState < 1) return;
    if (Math.abs(video.currentTime - liveVideo.time) > .5) video.currentTime = liveVideo.time;
    if (liveVideo.paused || liveVideo.ended) video.pause();
    else if (video.paused) void video.play().catch(() => {});
  }, [liveVideo, isLiveVideoPreview]);
  useEffect(() => {
    setLocalVideo({ time: 0, duration: 0, paused: true });
  }, [chosenMedia?.id]);
  useEffect(() => {
    if (previewVideoRef.current) previewVideoRef.current.volume = videoVolume / 100;
  }, [videoVolume, chosenMedia?.id]);
  const liveRevision = liveVideo?.revision;
  useEffect(() => {
    if (liveRevision === undefined) return;
    // A UI slider must not be driven by the slow status poll. Send the
    // requested value with the live revision, and keep it on the slider.
    void native.projectionVideoControl(liveRevision, 'volume', videoVolume / 100).catch(e => setNotice(errorMessage(e)));
  }, [liveRevision, videoVolume]);
  function readPreview(video: HTMLVideoElement) {
    setLocalVideo({ time: video.currentTime || 0, duration: Number.isFinite(video.duration) ? video.duration : 0, paused: video.paused });
  }
  async function controlVideo(action: VideoControl['action'], value?: number) {
    try {
      if (liveVideo) await native.projectionVideoControl(liveVideo.revision, action, value);
      else if (chosenMedia?.type === 'video' && previewVideoRef.current) {
        const video = previewVideoRef.current;
        if (action === 'play') { if (video.ended) video.currentTime = 0; await video.play(); }
        if (action === 'pause') video.pause();
        if (action === 'seek' && Number.isFinite(video.duration)) video.currentTime = Math.min(value ?? 0, video.duration);
        readPreview(video);
      }
    } catch (e) { setNotice(errorMessage(e)); }
  }
  const transportVideo = liveVideo ?? localVideo;
  async function addVideo() {
    if (!desktop || videoPicking) return;
    setVideoPicking(true);
    try {
      const source = await native.videoPick(crypto.randomUUID());
      if (!source) return;
      setMedia(prev => [...prev, { ...source, type: 'video' }]);
      setSelectedMedia(source.id); setSelectedWindow('');
    } catch (e) { setNotice(errorMessage(e)); }
    finally { setVideoPicking(false); }
  }
  async function addPpt() {
    if (!desktop || videoPicking) return;
    setVideoPicking(true);
    try {
      const source = await native.pptPick(crypto.randomUUID());
      if (!source) return;
      setMedia(prev => [...prev, { ...source, type: 'ppt' }]);
      setSelectedMedia(source.id); setSelectedWindow('');
    } catch (e) { setNotice(errorMessage(e)); }
    finally { setVideoPicking(false); }
  }
  const filteredMedia = media.filter(m => m.name.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
  function addMedia(files: FileList | File[]) {
    const items = Array.from(files).flatMap(file => {
      const type = file.type.startsWith('image/') || /\.(png|jpe?g|webp|gif|bmp)$/i.test(file.name) ? 'image' : null;
      if (!type) return [];
      const url = URL.createObjectURL(file); mediaUrls.current.add(url);
      return [{ id: crypto.randomUUID(), name: file.name, url, type: type as 'image' | 'video', file }];
    });
    if (items.length) { setMedia(prev => [...prev, ...items]); setSelectedMedia(items[0].id); setSelectedWindow(''); }
    if (items.length !== files.length) setNotice('Chọn ảnh, hoặc kéo video từ File Explorer vào ứng dụng.');
  }
  async function startProjection(kind: ProjectionFrame['kind'], pptNative = true) {
    if (!chosenDisplay || projectionBusy) return;
    setProjectionBusy(true);
    setNotice('');
    try {
      let dataUrl: string | null = null;
      if (kind === 'image') {
        if (!chosenMedia || chosenMedia.type !== 'image') throw new Error('Chọn ảnh để trình chiếu.');
        if (chosenMedia.url.startsWith('data:image/')) dataUrl = chosenMedia.url;
        else {
        if (!chosenMedia.file || chosenMedia.file.size > 16 * 1024 * 1024) throw new Error('Ảnh quá lớn hoặc không đọc được.');
        const file = chosenMedia.file;
        dataUrl = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result));
          reader.onerror = () => reject(new Error('Không đọc được ảnh.'));
          reader.readAsDataURL(file);
        });
        }
      }
      if (kind === 'ppt') {
        if (!chosenMedia || chosenMedia.type !== 'ppt' || !ppt.count || ppt.index < 1 || ppt.index > ppt.count) throw new Error('Chờ PowerPoint tải slide.');
        dataUrl = chosenMedia.id;
      }
      if (kind === 'window') {
        if (!captureToken || !windowCaptureReady) throw new Error('Chưa nhận được hình ảnh cửa sổ.');
        dataUrl = captureToken;
      }
      if (kind === 'video') {
        if (!chosenMedia || chosenMedia.type !== 'video') throw new Error('Chọn video để trình chiếu.');
        previewVideoRef.current?.pause();
        dataUrl = chosenMedia.id;
      }
      await native.projectionStart(chosenDisplay.id, { kind, dataUrl, fit, volume: kind === 'video' ? videoVolume / 100 : undefined, slide: kind === 'ppt' ? ppt.index : undefined, pptNative: kind === 'ppt' && pptNative });
      const status = await native.projectionStatus();
      setProjection(status);
      if (status.error) setNotice(status.error);
    } catch (e) { setNotice('Trình chiếu: ' + errorMessage(e)); }
    finally { setProjectionBusy(false); }
  }
  async function stopProjection() {
    setProjectionBusy(true);
    try { await native.projectionStop(); setProjection(await native.projectionStatus()); }
    catch (e) { setNotice(errorMessage(e)); }
    finally { setProjectionBusy(false); }
  }
  function removeMedia(id: string) {
    const item = media.find(m => m.id === id);
    if (item?.url.startsWith('blob:')) { URL.revokeObjectURL(item.url); mediaUrls.current.delete(item.url); }
    setMedia(prev => prev.filter(m => m.id !== id)); if (selectedMedia === id) setSelectedMedia('');
  }
  return <div className="shell">
    <main>
      {notice && <div className="message" role="status"><CircleAlert size={16}/><span>{notice}</span><button className="icon-btn" aria-label="Đóng thông báo" onClick={() => setNotice('')}><X size={16}/></button></div>}
      {inventoryErrors.map(e => <div className="message error" key={e}>{e}</div>)}
      <div className="workspace">
        <section className={'panel sources' + (dragging ? ' drag-active' : '')} onDragOver={e => { e.preventDefault(); setDragging(true); }} onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragging(false); }} onDrop={e => { e.preventDefault(); setDragging(false); if (!desktop) addMedia(e.dataTransfer.files); }}>
          <div className="panel-head"><div className="panel-title"><h2>Nguồn trình chiếu</h2></div><div className="source-tools"><button className="icon-btn add-source" title="Thêm ảnh" aria-label="Thêm ảnh" onClick={() => mediaInput.current?.click()}><Plus size={16}/></button><button className="icon-btn" title="Thêm video" aria-label="Thêm video" disabled={!desktop || videoPicking} onClick={() => void addVideo()}><Film size={17}/></button><button className="icon-btn" title="Thêm PowerPoint" aria-label="Thêm PowerPoint" disabled={!desktop || videoPicking} onClick={()=>void addPpt()}><Presentation size={17}/></button></div></div>
          <input hidden ref={mediaInput} type="file" multiple accept="image/*" onChange={e => { if (e.target.files) addMedia(e.target.files); e.target.value = ''; }}/>
          <div className="search"><Search size={16}/><input aria-label="Tìm nguồn" placeholder="Tìm ứng dụng hoặc nội dung" value={query} onChange={e => setQuery(e.target.value)}/>{query && <button className="icon-btn" aria-label="Xóa tìm kiếm" onClick={() => setQuery('')}><X size={14}/></button>}</div>
          <div className="media-section">
            <div className="group-label">Tệp trình chiếu <span>{filteredMedia.length}</span></div>
            <div className="source-list">
              <div className="media-grid">
                {filteredMedia.map(m => <div className={'media-tile' + (m.id === selectedMedia ? ' selected' : '')} key={m.id}>
                  <button className="media-select" aria-pressed={m.id === selectedMedia} aria-label={'Chọn ' + m.name} title={m.name} onClick={() => { setSelectedMedia(m.id); setSelectedWindow(''); }}>
                    <span className="media-thumb">
                      {m.type === 'image' ? <img src={m.url} alt="" loading="lazy" decoding="async"/> : m.type === 'ppt' ? m.url ? <img src={m.url} alt="" loading="lazy"/> : <Presentation size={30} color="#e58b61"/> : <video src={m.url} muted playsInline preload="metadata"/>}
                      {m.type !== 'image' && <span className="media-type">{m.type === 'ppt' ? 'PowerPoint' : 'Video'}</span>}
                    </span>
                    <span className="media-name">{m.name}</span>
                  </button>
                  <button className="icon-btn remove-media" title="Xóa nguồn" aria-label={'Xóa ' + m.name} onClick={() => removeMedia(m.id)}><Trash2 size={14}/></button>
                </div>)}
              </div>
              {query && !filteredMedia.length && <div className="empty-source">Không có tệp trình chiếu phù hợp.</div>}
              <div className="source-add-row"><button className="dropzone" onClick={() => mediaInput.current?.click()}><Upload size={14}/><span>{dragging ? 'Thả tệp tại đây' : 'Thêm ảnh'}</span></button><button className="dropzone" disabled={!desktop || videoPicking} onClick={() => void addVideo()}><Film size={14}/><span>Thêm video</span></button><button className="dropzone" disabled={!desktop || videoPicking} onClick={()=>void addPpt()}><Presentation size={14}/><span>PPT</span></button></div>
            </div>
          </div>
          <div className="applications-section">
            <div className="group-label">Ứng dụng đang mở <span>{filtered.length}</span></div>
            {filtered.length ? <div className="app-grid" aria-label="Danh sách cửa sổ đang mở">
              {filtered.map(w => <button key={identity(w)} className={'app-tile' + (identity(w) === selectedWindow ? ' selected' : '')}
                aria-pressed={identity(w) === selectedWindow} aria-label={w.title + ' · ' + w.appName + (w.minimized ? ' · Thu nhỏ' : '')}
                title={w.title + ' · ' + w.appName + (w.minimized ? ' · Thu nhỏ' : '')}
                onClick={() => { setSelectedWindow(identity(w)); setSelectedMedia(''); }}>
                <span className="app-icon">{icons[identity(w)] ? <img src={icons[identity(w)]!} alt=""/> : <WindowIcon size={22}/>}</span>
              </button>)}
            </div> : <div className="empty-source">{!desktop ? 'Mở Hunia Cast trên Windows để xem ứng dụng.' : refreshing ? 'Đang nhận diện ứng dụng…' : query ? 'Không có kết quả.' : 'Chưa có cửa sổ ứng dụng.'}</div>}
          </div>

        </section>
        <section className="control-column">
          <section className="panel output">
          <div className="output-device-bar">      <div className="header-actions">
        <div className="display-picker"><Monitor size={17}/><select aria-label="Máy chiếu" value={selectedDisplay} disabled={!displays.some(d => !d.primary)} onChange={e => setSelectedDisplay(e.target.value)}><option value="">Chưa kết nối máy chiếu</option>{displays.filter(d => !d.primary).map(d => <option key={d.id} value={d.id}>{d.name} · {d.width} × {d.height}</option>)}</select><ChevronDown size={14}/></div>
        <button className="icon-btn top-icon" title="Làm mới thiết bị" disabled={!desktop || refreshing} onClick={() => void refresh()}><RefreshCw size={18} className={refreshing ? 'spin' : ''}/></button>
        <button className="icon-btn top-icon" title={controlFullscreen ? 'Thoát toàn màn hình (Esc)' : 'Toàn màn hình điều khiển'} aria-label={controlFullscreen ? 'Thoát toàn màn hình' : 'Toàn màn hình điều khiển'} aria-pressed={controlFullscreen} onClick={() => void toggleControlFullscreen()}>{controlFullscreen ? <Minimize size={17}/> : <Maximize size={17}/>}</button>
        <button className="icon-btn top-icon" title="Cài đặt" aria-label="Cài đặt" onClick={() => setSettingsOpen(true)}><Settings size={19}/></button>
      </div>
          </div>
          <div className="preview-stage" ref={previewRef} style={{ '--preview-ratio': previewRatio } as React.CSSProperties}>
            <div className="preview-frame">
            {chosenMedia ? chosenMedia.type === 'ppt' ? <PptPreview ppt={ppt} fit={fit}/> : chosenMedia.type === 'image' ? <img className={'preview-media ' + fit} src={chosenMedia.url} alt={chosenMedia.name} onError={() => setNotice('Không thể đọc ảnh đã chọn.')}/> : <video ref={previewVideoRef} key={chosenMedia.id} className={'preview-media ' + fit} src={chosenMedia.url} muted={!!liveVideo} playsInline preload="auto" onTimeUpdate={e => readPreview(e.currentTarget)} onLoadedMetadata={e => readPreview(e.currentTarget)} onPlay={e => readPreview(e.currentTarget)} onPause={e => readPreview(e.currentTarget)} onEnded={e => readPreview(e.currentTarget)} onError={() => setNotice('Không thể phát video đã chọn.')}/> : chosenWindow && captureToken ? <WindowFeed key={captureToken} token={captureToken} fit={fit} preview slowPreview={projection.ready && projection.kind === 'window'} onReady={() => setWindowCaptureReady(true)} onUnavailable={() => setWindowCaptureReady(false)}/> : <div className="preview-empty"><div className="preview-icon">{chosenWindow ? <WindowIcon size={28} strokeWidth={1.5}/> : <MonitorPlay size={28} strokeWidth={1.5}/>}</div><strong>{chosenWindow ? chosenWindow.appName : 'Chưa chọn nguồn'}</strong><span>{chosenWindow ? chosenWindow.title : 'Chọn nội dung từ danh sách bên trái'}</span>{chosenWindow && <small>{windowCaptureError || 'Đang kết nối cửa sổ…'}</small>}{chosenWindow && windowCaptureError && !captureMinimized && <button className="subtle" onClick={() => setCaptureRetry(n => n + 1)}>Thử lại</button>}</div>}
            </div>
          </div>
          <div className="projection-toolbar">
            <button className="primary" disabled={!desktop || !chosenDisplay || (!chosenMedia && (!captureToken || !windowCaptureReady)) || (chosenMedia?.type === 'ppt' && (!ppt.count || ppt.index < 1 || ppt.index > ppt.count)) || projectionBusy} onClick={() => void startProjection(chosenWindow ? 'window' : chosenMedia?.type === 'ppt' ? 'ppt' : chosenMedia?.type === 'video' ? 'video' : 'image')}><MonitorPlay size={16}/> {chosenWindow ? 'Chiếu ứng dụng' : chosenMedia?.type === 'ppt' ? 'Chiếu PPT' : chosenMedia?.type === 'video' ? 'Chiếu video' : 'Chiếu ảnh'}</button>
            {chosenMedia?.type === 'ppt' && <button className="subtle" title="Chỉ dùng khi cần chiếu ảnh slide, không có animation hoặc video nhúng" disabled={!desktop || !chosenDisplay || !ppt.count || projectionBusy} onClick={() => void startProjection('ppt',false)}>Slide tĩnh</button>}
            <button className="subtle" disabled={!desktop || !chosenDisplay || projectionBusy} onClick={() => void startProjection('test')}>Kiểm tra</button>
            <button className="subtle" disabled={!projection.active || projectionBusy || !chosenDisplay} onClick={() => void startProjection('black')}>Màn hình đen</button>
            <button className="stop-projection" disabled={!projection.active || projectionBusy} onClick={() => void stopProjection()}>Dừng</button>
            <span className="toolbar-spacer"/>
            <button className="subtle fit-control" disabled={(!chosenMedia && !chosenWindow) || chosenMedia?.type === 'ppt'} onClick={() => setFit(fit === 'contain' ? 'cover' : 'contain')} title="Đổi tỷ lệ nội dung">{fit === 'contain' ? 'Fit' : 'Fill'}</button>
          </div>
          {chosenMedia?.type === 'ppt' && <PptControls key={chosenMedia.id} id={chosenMedia.id} ppt={ppt}/>}
          </section>
          <div className="playback-stack">
            <Transport label="Video" name={liveVideo ? media.find(m => m.url === projection.videoUrl)?.name : chosenMedia?.name}
              enabled={!!liveVideo || chosenMedia?.type === 'video'} playing={!transportVideo.paused}
              time={transportVideo.time} duration={transportVideo.duration} volume={videoVolume}
              onPlay={() => void controlVideo(transportVideo.paused ? 'play' : 'pause')}
              onStop={() => void (async () => { await controlVideo('pause'); await controlVideo('seek', 0); })()}
              onSeek={value => void controlVideo('seek', value)} onVolume={setVideoVolume}/>
            <Soundboard notify={setNotice}/>
          </div>
        </section>
      </div>
    </main>
    {settingsOpen && <div className="modal-backdrop" onClick={() => setSettingsOpen(false)}><section className="settings-dialog" role="dialog" aria-modal="true" aria-label="Cài đặt" onClick={e => e.stopPropagation()}>
      <div className="panel-head"><div className="panel-title"><Settings size={19}/><h2>Cài đặt</h2></div><button className="icon-btn" aria-label="Đóng cài đặt" onClick={() => setSettingsOpen(false)}><X size={20}/></button></div>
      <label className="setting-row"><div><strong>Hiện cửa sổ thu nhỏ</strong><small>Hiện trong danh sách lựa chọn nguồn.</small></div><input className="switch" type="checkbox" checked={prefs.showMinimized} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, showMinimized: e.target.checked})}/></label>
      <label className="setting-row"><div><strong>Tần suất làm mới</strong><small>Tự động cập nhật ứng dụng và màn hình.</small></div><select value={prefs.refreshSeconds} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, refreshSeconds: Number(e.target.value)})}>{[3,5,10,15,30,60].map(n => <option key={n} value={n}>{n} giây</option>)}</select></label>
      <div className="setting-row"><div><strong>Phiên bản {config?.version ?? '0.1.0-alpha.1'}</strong><small>{config?.development ? 'Bản dev · đồng bộ mã nguồn qua GitHub' : config?.configured ? 'Cập nhật thủ công' : 'Kênh cập nhật chưa cấu hình'}</small></div>{!config?.development && <button className="subtle" disabled={!config?.configured || checking} onClick={() => void checkUpdate()}><RefreshCw size={15}/> Kiểm tra cập nhật</button>}</div>
      {!config?.development && update?.available && <div className="setting-row"><div><strong>Phiên bản {update.version}</strong><small>{update.notes}</small></div><button className="primary" disabled={checking} onClick={() => void install()}><ArrowDownToLine size={16}/> Cài đặt</button></div>}
      <div className="setting-row"><div><strong>Dữ liệu cục bộ</strong><small className="path">{logDir || 'Chỉ có trên ứng dụng desktop.'}</small></div></div>
    </section></div>}
  </div>;
}
createRoot(document.getElementById('root')!).render(<React.StrictMode>{desktop && getCurrentWindow().label === 'projection' ? <ProjectionView/> : <App/>}</React.StrictMode>);





