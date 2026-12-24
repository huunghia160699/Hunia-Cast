import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Monitor, MonitorPlay, AppWindow as WindowIcon, RefreshCw, Search, Settings, CircleAlert, ArrowDownToLine, X, Plus, Film, ChevronDown, Upload, Maximize, Eye, Trash2, Play, Pause, Volume2 } from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ProjectionView } from './projection';
import { Soundboard } from './soundboard';
import { desktop, native, defaults, identity, type Display, type AppWindow, type Preferences, type UpdateConfiguration, type UpdateInfo, type ProjectionFrame, type ProjectionStatus, type VideoControl } from './native';
import './style.css';

const errorMessage = (e: unknown) => String(e);
const videoTime = (n: number) => Math.floor((Number.isFinite(n) ? n : 0) / 60) + ':' + String(Math.floor((Number.isFinite(n) ? n : 0) % 60)).padStart(2, '0');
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
  const [media, setMedia] = useState<{id: string; name: string; url: string; type: 'image' | 'video'; file?: File}[]>([]);
  const [selectedMedia, setSelectedMedia] = useState('');
  const [videoPicking, setVideoPicking] = useState(false);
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
  const [fit, setFit] = useState<'contain' | 'cover'>('contain');
  const mediaInput = useRef<HTMLInputElement>(null);
  const previewRef = useRef<HTMLDivElement>(null);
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
  async function controlVideo(action: VideoControl['action'], value?: number) {
    if (!liveVideo) return;
    try { await native.projectionVideoControl(liveVideo.revision, action, value); }
    catch (e) { setNotice(errorMessage(e)); }
  }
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
  const filteredMedia = media.filter(m => m.name.toLocaleLowerCase().includes(query.toLocaleLowerCase()));
  const outputName = chosenMedia?.name ?? chosenWindow?.title;
  function addMedia(files: FileList | File[]) {
    const items = Array.from(files).flatMap(file => {
      const type = file.type.startsWith('image/') || /\.(png|jpe?g|webp|gif|bmp)$/i.test(file.name) ? 'image' : null;
      if (!type) return [];
      const url = URL.createObjectURL(file); mediaUrls.current.add(url);
      return [{ id: crypto.randomUUID(), name: file.name, url, type: type as 'image' | 'video', file }];
    });
    if (items.length) { setMedia(prev => [...prev, ...items]); setSelectedMedia(items[0].id); setSelectedWindow(''); }
    if (items.length !== files.length) setNotice('Để chiếu video, dùng nút Thêm video để mở tệp gốc. Kéo thả hiện hỗ trợ ảnh.');
  }
  async function startProjection(kind: ProjectionFrame['kind']) {
    if (!chosenDisplay || projectionBusy) return;
    setProjectionBusy(true);
    setNotice('');
    try {
      let dataUrl: string | null = null;
      if (kind === 'image') {
        if (!chosenMedia || chosenMedia.type !== 'image' || !chosenMedia.file) throw new Error('Chọn ảnh để trình chiếu.');
        if (chosenMedia.file.size > 16 * 1024 * 1024) throw new Error('Ảnh quá lớn. Hãy chọn ảnh dưới 16 MB.');
        const file = chosenMedia.file;
        dataUrl = await new Promise<string>((resolve, reject) => {
          const reader = new FileReader();
          reader.onload = () => resolve(String(reader.result));
          reader.onerror = () => reject(new Error('Không đọc được ảnh.'));
          reader.readAsDataURL(file);
        });
      }
      if (kind === 'video') {
        if (!chosenMedia || chosenMedia.type !== 'video') throw new Error('Chọn video để trình chiếu.');
        previewVideoRef.current?.pause();
        dataUrl = chosenMedia.id;
      }
      await native.projectionStart(chosenDisplay.id, { kind, dataUrl, fit });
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
    if (item?.type === 'image') { URL.revokeObjectURL(item.url); mediaUrls.current.delete(item.url); }
    setMedia(prev => prev.filter(m => m.id !== id)); if (selectedMedia === id) setSelectedMedia('');
  }
  return <div className="shell">
    <header className="topbar">
      <div className="brand"><span className="brand-icon"><MonitorPlay size={20}/></span><h1>Hunia Cast</h1></div>
      <div className="header-actions">
        <div className="display-picker"><Monitor size={17}/><select aria-label="Máy chiếu" value={selectedDisplay} disabled={!displays.some(d => !d.primary)} onChange={e => setSelectedDisplay(e.target.value)}><option value="">Chưa kết nối máy chiếu</option>{displays.filter(d => !d.primary).map(d => <option key={d.id} value={d.id}>{d.name} · {d.width} × {d.height}</option>)}</select><ChevronDown size={14}/></div>
        <button className="icon-btn top-icon" title="Làm mới thiết bị" disabled={!desktop || refreshing} onClick={() => void refresh()}><RefreshCw size={18} className={refreshing ? 'spin' : ''}/></button>
        <button className="icon-btn top-icon" title="Cài đặt" aria-label="Cài đặt" onClick={() => setSettingsOpen(true)}><Settings size={19}/></button>
      </div>
    </header>
    <main>
      {notice && <div className="message" role="status"><CircleAlert size={16}/><span>{notice}</span><button className="icon-btn" aria-label="Đóng thông báo" onClick={() => setNotice('')}><X size={16}/></button></div>}
      {inventoryErrors.map(e => <div className="message error" key={e}>{e}</div>)}
      <div className="workspace">
        <section className={'panel sources' + (dragging ? ' drag-active' : '')} onDragOver={e => { e.preventDefault(); setDragging(true); }} onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragging(false); }} onDrop={e => { e.preventDefault(); setDragging(false); addMedia(e.dataTransfer.files); }}>
          <div className="panel-head"><div className="panel-title"><h2>Nguồn trình chiếu</h2></div><div className="source-tools"><button className="icon-btn add-source" title="Thêm ảnh" aria-label="Thêm ảnh" onClick={() => mediaInput.current?.click()}><Plus size={16}/></button><button className="icon-btn" title="Thêm video" aria-label="Thêm video" disabled={!desktop || videoPicking} onClick={() => void addVideo()}><Film size={17}/></button></div></div>
          <input hidden ref={mediaInput} type="file" multiple accept="image/*" onChange={e => { if (e.target.files) addMedia(e.target.files); e.target.value = ''; }}/>
          <div className="search"><Search size={16}/><input aria-label="Tìm nguồn" placeholder="Tìm ứng dụng hoặc nội dung" value={query} onChange={e => setQuery(e.target.value)}/>{query && <button className="icon-btn" aria-label="Xóa tìm kiếm" onClick={() => setQuery('')}><X size={14}/></button>}</div>
          <div className="media-section">
            <div className="group-label">Ảnh và video <span>{filteredMedia.length}</span></div>
            <div className="source-list">
              <div className="media-grid">
                {filteredMedia.map(m => <div className={'media-tile' + (m.id === selectedMedia ? ' selected' : '')} key={m.id}>
                  <button className="media-select" aria-pressed={m.id === selectedMedia} aria-label={'Chọn ' + m.name} title={m.name} onClick={() => { setSelectedMedia(m.id); setSelectedWindow(''); }}>
                    <span className="media-thumb">
                      {m.type === 'image' ? <img src={m.url} alt="" loading="lazy" decoding="async"/> : <video src={m.url} muted playsInline preload="metadata"/>}
                      {m.type === 'video' && <span className="media-type">Video</span>}
                    </span>
                    <span className="media-name">{m.name}</span>
                  </button>
                  <button className="icon-btn remove-media" title="Xóa nguồn" aria-label={'Xóa ' + m.name} onClick={() => removeMedia(m.id)}><Trash2 size={14}/></button>
                </div>)}
              </div>
              {query && !filteredMedia.length && <div className="empty-source">Không có ảnh hoặc video phù hợp.</div>}
              <div className="source-add-row"><button className="dropzone" onClick={() => mediaInput.current?.click()}><Upload size={14}/><span>{dragging ? 'Thả ảnh tại đây' : 'Thêm ảnh'}</span></button><button className="dropzone" disabled={!desktop || videoPicking} onClick={() => void addVideo()}><Film size={14}/><span>Thêm video</span></button></div>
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
          <div className="sources-footer"><span><i className={'dot ' + (desktop ? 'connected' : '')}/>{desktop ? 'Thiết bị cục bộ' : 'Chế độ xem frontend'}</span><span>{windows.length + media.length} nguồn</span></div>
        </section>
        <section className="panel output">
          <div className="panel-head"><div className="panel-title"><h2>Máy chiếu</h2></div><span className="output-status"><i className={'dot ' + (projection.ready ? 'connected' : '')}/>{projection.ready ? (projection.kind === 'black' ? 'Màn hình đen' : 'Đang trình chiếu') : projection.active ? 'Đang mở đầu ra…' : 'Chưa trình chiếu'}</span></div>
          <div className="preview-stage" ref={previewRef} style={{ '--preview-ratio': previewRatio } as React.CSSProperties}>
            <div className="preview-frame">
            {chosenMedia ? chosenMedia.type === 'image' ? <img className={'preview-media ' + fit} src={chosenMedia.url} alt={chosenMedia.name} onError={() => setNotice('Không thể đọc ảnh đã chọn.')}/> : <video ref={previewVideoRef} key={chosenMedia.id} className={'preview-media ' + fit} src={chosenMedia.url} muted playsInline controls={!isLiveVideoPreview} preload="auto" onError={() => setNotice('Không thể phát video đã chọn.')}/> : <div className="preview-empty"><div className="preview-icon">{chosenWindow ? <WindowIcon size={28} strokeWidth={1.5}/> : <MonitorPlay size={28} strokeWidth={1.5}/>}</div><strong>{chosenWindow ? chosenWindow.appName : 'Chưa chọn nguồn'}</strong><span>{chosenWindow ? chosenWindow.title : 'Chọn nội dung từ danh sách bên trái'}</span>{chosenWindow && <small>Đã chọn cửa sổ · Chưa thu hình</small>}</div>}
            {chosenMedia && <span className="preview-tag"><Eye size={12}/> Xem trước cục bộ</span>}
            </div>
          </div>
          <div className="output-controls"><div className="output-caption"><strong title={outputName}>{outputName ?? 'Chưa có nội dung'}</strong><small>{chosenDisplay ? chosenDisplay.name + ' · ' + chosenDisplay.width + ' × ' + chosenDisplay.height : 'Chưa kết nối màn hình phụ'}</small></div><button className="subtle fit-control" disabled={!chosenMedia} onClick={() => setFit(fit === 'contain' ? 'cover' : 'contain')} title="Đổi tỷ lệ ảnh xem trước">{fit === 'contain' ? 'Fit' : 'Fill'}</button><button className="icon-btn" aria-label="Xem trước toàn màn hình" title="Xem trước toàn màn hình điều khiển" disabled={!chosenMedia} onClick={() => { void previewRef.current?.requestFullscreen().catch(() => setNotice('Không mở được xem trước toàn màn hình.')); }}><Maximize size={17}/></button></div>
          <div className="projection-toolbar">
            <button className="primary" disabled={!desktop || !chosenDisplay || !chosenMedia || projectionBusy} onClick={() => void startProjection(chosenMedia?.type === 'video' ? 'video' : 'image')}><MonitorPlay size={16}/> {chosenMedia?.type === 'video' ? 'Chiếu video' : 'Chiếu ảnh'}</button>
            <button className="subtle" disabled={!desktop || !chosenDisplay || projectionBusy} onClick={() => void startProjection('test')}>Kiểm tra máy chiếu</button>
            <button className="subtle" disabled={!projection.active || projectionBusy || !chosenDisplay} onClick={() => void startProjection('black')}>Màn hình đen</button>
            <button className="stop-projection" disabled={!projection.active || projectionBusy} onClick={() => void stopProjection()}>Dừng</button>
          </div>
          {liveVideo && <div className="video-transport">
            <button className="icon-btn" title={liveVideo.paused ? 'Phát video' : 'Tạm dừng video'} aria-label={liveVideo.paused ? 'Phát video' : 'Tạm dừng video'} onClick={() => void controlVideo(liveVideo.paused ? 'play' : 'pause')}>{liveVideo.paused ? <Play size={16}/> : <Pause size={16}/>}</button>
            <span className="time">{videoTime(liveVideo.time)} / {videoTime(liveVideo.duration)}</span>
            <input className="seek" aria-label="Tua video đang chiếu" type="range" min={0} max={liveVideo.duration || 1} step={0.1} value={Math.min(liveVideo.time, liveVideo.duration || 1)} disabled={!liveVideo.duration} onChange={e => void controlVideo('seek', +e.target.value)}/>
            <Volume2 size={16}/><input className="volume" aria-label="Âm lượng video" type="range" min={0} max={100} value={Math.round(liveVideo.volume * 100)} onChange={e => void controlVideo('volume', +e.target.value / 100)}/><span className="volume-readout">{Math.round(liveVideo.volume * 100)}%</span>
          </div>}
          <div className="output-note"><CircleAlert size={14}/> Hỗ trợ ảnh, video và mẫu kiểm tra; chưa hỗ trợ chiếu cửa sổ.</div>
        </section>
      </div>
      <Soundboard notify={setNotice}/>
    </main>
    <footer><span><i className={'dot ' + (chosenDisplay ? 'connected' : '')}/>{chosenDisplay ? 'Màn hình phụ đã kết nối' : 'Chưa kết nối máy chiếu'} </span><span>Hunia Cast · {config?.version ?? '0.1.0-alpha.1'}</span></footer>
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




