import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { MonitorPlay } from 'lucide-react';
import { native, desktop, type ProjectionStatus, type OutputFrame } from './native';
import { WindowFeed } from './window-feed';
import type { usePowerPoint } from './ppt-controls';

export function LiveOutput({status,ppt}: {status:ProjectionStatus;ppt:ReturnType<typeof usePowerPoint>}) {
  const [output,setOutput]=useState<OutputFrame|null>(null);
  const [staticSlide,setStaticSlide]=useState<{revision:number;url:string}|null>(null);
  const [capture,setCapture]=useState<{revision:number;token:string}|null>(null);
  const [captureReady,setCaptureReady]=useState(false);
  const [captureFailed,setCaptureFailed]=useState(false);
  const video=useRef<HTMLVideoElement>(null);
  const revision=status.presentedRevision;
  useEffect(()=>{
    if(!desktop)return;
    let alive=true;
    const sub=listen<{revision:number;url:string}>('ppt-static-frame',({payload})=>{if(alive)setStaticSlide(payload);});
    return()=>{alive=false;void sub.then(fn=>fn()).catch(()=>{});};
  },[]);
  useEffect(()=>{
    let alive=true;
    if(!desktop||!status.active||revision==null){setOutput(null);return;}
    void native.projectionLiveFrame().then(value=>{if(alive)setOutput(value);}).catch(()=>{});
    return()=>{alive=false;};
  },[status.active,revision,status.kind]);
  useEffect(()=>{
    setCapture(null);setCaptureReady(false);setCaptureFailed(false);
    if(!desktop||status.kind!=='ppt'||ppt.mode!=='native'||revision==null)return;
    let alive=true;const token=crypto.randomUUID();
    void native.pptCaptureLive(token,revision).then(()=>{if(alive)setCapture({revision,token});}).catch(()=>{if(alive)setCaptureFailed(true);});
    return()=>{alive=false;};
  },[status.kind,ppt.mode,revision]);
  const state=status.video;
  const syncVideo=()=>{const v=video.current;if(!v||!state||state.revision!==output?.revision||v.readyState<1)return;if(Math.abs(v.currentTime-state.time)>.4)v.currentTime=state.time;if(state.paused||state.ended)v.pause();else if(v.paused)void v.play().catch(()=>{});};
  useEffect(syncVideo,[state,output]);
  if(!status.active||!output)return <div className="preview-empty"><MonitorPlay size={28}/><span>{status.active?'Đang kết nối máy chiếu…':'Chưa trình chiếu'}</span></div>;
  const f=output.frame;
  const cls='preview-media '+f.fit;
  if(f.kind==='image')return <img className={cls} alt="Nội dung đang chiếu" src={f.dataUrl??undefined}/>;
  if(f.kind==='video')return <video key={output.revision} ref={video} className={cls} src={f.dataUrl??undefined} muted playsInline preload="auto" onLoadedMetadata={syncVideo}/>;
  if(f.kind==='window'&&f.dataUrl)return <WindowFeed key={f.dataUrl} token={f.dataUrl} fit={f.fit} preview slowPreview/>;
  if(f.kind==='ppt') {
    const slide=staticSlide?.revision===output.revision?staticSlide.url:ppt.slide?.url??f.pptImage;
    return <>{slide&&<img className={cls} alt="Slide đang chiếu" src={slide}/>}
      {capture?.revision===output.revision&&!captureFailed&&<div className={'live-ppt-feed'+(captureReady?' ready':'')}><WindowFeed token={capture.token} fit={f.fit} preview slowPreview onReady={()=>setCaptureReady(true)} onFailure={()=>{setCaptureReady(false);setCaptureFailed(true);}} onUnavailable={()=>{setCaptureReady(false);setCaptureFailed(true);}}/></div>}
      {!captureReady&&<span className="live-preview-note">{ppt.mode==='native'?'Xem trước slide tĩnh':'Slide tĩnh'}</span>}</>;
  }
  if(f.kind==='test')return <div className="live-test"><div>{['#fff','#ff0','#0ff','#0f0','#f0f','#f00','#00f'].map(c=><span key={c} style={{background:c}}/>)}</div><strong>Hunia Cast</strong><div className="live-test-gray"/></div>;
  return null;
}
