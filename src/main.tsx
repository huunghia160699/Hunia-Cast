import React, { useCallback, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Monitor, MonitorPlay, AppWindow as WindowIcon, RefreshCw, Search, Settings, CircleAlert, ArrowDownToLine, X, Plus, ChevronDown, Maximize, Minimize, Save, FolderOpen, MousePointer2 } from 'lucide-react';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { listen } from '@tauri-apps/api/event';
import { Transport } from './transport';
import { WindowFeed } from './window-feed';
import { usePowerPoint, PptPreview, PptControls } from './ppt-controls';
import { ProjectionView } from './projection';
import { Soundboard, initialSounds, type Sound, type SoundControls } from './soundboard';
import { routeMedia } from './audio-routing';
import { CompactMixer } from './compact-mixer';
import { defaultMixer, effectiveGain, restoreMixer, type MixerState, type MixChannel } from './mixer-bus';
import { useWebsiteInteraction } from './website-interaction';
import { Scenario } from './scenario';
import { LiveOutput } from './live-output';
import type { Cue } from './scenario-order';
import { desktop, native, defaults, identity, type Display, type AppWindow, type Preferences, type UpdateConfiguration, type UpdateInfo, type ProjectionFrame, type ProjectionStatus, type VideoControl, type DroppedSource } from './native';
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
  const [media, setMedia] = useState<Cue[]>([]);
  const [selectedMedia, setSelectedMedia] = useState('');
  const [sounds,setSounds]=useState<Sound[]>(initialSounds);
  const soundControls=useRef<SoundControls>(null);
  const [mix,setMix]=useState<MixerState>(defaultMixer);
  const [advancedMixer,setAdvancedMixer]=useState(false);
  const [interactionId,setInteractionId]=useState<string|null>(null);
  const masterMuted=mix.muted.master;
  const setMasterMuted=(value:boolean)=>setMix(prev=>({...prev,muted:{...prev.muted,master:value}}));
  const setMixLevel=(id:MixChannel,value:number)=>setMix(prev=>({...prev,levels:{...prev.levels,[id]:value}}));
  const toggleMixMute=(id:MixChannel)=>setMix(prev=>({...prev,muted:{...prev.muted,[id]:!prev.muted[id]}}));
  const videoVolume=mix.levels.video;
  const setVideoVolume=(value:number)=>setMixLevel('video',value);
  const videoGain=effectiveGain(mix,'video');
  const [sinkId,setSinkId]=useState('');
  const [webEntry,setWebEntry]=useState(false);
  const [webUrl,setWebUrl]=useState('');
  const [pdf,setPdf]=useState<{id:string;page:number;count:number;url:string|null;error?:string}|null>(null);
  const [livePdf,setLivePdf]=useState<{cue:Cue;page:number;count:number}|null>(null);
  const [sourceCapture,setSourceCapture]=useState<{id:string;token:string;ready:boolean;failed?:boolean}|null>(null);
  const sourceSelection=useRef('');
  sourceSelection.current=selectedMedia;
  const [openingSource,setOpeningSource]=useState(false);
  const [videoPicking, setVideoPicking] = useState(false);
  const [scenarioLoading,setScenarioLoading]=useState(desktop);
  const [scenarioAutosave,setScenarioAutosave]=useState(false);
  const scenarioLoadingRef=useRef(desktop);
  const scenarioStarted=useRef(false);
  const importBusy=useRef(false);
  const saveTail=useRef<Promise<void>>(Promise.resolve());
  const autoSaveTimer=useRef<number|null>(null);
  const closeAction=useRef<()=>Promise<boolean>>(async()=>true);
  const closing=useRef(false);
  const [localVideo, setLocalVideo] = useState({ time: 0, duration: 0, paused: true });
  const [projection, setProjection] = useState<ProjectionStatus>({ active: false, ready: false, displayId: null, kind: null });
  const [projectionBusy, setProjectionBusy] = useState(false);
  useEffect(() => {
    if (!desktop) return;
    let alive = true, polling = false;
    const poll = async () => {
      if (polling) return; polling = true;
      try { const status = await native.projectionStatus(); if (alive) { setProjection(status); if (status.error) setNotice(status.error); } } catch { /* app shutting down */ } finally { polling = false; }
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
        if(scenarioLoadingRef.current||importBusy.current){setNotice('Đang nhập hoặc khôi phục kịch bản. Vui lòng kéo thả lại sau.');return;}
        importBusy.current=true;setVideoPicking(true);
        const imported:DroppedSource[]=[];const errors:string[]=[];
        try{
          // Copy sequentially so several large videos do not saturate the disk.
          for(const path of payload){
            try{imported.push(await native.importDropped(crypto.randomUUID(),path));}
            catch(e){errors.push(String(e));}
          }
          if (!alive) return;
          const accepted = imported.filter(isVisualSource).map(source=>({...source,type:source.kind}));
          addDroppedAudio(imported);
          if (accepted.length) {
            setMedia(prev => [...prev, ...accepted]);
            setSelectedMedia(accepted[0].id); setSelectedWindow('');
          }
          if(errors.length)setNotice('Không nhập được '+errors.length+' tệp: '+errors[0]);
          else if(imported.length)setNotice('');
        }finally{importBusy.current=false;if(alive)setVideoPicking(false);}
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
  const interactiveFrame=useRef<HTMLDivElement>(null);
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
  const assetId=chosenMedia?.sourceId??chosenMedia?.id;
  useEffect(()=>{
    setPdf(null);
    if(chosenMedia?.type!=='pdf'||!assetId||chosenMedia.missing)return;
    let alive=true;void native.pdfPage(assetId,1).then(p=>{if(alive)setPdf({id:chosenMedia.id,page:1,count:p.count,url:p.url});}).catch(e=>{if(alive)setPdf({id:chosenMedia.id,page:1,count:0,url:null,error:String(e)});});
    return()=>{alive=false;};
  },[chosenMedia?.id,assetId,chosenMedia?.type]);
  function isVisualSource(source:DroppedSource):source is DroppedSource & {kind:Exclude<DroppedSource['kind'],'audio'>}{return source.kind!=='audio';}
  function addDroppedAudio(sources:DroppedSource[]){const audio=sources.filter(s=>s.kind==='audio');if(audio.length)setSounds(prev=>[...prev,...audio.map(s=>({id:s.id,sourceId:s.id,name:s.name.replace(/\.[^.]+$/,''),fileName:s.name,url:s.url,volume:75,loop:false,fadeIn:0,fadeOut:0}))]);}
  async function openSelectedSource(){
    if(!chosenMedia||chosenMedia.missing||openingSource||!desktop||scenarioLoading)return;
    const cue=chosenMedia;const token=crypto.randomUUID();setOpeningSource(true);setSourceCapture(null);
    try{
      if(cue.type==='website')await native.websiteOpen(cue.id,cue.url,token);
      else if(cue.type==='shortcut'){
        const name=await native.shortcutLaunch(cue.sourceId??cue.id);
        let found:AppWindow|undefined;
        for(let n=0;n<15;n++){
          await new Promise(r=>setTimeout(r,600));
          if(sourceSelection.current!==cue.id)return;
          const list=await native.windows();setWindows(list);
          const matches=list.filter(w=>!w.minimized&&name&&w.appName.toLowerCase()===name.toLowerCase());
          if(matches.length===1){found=matches[0];break;}
          if(matches.length>1){setNotice('Có nhiều cửa sổ ứng dụng. Hãy chọn đúng cửa sổ trong danh sách.');return;}
        }
        if(!found){setNotice('Đã mở shortcut. Hãy chọn cửa sổ ứng dụng từ danh sách.');return;}
        await native.captureStart(token,found.id,found.pid);
      }else return;
      if(sourceSelection.current===cue.id){setSourceCapture({id:cue.id,token,ready:false});if(cue.type==='website'&&!projection.active)setInteractionId(cue.id);}
    }catch(e){setNotice(String(e));}finally{setOpeningSource(false);}
  }
  function addWebsite(){
    try{const url=new URL(webUrl.includes('://')?webUrl:'https://'+webUrl);if(!['http:','https:'].includes(url.protocol)||!url.hostname||url.username||url.password)throw new Error('Chỉ hỗ trợ địa chỉ HTTP/HTTPS.');
      const cue:Cue={id:crypto.randomUUID(),name:url.hostname,url:url.href,type:'website'};setMedia(prev=>[...prev,cue]);setSelectedMedia(cue.id);setSelectedWindow('');setWebEntry(false);setWebUrl('');
    }catch(e){setNotice(String(e));}
  }
  function scenarioIds(){
    return [...new Set([...media.filter(m=>m.type!=='website').map(m=>m.sourceId??m.id),...sounds.flatMap(s=>s.sourceId?[s.sourceId]:[])])];
  }
  function clearAutosave(){
    if(autoSaveTimer.current!==null){window.clearTimeout(autoSaveTimer.current);autoSaveTimer.current=null;}
  }
  async function saveScenario(manual=true){
    if(!desktop){if(manual)setNotice('Lưu kịch bản yêu cầu ứng dụng Windows.');return false;}
    if(scenarioLoadingRef.current)return false;
    if(manual&&!scenarioAutosave&&!window.confirm('Lưu kịch bản hiện tại thay cho bản đã lưu không mở được?'))return false;
    if(manual)clearAutosave();
    const ids=scenarioIds();
    const data={cues:media.map(({id,sourceId,name,type,url})=>({id,sourceId,name,type,url:type==='website'?url:undefined})),sounds:sounds.map(({url,missing,...s})=>s),sinkId,mix,fit,selectedMedia};
    // Serialize writes: an older snapshot must never finish after a newer one.
    const job=saveTail.current.then(()=>native.saveScenario(data,ids));
    saveTail.current=job.catch(()=>{});
    try{
      await job;
      if(manual){setScenarioAutosave(true);setNotice('Đã lưu kịch bản vào máy.');}
      return true;
    }catch(e){setNotice('Không lưu được kịch bản: '+String(e));return false;}
  }
  async function loadScenario(startup=false){
    if(!desktop||projection.active||projectionBusy||importBusy.current||(!startup&&scenarioLoadingRef.current)){if(!startup)setNotice('Dừng trình chiếu và chờ nhập tệp xong trước khi mở kịch bản.');return;}
    const pending=!startup&&scenarioAutosave?saveScenario(false):Promise.resolve(true);
    clearAutosave();
    scenarioLoadingRef.current=true;setScenarioLoading(true);setScenarioAutosave(false);
    try{
      if(!await pending){setScenarioAutosave(true);return;}
      await saveTail.current;
      const saved=await native.loadScenario();
      if(!saved){if(!startup)setNotice('Chưa có kịch bản đã lưu.');setScenarioAutosave(true);return;}
      const data=saved.data as {cues?:Cue[];sounds?:Sound[];sinkId?:string;mix?:unknown;fit?:string;selectedMedia?:string};
      if(!Array.isArray(data.cues)||!Array.isArray(data.sounds))throw new Error('Kịch bản không hợp lệ.');
      const assets=new Map(saved.sources.map(s=>[s.id,s]));
      const restored=data.cues.map(c=>{
        if(c.type==='website'&&typeof c.url==='string')return {...c,missing:false};
        const found=assets.get(c.sourceId??c.id);
        return {...c,url:found&&found.kind===c.type?found.url:'',missing:!found||found.kind!==c.type};
      });
      soundControls.current?.stopAll();setMedia(restored);setMix(restoreMixer(data.mix));setInteractionId(null);
      const restoredSounds=data.sounds.map(s=>{const asset=s.sourceId?assets.get(s.sourceId):undefined;return {...s,url:asset?.kind==='audio'?asset.url:undefined,missing:!!s.sourceId&&asset?.kind!=='audio'};});
      setSounds(restoredSounds);
      if(typeof data.sinkId==='string')setSinkId(data.sinkId);
      if(data.fit==='cover'||data.fit==='contain')setFit(data.fit);
      setSelectedMedia(restored.some(c=>c.id===data.selectedMedia)?data.selectedMedia!:restored[0]?.id??'');
      setSelectedWindow('');setSourceCapture(null);
      const missing=restored.filter(c=>c.missing).length+restoredSounds.filter(c=>c.missing).length;
      if(missing||saved.failed||saved.recovered||!startup)setNotice((saved.recovered?'Đã khôi phục bản dự phòng. ':'Đã mở kịch bản. ')+(missing?'Có '+missing+' mục thiếu tệp.':''));
      setScenarioAutosave(true);
    }catch(e){setNotice('Không thể khôi phục kịch bản; bản lưu vẫn được giữ nguyên. '+String(e));}
    finally{scenarioLoadingRef.current=false;setScenarioLoading(false);}
  }
  useEffect(()=>{
    if(!desktop||scenarioStarted.current)return;
    scenarioStarted.current=true;void loadScenario(true);
  },[]);
  useEffect(()=>{
    if(!desktop||scenarioLoading||!scenarioAutosave)return;
    const timer=window.setTimeout(()=>{autoSaveTimer.current=null;void saveScenario(false);},500);
    autoSaveTimer.current=timer;
    return()=>{window.clearTimeout(timer);if(autoSaveTimer.current===timer)autoSaveTimer.current=null;};
  },[media,sounds,mix,sinkId,fit,selectedMedia,scenarioLoading,scenarioAutosave]);
  closeAction.current=async()=>{
    if(scenarioLoadingRef.current||importBusy.current){setNotice('Đang sao chép hoặc khôi phục tệp. Hãy đợi hoàn tất trước khi đóng.');return false;}
    clearAutosave();
    if(!scenarioAutosave){await saveTail.current;return window.confirm('Kịch bản chưa được tự lưu. Đóng ứng dụng mà không ghi đè bản đã lưu?');}
    return await saveScenario(false);
  };
  useEffect(()=>{
    if(!desktop)return;
    const sub=getCurrentWindow().onCloseRequested(async event=>{
      if(closing.current){event.preventDefault();return;}
      closing.current=true;
      try{if(!await closeAction.current())event.preventDefault();}
      catch(e){event.preventDefault();setNotice(String(e));}
      finally{closing.current=false;}
    });
    return()=>{void sub.then(unlisten=>unlisten()).catch(()=>{});};
  },[]);
  function beginAudioImport(){
    if(importBusy.current||scenarioLoadingRef.current){setNotice('Đang nhập hoặc khôi phục tệp. Vui lòng chờ.');return false;}
    importBusy.current=true;setVideoPicking(true);return true;
  }
  function endAudioImport(){importBusy.current=false;setVideoPicking(false);}
  async function checkEventFiles(){
    try{
      const failed=new Set(await native.checkScenario(scenarioIds()));
      const names=[...media.filter(c=>c.type!=='website'&&(failed.has(c.sourceId??c.id)||c.missing)).map(c=>c.name),...sounds.filter(c=>c.missing||c.sourceId&&failed.has(c.sourceId)).map(c=>c.name)];
      setNotice(names.length?'Thiếu hoặc không đọc được '+names.length+' mục: '+names.join(', '):'Các tệp cục bộ của sự kiện đều có thể đọc được.');
    }catch(e){setNotice('Không thể kiểm tra tệp: '+String(e));}
  }

  const livePptId = projection.ready && projection.kind === 'ppt' ? projection.pptId ?? undefined : undefined;
  const sameLiveCue = !!(livePptId && chosenMedia?.type==='ppt' && projection.cueId===chosenMedia.id);
  const livePpt = usePowerPoint(livePptId,!!livePptId,setNotice);
  const selectedPpt = usePowerPoint(chosenMedia?.type==='ppt' && !chosenMedia.missing && !sameLiveCue ? chosenMedia.sourceId??chosenMedia.id : undefined,false,setNotice);
  const ppt = sameLiveCue ? livePpt : selectedPpt;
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
  const liveDisplay = displays.find(d=>d.id===projection.displayId);
  const liveRatio = liveDisplay?.width && liveDisplay.height ? liveDisplay.width/liveDisplay.height : previewRatio;
  const liveVideo = projection.ready && projection.kind === 'video' ? projection.video : null;
  const activeSourceCapture=sourceCapture?.id===selectedMedia?sourceCapture:null;
  const liveWebsite=projection.ready&&projection.kind==='window'?media.find(c=>c.id===projection.cueId&&c.type==='website'):undefined;
  const preparedWebsite=!projection.ready&&chosenMedia?.type==='website'&&activeSourceCapture&&!activeSourceCapture.failed?chosenMedia:undefined;
  const interactionTarget=liveWebsite??preparedWebsite;
  const dockedId=interactionTarget?.id===interactionId&&!settingsOpen&&!advancedMixer?interactionId:null;
  useWebsiteInteraction(dockedId,interactiveFrame,error=>{setInteractionId(null);setNotice('Tương tác web: '+error);});
  useEffect(()=>{if(interactionId&&interactionId!==interactionTarget?.id&&!projectionBusy)setInteractionId(null);},[interactionId,interactionTarget?.id,projectionBusy]);
  const isLiveVideoPreview = !!(liveVideo && chosenMedia?.type === 'video' && projection.cueId === chosenMedia.id);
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
    if (previewVideoRef.current) previewVideoRef.current.volume = videoGain; if (previewVideoRef.current) { previewVideoRef.current.muted=videoGain===0||!!liveVideo; void routeMedia(previewVideoRef.current,sinkId).catch(e=>setNotice(String(e))); };
  }, [videoGain, chosenMedia?.id,sinkId,!!liveVideo]);
  const liveRevision = liveVideo?.revision;
  useEffect(() => {
    if (liveRevision === undefined) return;
    // A UI slider must not be driven by the slow status poll. Send the
    // requested value with the live revision, and keep it on the slider.
    void native.projectionVideoControl(liveRevision, 'volume', videoGain).catch(e => setNotice(errorMessage(e)));
  }, [liveRevision, videoGain]);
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
  async function addMediaPicker() {
    if (!desktop) { mediaInput.current?.click(); return; }
    if (videoPicking||importBusy.current||scenarioLoadingRef.current) return;
    importBusy.current=true;setVideoPicking(true);
    try {
      const {sources,failed}=await native.mediaPick(Array.from({length:100},()=>crypto.randomUUID()));
      if(sources.length){
        const visual=sources.filter(isVisualSource);addDroppedAudio(sources);
        setMedia(prev=>[...prev,...visual.map(source=>({...source,type:source.kind}))]);
        if(visual.length){setSelectedMedia(visual[0].id);setSelectedWindow('');}
      }
      if(failed)setNotice('Không nhập được '+failed+' tệp. Hãy kiểm tra định dạng, dung lượng ổ đĩa và quyền đọc tệp.');
    } catch(e){setNotice(errorMessage(e));}
    finally{importBusy.current=false;setVideoPicking(false);}
  }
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
    const targetDisplay=kind==='black'&&projection.active?projection.displayId:chosenDisplay?.id;
    if (!targetDisplay || projectionBusy || scenarioLoadingRef.current) return;
    setProjectionBusy(true);
    if(kind!=='window'||chosenMedia?.type!=='website'||chosenMedia.id!==interactionId)setInteractionId(null);
    setNotice('');
    try {
      if(kind!=='black'&&kind!=='test'&&chosenMedia&&chosenMedia.type!=='website'){
        if(chosenMedia.missing||(await native.checkScenario([chosenMedia.sourceId??chosenMedia.id])).length){
          setMedia(prev=>prev.map(c=>c.id===chosenMedia.id?{...c,missing:true}:c));
          throw new Error('Thiếu tệp '+chosenMedia.name+'. Nội dung đang chiếu được giữ nguyên.');
        }
      }
      let dataUrl: string | null = null;
      if (kind === 'image') {
        if(chosenMedia?.type==='pdf'&&pdf?.id===chosenMedia.id&&pdf.url){dataUrl=pdf.url;}else {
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
        }}
      }
      if (kind === 'ppt') {
        if (!chosenMedia || chosenMedia.type !== 'ppt' || !ppt.count || ppt.index < 1 || ppt.index > ppt.count) throw new Error('Chờ PowerPoint tải slide.');
        dataUrl = chosenMedia.sourceId ?? chosenMedia.id;
      }
      if (kind === 'window') {
        if(activeSourceCapture?.ready)dataUrl=activeSourceCapture.token;else{if (!captureToken || !windowCaptureReady) throw new Error('Chưa nhận được hình ảnh cửa sổ.');dataUrl = captureToken;}
      }
      if (kind === 'video') {
        if (!chosenMedia || chosenMedia.type !== 'video') throw new Error('Chọn video để trình chiếu.');
        previewVideoRef.current?.pause();
        dataUrl = chosenMedia.sourceId ?? chosenMedia.id;
      }
      await native.projectionStart(targetDisplay, { kind, dataUrl, fit, volume: kind === 'video' ? videoGain : undefined, slide: kind === 'ppt' ? ppt.index : undefined, pptNative: kind === 'ppt' && pptNative, cueId: ['image','video','ppt','window'].includes(kind) ? chosenMedia?.id : undefined, sinkId:kind==='video'?sinkId:undefined });
      if(kind==='image'&&chosenMedia?.type==='pdf'&&pdf)setLivePdf({cue:chosenMedia,page:pdf.page,count:pdf.count});
      const status = await native.projectionStatus();
      setProjection(status);
      if (status.error) setNotice(status.error);
    } catch (e) { setNotice('Trình chiếu: ' + errorMessage(e)); }
    finally { setProjectionBusy(false); }
  }
  async function stopProjection() {
    setInteractionId(null);
    setProjectionBusy(true);
    try { await native.projectionStop(); setProjection(await native.projectionStatus()); }
    catch (e) { setNotice(errorMessage(e)); }
    finally { setProjectionBusy(false); }
  }
  const projectKind:ProjectionFrame['kind']=chosenWindow||chosenMedia?.type==='website'||chosenMedia?.type==='shortcut'?'window':chosenMedia?.type==='ppt'?'ppt':chosenMedia?.type==='video'?'video':'image';
  const canProject=!!(desktop&&chosenDisplay&&!projectionBusy&&!scenarioLoading&&!chosenMedia?.missing&&((chosenMedia?.type==='ppt')?ppt.count&&ppt.index>=1&&ppt.index<=ppt.count:chosenMedia?.type==='pdf'?pdf?.id===chosenMedia.id&&pdf.url:chosenMedia?.type==='website'||chosenMedia?.type==='shortcut'?activeSourceCapture?.ready:chosenMedia||captureToken&&windowCaptureReady));
  const livePdfActive=!!(livePdf&&projection.ready&&projection.kind==='image'&&projection.cueId===livePdf.cue.id);
  async function navigatePdf(target:number,live=false){
    const cue=live?livePdf?.cue:chosenMedia;
    const count=live?livePdf?.count:pdf?.count;
    if(!cue||!count||target<1||target>count||projectionBusy)return;
    setProjectionBusy(true);
    try{
      const p=await native.pdfPage(cue.sourceId??cue.id,target);
      if(!p.url)throw new Error('Không đọc được trang PDF.');
      if(live){
        if(!livePdf||!projection.displayId||projection.cueId!==cue.id)return;
        const previous=projection.presentedRevision;
        await native.projectionStart(projection.displayId,{kind:'image',dataUrl:p.url,fit:'contain',cueId:cue.id});
        let committed=false;
        for(let n=0;n<30;n++){
          await new Promise(r=>setTimeout(r,150));
          const status=await native.projectionStatus();setProjection(status);
          if(status.error)throw new Error(status.error);
          if(!status.active)break;
          if(status.cueId===cue.id&&status.presentedRevision!==previous){committed=true;break;}
        }
        if(!committed)throw new Error('Trang PDF chưa được xác nhận trên máy chiếu.');
        setLivePdf({cue,page:target,count:p.count});
      }else if(sourceSelection.current!==cue.id)return;
      if(sourceSelection.current===cue.id)setPdf({id:cue.id,page:target,count:p.count,url:p.url});
    }catch(e){setNotice(String(e));}finally{setProjectionBusy(false);}
  }
  useEffect(()=>{
    const handler=(e:KeyboardEvent)=>{
      if(e.repeat||e.altKey||e.metaKey||scenarioLoadingRef.current)return;
      const editing=e.target instanceof HTMLInputElement||e.target instanceof HTMLTextAreaElement||e.target instanceof HTMLSelectElement||(e.target instanceof HTMLElement&&e.target.isContentEditable);
      if(e.ctrlKey&&e.key.toLowerCase()==='s'){e.preventDefault();void saveScenario();return;}
      if(e.key==='F8'){e.preventDefault();soundControls.current?.stopAll();return;}
      if(e.key==='F7'){e.preventDefault();if(projection.active&&!projectionBusy)void stopProjection();return;}
      if(e.key==='F5'||e.key==='F6')e.preventDefault();
      if(editing||settingsOpen||document.querySelector('[aria-label="Mixer"]'))return;
      if(e.ctrlKey&&/^[1-9]$/.test(e.key)){e.preventDefault();soundControls.current?.trigger(Number(e.key)-1);return;}
      if(e.ctrlKey)return;
      if(e.key==='F5'){e.preventDefault();if(canProject)void startProjection(projectKind);}
      if(e.key==='F6'){e.preventDefault();if(projection.active&&!projectionBusy)void startProjection('black');}
      if(['ArrowRight','PageDown','ArrowLeft','PageUp'].includes(e.key)){
        const next=['ArrowRight','PageDown'].includes(e.key);
        if(livePpt.active){e.preventDefault();void livePpt.navigate(next?'next':'previous');}
        else if(livePdfActive&&livePdf){e.preventDefault();void navigatePdf(livePdf.page+(next?1:-1),true);}
      }
    };
    window.addEventListener('keydown',handler);return()=>window.removeEventListener('keydown',handler);
  });
  useEffect(()=>{if(desktop&&liveRevision!==undefined)void native.projectionAudioRoute(sinkId).catch(e=>setNotice(String(e)));},[sinkId,liveRevision]);
  return <div className="shell">
    <main>
      {notice && <div className="message" role="status"><CircleAlert size={16}/><span>{notice}</span><button className="icon-btn" aria-label="Đóng thông báo" onClick={() => setNotice('')}><X size={16}/></button></div>}
      {inventoryErrors.map(e => <div className="message error" key={e}>{e}</div>)}
      <div className="workspace">
        <section className={'panel sources' + (dragging ? ' drag-active' : '')} onDragOver={e => { e.preventDefault(); setDragging(true); }} onDragLeave={e => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragging(false); }} onDrop={e => { e.preventDefault(); setDragging(false); if (!desktop) addMedia(e.dataTransfer.files); }}>
          <div className="panel-head"><div className="panel-title"><h2>Kịch bản sự kiện</h2></div><div className="source-tools"><button className="icon-btn" title="Lưu kịch bản (Ctrl+S)" disabled={scenarioLoading} onClick={()=>void saveScenario()}><Save size={14}/></button><button className="icon-btn" title="Mở kịch bản" disabled={scenarioLoading||videoPicking||projection.active} onClick={()=>void loadScenario()}><FolderOpen size={14}/></button><button className="icon-btn" title="Thêm tệp" aria-label="Thêm tệp" disabled={videoPicking||scenarioLoading} onClick={()=>void addMediaPicker()}><Plus size={16}/></button></div></div>
          <div className="selected-preview-label">Xem trước</div>
          <div className="preview-stage selected-preview" style={{ '--preview-ratio': previewRatio } as React.CSSProperties}>
            <div className="preview-frame">
            {chosenMedia ? chosenMedia.missing ? <div className="preview-empty"><CircleAlert size={24}/><strong>Thiếu tệp</strong><span>{chosenMedia.name}</span></div> : chosenMedia.type === 'ppt' ? <PptPreview ppt={ppt} fit={fit}/> : chosenMedia.type === 'image' ? <img className={'preview-media ' + fit} src={chosenMedia.url} alt={chosenMedia.name} onError={() => setNotice('Không thể đọc ảnh đã chọn.')}/> : chosenMedia.type==='pdf' ? pdf?.id===chosenMedia.id&&pdf.url?<img className="preview-media contain" src={pdf.url} alt="Trang PDF"/>:<div className="preview-empty"><span>{pdf?.error||'Đang đọc PDF…'}</span></div> : chosenMedia.type==='website'||chosenMedia.type==='shortcut' ? activeSourceCapture&&!activeSourceCapture.failed?<WindowFeed key={activeSourceCapture.token} token={activeSourceCapture.token} fit={fit} preview slowPreview onReady={()=>setSourceCapture(prev=>prev?.token===activeSourceCapture.token?{...prev,ready:true,failed:false}:prev)} onUnavailable={()=>setSourceCapture(prev=>prev?.token===activeSourceCapture.token?{...prev,ready:false,failed:true}:prev)} onFailure={()=>setSourceCapture(prev=>prev?.token===activeSourceCapture.token?{...prev,ready:false,failed:true}:prev)}/>:<div className="preview-empty"><button className="subtle" disabled={openingSource} onClick={()=>void openSelectedSource()}>{openingSource?'Đang mở…':chosenMedia.type==='website'?'Mở website':'Mở shortcut'}</button></div> : <video ref={previewVideoRef} key={chosenMedia.id} className={'preview-media ' + fit} src={chosenMedia.url} muted={videoGain===0||!!liveVideo} playsInline preload="auto" onTimeUpdate={e => readPreview(e.currentTarget)} onLoadedMetadata={e => readPreview(e.currentTarget)} onPlay={e => readPreview(e.currentTarget)} onPause={e => readPreview(e.currentTarget)} onEnded={e => readPreview(e.currentTarget)} onError={() => setNotice('Không thể phát video đã chọn.')}/> : chosenWindow && captureToken ? <WindowFeed key={captureToken} token={captureToken} fit={fit} preview slowPreview={projection.ready && projection.kind === 'window'} onReady={() => setWindowCaptureReady(true)} onUnavailable={() => setWindowCaptureReady(false)}/> : <div className="preview-empty"><div className="preview-icon">{chosenWindow ? <WindowIcon size={20} strokeWidth={1.5}/> : <MonitorPlay size={20} strokeWidth={1.5}/>}</div><strong>{chosenWindow ? chosenWindow.appName : 'Chưa chọn nguồn'}</strong><span>{chosenWindow ? chosenWindow.title : 'Chọn nội dung từ kịch bản'}</span>{chosenWindow && <small>{windowCaptureError || 'Đang kết nối cửa sổ…'}</small>}{chosenWindow && windowCaptureError && !captureMinimized && <button className="subtle" onClick={() => setCaptureRetry(n => n + 1)}>Thử lại</button>}</div>}
            </div>
          </div>
          {chosenMedia?.type==='ppt'&&!sameLiveCue&&<div className="cue-ppt-nav"><button className="icon-btn" disabled={ppt.index<=1} onClick={()=>void ppt.navigate('previous')}>‹</button><span>{ppt.index} / {ppt.count}</span><button className="icon-btn" disabled={ppt.index>=ppt.count} onClick={()=>void ppt.navigate('next')}>›</button></div>}
          {chosenMedia?.type==='pdf'&&pdf?.count?<div className="cue-ppt-nav"><button className="icon-btn" disabled={pdf.page<=1||projectionBusy} onClick={()=>void navigatePdf(pdf.page-1)}>‹</button><span>{pdf.page} / {pdf.count}</span><button className="icon-btn" disabled={pdf.page>=pdf.count||projectionBusy} onClick={()=>void navigatePdf(pdf.page+1)}>›</button></div>:null}
          <input hidden ref={mediaInput} type="file" multiple accept="image/*" onChange={e => { if (e.target.files) addMedia(e.target.files); e.target.value = ''; }}/>
          <div className="search"><Search size={16}/><input aria-label="Tìm nguồn" placeholder="Tìm nguồn" value={query} onChange={e => setQuery(e.target.value)}/>{query && <button className="icon-btn" aria-label="Xóa tìm kiếm" onClick={() => setQuery('')}><X size={14}/></button>}</div>
          <div className="media-section">
            <div className="group-label">Tệp trình chiếu <button className="icon-btn" title="Thêm website" onClick={()=>setWebEntry(!webEntry)}>+ Web</button><span>{media.length}</span></div>
            {webEntry&&<form className="web-source-entry" onSubmit={e=>{e.preventDefault();addWebsite();}}><input autoFocus placeholder="https://…" value={webUrl} onChange={e=>setWebUrl(e.target.value)}/><button className="subtle">Thêm</button></form>}
            <Scenario items={media} selected={selectedMedia} live={projection.cueId} query={query} onSelect={id=>{setSelectedMedia(id);setSelectedWindow('');}} onChange={setMedia} onAdd={()=>void addMediaPicker()} picking={videoPicking||scenarioLoading}/>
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
          <div className="output-device-bar"><span className={'output-status'+(projection.ready?' on-air':'')}>{projection.ready?'Đang chiếu':'Đầu ra'}</span><div className="header-actions">
        {interactionTarget&&<button className={dockedId?"subtle interactive-toggle active":"subtle interactive-toggle"} aria-pressed={!!dockedId} title={dockedId?"Trở về chế độ chỉ xem":"Tương tác trực tiếp với website"} onClick={()=>setInteractionId(dockedId?null:interactionTarget.id)}><MousePointer2 size={14}/>{dockedId?"Chỉ xem":"Tương tác"}</button>}
        <div className="display-picker"><Monitor size={17}/><select aria-label="Máy chiếu" value={selectedDisplay} disabled={!displays.some(d => !d.primary)} onChange={e => setSelectedDisplay(e.target.value)}><option value="">Chưa kết nối máy chiếu</option>{displays.filter(d => !d.primary).map(d => <option key={d.id} value={d.id}>{d.name} · {d.width} × {d.height}</option>)}</select><ChevronDown size={14}/></div>
        <button className="icon-btn top-icon" title="Làm mới thiết bị" disabled={!desktop || refreshing} onClick={() => void refresh()}><RefreshCw size={18} className={refreshing ? 'spin' : ''}/></button>
        <button className="icon-btn top-icon" title={controlFullscreen ? 'Thoát toàn màn hình (Esc)' : 'Toàn màn hình điều khiển'} aria-label={controlFullscreen ? 'Thoát toàn màn hình' : 'Toàn màn hình điều khiển'} aria-pressed={controlFullscreen} onClick={() => void toggleControlFullscreen()}>{controlFullscreen ? <Minimize size={17}/> : <Maximize size={17}/>}</button>
        <button className="icon-btn top-icon" title="Cài đặt" aria-label="Cài đặt" onClick={() => setSettingsOpen(true)}><Settings size={19}/></button>
      </div>
          </div>
          <div className="preview-stage" ref={previewRef} style={{ '--preview-ratio': liveRatio } as React.CSSProperties}>
            <div ref={interactiveFrame} className={'preview-frame'+(dockedId?' interactive-frame':'')}>{!projection.active&&preparedWebsite&&activeSourceCapture?<WindowFeed key={activeSourceCapture.token} token={activeSourceCapture.token} fit={fit} preview slowPreview/>:<LiveOutput status={projection} ppt={livePpt}/>}</div>
          </div>
          <div className="projection-toolbar">
            <button className="primary" title="Trình chiếu (F5)" disabled={!canProject} onClick={()=>void startProjection(projectKind)}><MonitorPlay size={16}/> {chosenWindow?'Chiếu ứng dụng':chosenMedia?.type==='ppt'?'Chiếu PPT':chosenMedia?.type==='video'?'Chiếu video':chosenMedia?.type==='pdf'?'Chiếu PDF':chosenMedia?.type==='website'?'Chiếu web':chosenMedia?.type==='shortcut'?'Chiếu ứng dụng':'Chiếu ảnh'}</button>
            {chosenMedia?.type === 'ppt' && <button className="subtle" title="Chỉ dùng khi cần chiếu ảnh slide, không có animation hoặc video nhúng" disabled={!desktop || !chosenDisplay || !ppt.count || projectionBusy || !!chosenMedia?.missing} onClick={() => void startProjection('ppt',false)}>Slide tĩnh</button>}
            <button className="subtle" disabled={!desktop || !chosenDisplay || projectionBusy} onClick={() => void startProjection('test')}>Kiểm tra</button>
            <button className="subtle" disabled={!projection.active || projectionBusy} onClick={() => void startProjection('black')} title="Màn hình đen (F6)">Màn hình đen</button>
            <button className="stop-projection" disabled={!projection.active || projectionBusy} onClick={() => void stopProjection()} title="Dừng (F7)">Dừng</button>
            <span className="toolbar-spacer"/>
            <button className="subtle fit-control" disabled={(!chosenMedia && !chosenWindow) || chosenMedia?.type === 'ppt'} onClick={() => setFit(fit === 'contain' ? 'cover' : 'contain')} title="Đổi tỷ lệ nội dung">{fit === 'contain' ? 'Fit' : 'Fill'}</button>
          </div>
          {livePdfActive&&livePdf&&<div className="ppt-nav"><button className="icon-btn" disabled={livePdf.page<=1||projectionBusy} onClick={()=>void navigatePdf(1,true)}>«</button><button className="icon-btn" disabled={livePdf.page<=1||projectionBusy} onClick={()=>void navigatePdf(livePdf.page-1,true)}>‹</button><form className="ppt-jump" key={livePdf.page} onSubmit={e=>{e.preventDefault();const n=Number(new FormData(e.currentTarget).get("page"));if(Number.isInteger(n))void navigatePdf(n,true);}}><input type="number" name="page" aria-label="Trang PDF" min={1} max={livePdf.count} defaultValue={livePdf.page}/><span>/ {livePdf.count}</span></form><button className="icon-btn" disabled={livePdf.page>=livePdf.count||projectionBusy} onClick={()=>void navigatePdf(livePdf.page+1,true)}>›</button><button className="icon-btn" disabled={livePdf.page>=livePdf.count||projectionBusy} onClick={()=>void navigatePdf(livePdf.count,true)}>»</button></div>}
          {livePptId ? <PptControls key={livePptId} id={livePptId} ppt={livePpt}/> : !projection.active && chosenMedia?.type === 'ppt' && !chosenMedia.missing && <PptControls key={chosenMedia.id} id={chosenMedia.sourceId??chosenMedia.id} ppt={ppt}/>}
          </section>
          <div className="playback-stack">
            <div className="playback-controls">
            <Soundboard videoTransport={<Transport label="Video" name={liveVideo ? media.find(m => m.id === projection.cueId)?.name : chosenMedia?.name}
              enabled={!!liveVideo || chosenMedia?.type === 'video'&&!chosenMedia.missing} playing={!transportVideo.paused}
              time={transportVideo.time} duration={transportVideo.duration}
              onPlay={() => void controlVideo(transportVideo.paused ? 'play' : 'pause')}
              onStop={() => void (async () => { await controlVideo('pause'); await controlVideo('seek', 0); })()}
              onSeek={value => void controlVideo('seek', value)}/>} notify={setNotice} beginImport={beginAudioImport} endImport={endAudioImport} sounds={sounds} setSounds={setSounds} controls={soundControls} masterMuted={masterMuted} setMasterMuted={setMasterMuted} sinkId={sinkId} setSinkId={setSinkId} videoVolume={videoVolume} setVideoVolume={setVideoVolume} mix={mix} mixing={advancedMixer} setMixing={setAdvancedMixer}/>
            </div>
            <CompactMixer mix={mix} onLevel={setMixLevel} onMute={toggleMixMute}/>
          </div>
        </section>
      </div>
    </main>
    {scenarioLoading && <div className="modal-backdrop"><section className="settings-dialog" role="status">Đang khôi phục kịch bản sự kiện…</section></div>}
    {settingsOpen && <div className="modal-backdrop" onClick={() => setSettingsOpen(false)}><section className="settings-dialog" role="dialog" aria-modal="true" aria-label="Cài đặt" onClick={e => e.stopPropagation()}>
      <div className="panel-head"><div className="panel-title"><Settings size={19}/><h2>Cài đặt</h2></div><button className="icon-btn" aria-label="Đóng cài đặt" onClick={() => setSettingsOpen(false)}><X size={20}/></button></div>
      <label className="setting-row"><div><strong>Hiện cửa sổ thu nhỏ</strong><small>Hiện trong danh sách lựa chọn nguồn.</small></div><input className="switch" type="checkbox" checked={prefs.showMinimized} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, showMinimized: e.target.checked})}/></label>
      <label className="setting-row"><div><strong>Tần suất làm mới</strong><small>Tự động cập nhật ứng dụng và màn hình.</small></div><select value={prefs.refreshSeconds} disabled={!prefsReady || savingPrefs} onChange={e => void savePrefs({...prefs, refreshSeconds: Number(e.target.value)})}>{[3,5,10,15,30,60].map(n => <option key={n} value={n}>{n} giây</option>)}</select></label>
      <div className="setting-row"><div><strong>Phiên bản {config?.version ?? '0.1.0-alpha.1'}</strong><small>{config?.development ? 'Bản dev · đồng bộ mã nguồn qua GitHub' : config?.configured ? 'Cập nhật thủ công' : 'Kênh cập nhật chưa cấu hình'}</small></div>{!config?.development && <button className="subtle" disabled={!config?.configured || checking} onClick={() => void checkUpdate()}><RefreshCw size={15}/> Kiểm tra cập nhật</button>}</div>
      {!config?.development && update?.available && <div className="setting-row"><div><strong>Phiên bản {update.version}</strong><small>{update.notes}</small></div><button className="primary" disabled={checking} onClick={() => void install()}><ArrowDownToLine size={16}/> Cài đặt</button></div>}
      <div className="setting-row"><div><strong>Thư mục tệp sự kiện</strong><small className="path">{logDir ? logDir+'\\assets' : 'Chỉ có trên ứng dụng desktop.'}</small><small>Tệp được sao chép riêng; không tự xóa khi bỏ khỏi kịch bản.</small></div><button className="subtle" disabled={!desktop} onClick={()=>void native.openAssetDirectory().catch(e=>setNotice(String(e)))}>Mở thư mục</button></div>
      <div className="setting-row"><div><strong>Kiểm tra tệp sự kiện</strong><small>Kiểm tra các tệp cục bộ còn đọc được trước khi trình chiếu.</small></div><button className="subtle" disabled={!desktop||scenarioLoading||videoPicking} onClick={()=>void (async()=>{setSettingsOpen(false);await checkEventFiles();})()}>Kiểm tra</button></div>
    </section></div>}
  </div>;
}
createRoot(document.getElementById('root')!).render(<React.StrictMode>{desktop && getCurrentWindow().label === 'projection' ? <ProjectionView/> : <App/>}</React.StrictMode>);





