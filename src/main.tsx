import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Monitor, MonitorPlay, AppWindow as WindowIcon, RefreshCw, Search, Settings, ChevronRight, Check, CircleAlert, ArrowDownToLine, Laptop, CircleHelp, Layers, X } from 'lucide-react';
import { desktop, native, defaults, identity, type Display, type AppWindow, type Preferences, type UpdateConfiguration, type UpdateInfo } from './native';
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
  const [page, setPage] = useState<'studio' | 'settings'>('studio');
  const [refreshing, setRefreshing] = useState(false);
  const [inventoryErrors, setInventoryErrors] = useState<string[]>([]);
  const [notice, setNotice] = useState('');
  const [config, setConfig] = useState<UpdateConfiguration | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [checking, setChecking] = useState(false);
  const autoChecked = useRef(false);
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

  const checkUpdate = useCallback(async (silent = false) => {
    if (!desktop || !config?.configured) return;
    setChecking(true);
    try {
      const result = await native.checkUpdate();
      setUpdate(result);
      if (!silent || result.available) setNotice(result.available ? 'Có bản cập nhật ' + result.version : 'Bạn đang dùng phiên bản mới nhất.');
    } catch (e) { setNotice('Cập nhật: ' + errorMessage(e)); }
    finally { setChecking(false); }
  }, [config?.configured]);
  useEffect(() => {
    if (prefsReady && prefs.autoCheckUpdates && config?.configured && !autoChecked.current) {
      autoChecked.current = true;
      void checkUpdate(true);
    }
  }, [prefsReady, prefs.autoCheckUpdates, config, checkUpdate]);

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
  function displayCard(d: Display, index: number) {
    const active = d.id === selectedDisplay;
    return <button className={'display-card ' + (active ? 'selected' : '')} key={d.id} disabled={d.primary} onClick={() => setSelectedDisplay(d.id)}>
      <div className="monitor-graphic">{d.primary ? <Laptop size={36}/> : <Monitor size={36}/>}<span>{index+1}</span></div>
      <div className="display-detail"><strong title={d.name}>{d.name}</strong><span>{d.width} × {d.height} · {Math.round(d.scaleFactor * 100)}%</span><span className="small">{d.primary ? 'Màn hình điều khiển' : 'Màn hình phụ'}</span></div>
      {active && <Check size={17} className="accent"/>}
    </button>;
  }
  return <div className="shell">
    <aside>
      <div className="brand"><span className="brand-icon"><MonitorPlay size={23}/></span><div><strong>Hunia Cast</strong><small>Presentation Studio</small></div></div>
      <nav>
        <button className={page === 'studio' ? 'active' : ''} onClick={() => setPage('studio')}><Layers size={17}/> Studio</button>
        <button className={page === 'settings' ? 'active' : ''} onClick={() => setPage('settings')}><Settings size={17}/> Cài đặt</button>
      </nav>
      <div className="sidebar-bottom"><CircleHelp size={16}/><div><strong>Alpha 0.1</strong><small>{config?.version ?? '0.1.0-alpha.1'}</small></div></div>
    </aside>
    <main>
      <header><div><div className="eyebrow">HUNIA CAST</div><h1>{page === 'studio' ? 'Studio' : 'Cài đặt'}</h1><p>{page === 'studio' ? 'Chọn nguồn và màn hình trình chiếu.' : 'Tùy chỉnh ứng dụng và quản lý cập nhật.'}</p></div>
        {page === 'studio' && <button className="secondary" onClick={() => void refresh()} disabled={!desktop || refreshing}><RefreshCw size={16} className={refreshing ? 'spin' : ''}/> Làm mới</button>}
      </header>
      {!desktop && <div className="message"><CircleAlert size={18}/> Chế độ xem frontend. Nhận diện thiết bị chỉ hoạt động khi chạy Hunia Cast bằng Tauri trên Windows.</div>}
      {notice && <div className="message" role="status"><CircleAlert size={17}/><span>{notice}</span><button className="icon-btn" aria-label="Đóng thông báo" onClick={() => setNotice('')}><X size={16}/></button></div>}
      {page === 'studio' ? <>
        {inventoryErrors.map(e => <div className="message error" key={e}>{e}</div>)}
        <section><div className="section-title"><h2><Monitor size={18}/> Màn hình</h2><span>{displays.length} thiết bị</span></div>
          {displays.length ? <div className="display-grid">{displays.map(displayCard)}</div> : <div className="empty compact"><Monitor size={26}/><span>{refreshing ? 'Đang nhận diện…' : 'Chưa tìm thấy màn hình.'}</span></div>}
        </section>
        <div className="studio-grid">
          <section className="sources"><div className="section-title"><h2><WindowIcon size={18}/> Ứng dụng đang mở</h2><span>{filtered.length}</span></div>
            <div className="search"><Search size={16}/><input aria-label="Tìm ứng dụng" placeholder="Tìm ứng dụng hoặc cửa sổ" value={query} onChange={e => setQuery(e.target.value)}/></div>
            <div className="window-list">{filtered.length ? filtered.map(w => <button key={identity(w)} className={'window-row ' + (identity(w) === selectedWindow ? 'selected' : '')} onClick={() => setSelectedWindow(identity(w))}>
              <span className="app-icon">{icons[identity(w)] ? <img src={icons[identity(w)]!} alt=""/> : <WindowIcon size={21}/>}</span><span className="window-info"><strong title={w.title}>{w.title}</strong><small>{w.appName}{w.minimized ? ' · Thu nhỏ' : ''}</small></span>{identity(w) === selectedWindow ? <Check size={17} className="accent"/> : <ChevronRight size={15}/>}
            </button>) : <div className="empty"><WindowIcon size={28}/><span>{query ? 'Không có kết quả phù hợp.' : 'Không có cửa sổ để hiển thị.'}</span></div>}</div>
          </section>
          <section className="output"><div className="section-title"><h2><MonitorPlay size={18}/> Đầu ra</h2><span className="status"><i/> Chưa trình chiếu</span></div>
            <div className="preview"><MonitorPlay size={45} strokeWidth={1.3}/><strong>{chosenWindow ? chosenWindow.appName : 'Chưa chọn nguồn'}</strong><small>{chosenWindow?.title ?? 'Chọn cửa sổ ứng dụng từ danh sách.'}</small></div>
            <div className="selection"><span>Nguồn</span><strong title={chosenWindow?.title}>{chosenWindow?.title ?? '—'}</strong></div>
            <div className="selection"><span>Đích</span><strong>{chosenDisplay?.name ?? 'Chưa có màn hình phụ'}</strong></div>
            <div className="phase-note"><CircleAlert size={16}/> Alpha 0.1 chỉ nhận diện và chọn nguồn. Trình chiếu trực tiếp sẽ được bổ sung trong Alpha 0.2.</div>
          </section>
        </div>
      </> : <>
        <section className="settings-panel"><div className="section-title"><h2>Cấu hình nhận diện</h2></div>
          <label className="setting-row"><div><strong>Hiện cửa sổ thu nhỏ</strong><small>Hiện trong danh sách lựa chọn nguồn.</small></div><input className="switch" type="checkbox" checked={prefs.showMinimized} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, showMinimized: e.target.checked})}/></label>
          <label className="setting-row"><div><strong>Tần suất làm mới</strong><small>Tự động cập nhật ứng dụng và màn hình.</small></div><select value={prefs.refreshSeconds} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, refreshSeconds: Number(e.target.value)})}>{[3,5,10,15,30,60].map(n => <option key={n} value={n}>{n} giây</option>)}</select></label>
        </section>
        <section className="settings-panel"><div className="section-title"><h2>Cập nhật phần mềm</h2><span>{config?.channel ?? 'alpha'}</span></div>
          <label className="setting-row"><div><strong>Kiểm tra bản mới khi mở</strong><small>Chỉ cài đặt sau khi bạn xác nhận.</small></div><input className="switch" type="checkbox" checked={prefs.autoCheckUpdates} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, autoCheckUpdates: e.target.checked})}/></label>
          <div className="setting-row"><div><strong>Phiên bản {config?.version ?? '0.1.0-alpha.1'}</strong><small>{config?.configured ? 'Kênh cập nhật alpha đã cấu hình' : 'Kênh cập nhật chưa được cấu hình trong bản build'}</small></div><button className="secondary" disabled={!config?.configured || checking} onClick={() => void checkUpdate()}><RefreshCw size={15}/> Kiểm tra</button></div>
          {update?.available && <div className="setting-row"><div><strong>Phiên bản {update.version}</strong><small>{update.notes}</small></div><button className="primary" disabled={checking} onClick={() => void install()}><ArrowDownToLine size={16}/> Cài đặt</button></div>}
        </section>
        <section className="settings-panel"><div className="section-title"><h2>Dữ liệu cục bộ</h2></div><p className="path">{logDir || 'Đường dẫn sẽ hiển thị khi mở ứng dụng desktop.'}</p></section>
      </>}
      <footer><span><i/> {desktop ? 'Desktop · Thiết bị cục bộ' : 'Frontend preview'}</span><span>Alpha 0.1 · Chưa phát nội dung ra màn hình ngoài</span></footer>
    </main>
  </div>;
}
createRoot(document.getElementById('root')!).render(<React.StrictMode><App/></React.StrictMode>);
