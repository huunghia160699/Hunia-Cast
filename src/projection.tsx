import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { native, type OutputFrame, type VideoControl } from './native';
import { WindowFeed } from './window-feed';
import { routeMedia } from './audio-routing';

type Layers = { current: OutputFrame | null; pending: OutputFrame | null };

export function ProjectionView() {
  const [layers, setLayers] = useState<Layers>({ current: null, pending: null });
  const [staticPpt,setStaticPpt] = useState<{revision:number;url:string}|null>(null);
  const staticSequence = useRef(0);
  const latest = useRef(0);
  const active = useRef(0);
  const videos = useRef(new Map<number, HTMLVideoElement>());
  const sink = useRef('');
  function report(video: HTMLVideoElement, revision: number, error?: string) {
    void native.projectionVideoReport({ revision, time: video.currentTime || 0,
      duration: Number.isFinite(video.duration) ? video.duration : 0, paused: video.paused,
      volume: video.volume, ended: video.ended, error }).catch(() => {});
  }
  async function play(video: HTMLVideoElement, revision: number) {
    try { await routeMedia(video,sink.current); await video.play(); report(video, revision); }
    catch { report(video, revision, 'Không phát được video. Hãy kiểm tra codec và thử Phát.'); }
  }
  useEffect(() => {
    let closed = false;
    const refresh = async () => {
      const data = await native.projectionFrame().catch(() => null);
      if (closed || !data || data.revision <= latest.current) return;
      latest.current = data.revision;
      if (data.frame.kind !== 'image' && data.frame.kind !== 'video' && data.frame.kind !== 'window') videos.current.get(active.current)?.pause();
      setLayers(prev => data.frame.kind === 'image' || data.frame.kind === 'video' || data.frame.kind === 'window'
        ? { ...prev, pending: data } : { current: data, pending: null });
    };
    const subscriptions = [
      listen<number>('projection-changed', () => void refresh()),
      listen<{revision:number;url:string}>('ppt-static-frame', ({payload}) => {
        const seq=++staticSequence.current;
        const img=new Image();
        img.src=payload.url;
        void img.decode().then(()=>{
          if (!closed && latest.current===payload.revision && seq===staticSequence.current) setStaticPpt(payload);
        }).catch(()=>{});
      }),
      listen<number>('projection-cleared', ({payload}) => {
        if (payload < latest.current) return;
        latest.current = payload;
        active.current = 0;
        staticSequence.current++; setStaticPpt(null);
        for (const video of videos.current.values()) video.pause();
        setLayers({ current: null, pending: null });
      }),
      listen<string>('projection-audio-route',({payload})=>{const video=videos.current.get(active.current);sink.current=payload;if(video)void routeMedia(video,payload).catch(e=>{video.pause();report(video,active.current,String(e));});}),
      listen<VideoControl>('projection-video-control', ({payload}) => {
        const video = videos.current.get(payload.revision);
        if (!video || active.current !== payload.revision) return;
        if (payload.action === 'play') { if (video.ended) video.currentTime = 0; void play(video, payload.revision); }
        if (payload.action === 'pause') video.pause();
        if (payload.action === 'seek' && Number.isFinite(video.duration)) video.currentTime = Math.min(payload.value ?? 0, video.duration);
        if (payload.action === 'volume') { video.volume = Math.max(0, Math.min(1, payload.value ?? 1)); video.muted = video.volume === 0; }
        report(video, payload.revision);
      }),
    ];
    void Promise.all(subscriptions).then(() => refresh());
    return () => { closed = true; for (const item of subscriptions) void item.then(f => f()); };
  }, []);

  function promote(data: OutputFrame) {
    if (data.revision !== latest.current) return;
    videos.current.get(active.current)?.pause();
    setLayers(prev => prev.pending?.revision === data.revision
      ? { current: data, pending: null } : prev);
  }
  async function reveal(image: HTMLImageElement, data: OutputFrame) {
    try { await image.decode(); } catch { reject(data); return; }
    promote(data);
  }
  function reject(data: OutputFrame) {
    if (data.revision !== latest.current) return;
    setLayers(prev => prev.pending?.revision === data.revision ? { ...prev, pending: null } : prev);
    void native.projectionRejected(data.revision).catch(() => {});
  }

  useEffect(() => {
    if (!layers.pending || layers.pending.frame.kind !== 'video') return;
    const data = layers.pending;
    const timer = window.setTimeout(() => reject(data), 15000);
    return () => window.clearTimeout(timer);
  }, [layers.pending]);

  useEffect(() => {
    if (!layers.current) return;
    const revision = layers.current.revision;
    active.current = revision;
    let second = 0;
    let cancelled = false;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void native.projectionReady(revision).then(() => {
          if (cancelled || active.current !== revision || latest.current !== revision) return;
          const video = videos.current.get(revision);
          if (video) void play(video, revision);
        }).catch(() => {});
      });
    });
    return () => { cancelled = true; cancelAnimationFrame(first); cancelAnimationFrame(second); videos.current.get(revision)?.pause(); };
  }, [layers.current]);

  return <div className="audience-screen">
    {[layers.current, layers.pending].map(data => {
      if (!data) return null;
      const frame = data.frame;
      const pending = layers.pending?.revision === data.revision;
      return <div key={data.revision} className={'audience-layer' + (pending ? ' pending' : '')} aria-hidden={pending}>
        {frame.kind === 'image' && frame.dataUrl && <img src={frame.dataUrl} style={{objectFit: frame.fit}} alt="" onLoad={pending ? e => void reveal(e.currentTarget, data) : undefined} onError={pending ? () => reject(data) : undefined}/>}
        {frame.kind === 'video' && frame.dataUrl && <video ref={el => { if (el) videos.current.set(data.revision, el); else videos.current.delete(data.revision); }} src={frame.dataUrl} style={{objectFit: frame.fit}} playsInline preload="auto" onLoadedData={pending ? e => { const video = e.currentTarget; video.volume = frame.volume ?? 1; video.muted = video.volume === 0; sink.current=frame.sinkId??''; promote(data); } : undefined} onError={e => pending ? reject(data) : report(e.currentTarget, data.revision, 'Video hoặc codec không được hỗ trợ.')} onTimeUpdate={e => report(e.currentTarget, data.revision)} onPlay={e => report(e.currentTarget, data.revision)} onPause={e => report(e.currentTarget, data.revision)} onEnded={e => report(e.currentTarget, data.revision)} onVolumeChange={e => report(e.currentTarget, data.revision)}/>}
        {frame.kind === 'window' && frame.dataUrl && <WindowFeed token={frame.dataUrl} fit={frame.fit} onReady={pending ? () => promote(data) : undefined} onFailure={pending ? () => reject(data) : undefined}/>}
        {frame.kind === 'ppt' && (staticPpt?.revision === data.revision || frame.pptImage) && <img alt="" src={staticPpt?.revision === data.revision ? staticPpt.url : frame.pptImage} style={{objectFit:'contain'}}/>}
        {frame.kind === 'test' && <div className="test-pattern"><div className="test-bars">{['#fff','#fbdf24','#25d9da','#26dc55','#d325c5','#ef2525','#2353ef'].map(c => <div style={{background:c}} key={c}/>)}</div><div className="test-center"><strong>Hunia Cast</strong><span>KIỂM TRA MÁY CHIẾU</span><span className="test-size">Hunia Cast · Output</span></div><div className="test-bottom"/></div>}
      </div>;
    })}
  </div>;
}

