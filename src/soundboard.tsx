import {useEffect,useImperativeHandle,useRef,useState,type Ref} from 'react';
import {Transport} from './transport';
import {Plus,Play,Pause,Ellipsis,AudioLines,Upload,Trash2,Pencil,Volume2,VolumeX,SlidersHorizontal} from 'lucide-react';
import {desktop,native} from './native';
import {routeMedia,fadeFactor} from './audio-routing';
import {SessionMixer} from './audio-mixer';
import {audioBus,effectiveGain,type MixerState,type AudioBus} from './mixer-bus';

export type Sound={id:string;name:string;url?:string;fileName?:string;sourceId?:string;bus?:AudioBus;volume:number;loop:boolean;fadeIn:number;fadeOut:number};
export const initialSounds:Sound[]=['Quốc ca','Vỗ tay','Trao thưởng','Nhạc nền','Đón khách','Khai mạc'].map((name,i)=>({id:['anthem','applause','awards','background','welcome','opening'][i],name,volume:75,loop:false,fadeIn:0,fadeOut:0}));
export type SoundControls={stopAll:()=>void;trigger:(index:number)=>void};
type Playback={playing:boolean;time:number;duration:number};
const idle:Playback={playing:false,time:0,duration:0};
export function Soundboard({notify,sounds,setSounds,controls,masterMuted,setMasterMuted,sinkId,setSinkId,videoVolume,setVideoVolume,mix,mixing,setMixing}:{notify:(s:string)=>void;sounds:Sound[];setSounds:React.Dispatch<React.SetStateAction<Sound[]>>;controls:Ref<SoundControls>;masterMuted:boolean;setMasterMuted:(v:boolean)=>void;sinkId:string;setSinkId:(v:string)=>void;videoVolume:number;setVideoVolume:(v:number)=>void;mix:MixerState;mixing:boolean;setMixing:(v:boolean)=>void}){
 const [active,setActive]=useState<string|null>(null);
 const [playing,setPlaying]=useState<Record<string,Playback>>({});
 const [menu,setMenu]=useState<string|null>(null);
 const [renaming,setRenaming]=useState<string|null>(null);
 const [label,setLabel]=useState('');
 const [devices,setDevices]=useState<MediaDeviceInfo[]>([]);
 const players=useRef(new Map<string,HTMLAudioElement>());
 const fades=useRef(new Map<string,number>());
 const factors=useRef(new Map<string,number>());
 const input=useRef<HTMLInputElement>(null);
 const target=useRef<string|null>(null);
 const urls=useRef(new Set<string>());
 const latest=useRef(sounds);latest.current=sounds;
 const mixer=useRef(mix);mixer.current=mix;
 function clearFade(id:string){const t=fades.current.get(id);if(t!==undefined)window.clearInterval(t);fades.current.delete(id);}
 function apply(id:string){const a=players.current.get(id),s=latest.current.find(x=>x.id===id);if(a&&s){a.volume=effectiveGain(mixer.current,audioBus(s),s.volume,factors.current.get(id)??1);a.muted=a.volume===0;a.loop=s.loop;}}
 function fade(id:string,to:number,seconds:number,done?:()=>void){
  clearFade(id);const from=factors.current.get(id)??1;
  if(seconds<=0){factors.current.set(id,to);apply(id);done?.();return;}
  const start=performance.now();const t=window.setInterval(()=>{const p=Math.min(1,(performance.now()-start)/(seconds*1000));factors.current.set(id,fadeFactor(from,to,p));apply(id);if(p===1){clearFade(id);done?.();}},30);fades.current.set(id,t);
 }
 function report(id:string,a:HTMLAudioElement){setPlaying(prev=>({...prev,[id]:{playing:!a.paused&&!a.ended,time:a.currentTime||0,duration:Number.isFinite(a.duration)?a.duration:0}}));}
 function stop(id:string,withFade=false){const a=players.current.get(id);if(!a)return;const finish=()=>{a.pause();try{a.currentTime=0;}catch{}factors.current.set(id,1);apply(id);report(id,a);};if(withFade&& !a.paused)fade(id,0,latest.current.find(x=>x.id===id)?.fadeOut??0,finish);else{clearFade(id);finish();}}
 function stopAll(){for(const id of players.current.keys())stop(id);}
 useEffect(()=>{for(const s of sounds)apply(s.id);},[sounds,mix]);
 useEffect(()=>{for(const a of players.current.values())void routeMedia(a,sinkId).catch(e=>notify(String(e)));},[sinkId]);
 useEffect(()=>()=>{for(const i of fades.current.values())clearInterval(i);for(const a of players.current.values())a.pause();for(const u of urls.current) URL.revokeObjectURL(u);},[]);
 useEffect(()=>{if(!mixing)return;void navigator.mediaDevices?.enumerateDevices().then(list=>setDevices(list.filter(d=>d.kind==='audiooutput'))).catch(()=>{});},[mixing]);
 function patch(id:string,p:Partial<Sound>){setSounds(prev=>prev.map(s=>s.id===id?{...s,...p}:s));}
 function attach(id:string|null,url:string,fileName:string,sourceId?:string){if(id){stop(id);patch(id,{url,fileName,sourceId});}else setSounds(prev=>[...prev,{id:crypto.randomUUID(),name:fileName.replace(/\.[^.]+$/,''),url,fileName,sourceId,volume:75,loop:false,fadeIn:0,fadeOut:0}]);}
 async function choose(id:string|null){target.current=id;setMenu(null);if(desktop){try{const source=await native.audioPick(crypto.randomUUID());if(source)attach(id,source.url,source.name,source.id);}catch(e){notify(String(e));}}else input.current?.click();}
 function chooseLocal(file:File){if(!file.type.startsWith('audio/')&&!/\.(mp3|wav|ogg|m4a|aac|flac|wma|opus)$/i.test(file.name)){notify('Vui lòng chọn âm thanh.');return;}const url=URL.createObjectURL(file);urls.current.add(url);attach(target.current,url,file.name);}
 async function play(s:Sound){if(!s.url){void choose(s.id);return;}setActive(s.id);const a=players.current.get(s.id);if(!a)return;if(!a.paused){if(s.fadeOut)fade(s.id,0,s.fadeOut,()=>{a.pause();factors.current.set(s.id,1);apply(s.id);});else a.pause();return;}
  clearFade(s.id);factors.current.set(s.id,s.fadeIn>0?0:1);apply(s.id);if(a.ended)a.currentTime=0;
  try{await routeMedia(a,sinkId);await a.play();fade(s.id,1,s.fadeIn);}catch(e){notify('Không phát được âm thanh: '+String(e));}
 }
 useImperativeHandle(controls,()=>({stopAll,trigger:index=>{const s=sounds[index];if(s)void play(s);}}));
 function remove(id:string){stop(id);setSounds(prev=>initialSounds.some(s=>s.id===id)?prev.map(s=>s.id===id?{...s,url:undefined,fileName:undefined,sourceId:undefined}:s):prev.filter(s=>s.id!==id));setMenu(null);}
 const current=sounds.find(s=>s.id===active);const status=current?playing[current.id]??idle:idle;
 return <section className="panel soundboard">
  <Transport label="Âm thanh" name={current?.name} enabled={!!current?.url} playing={status.playing} time={status.time} duration={status.duration} volume={current?.volume??75} onPlay={()=>{if(current)void play(current);}} onStop={()=>{if(current)stop(current.id,true);}} onSeek={v=>{if(current){const a=players.current.get(current.id);if(a)a.currentTime=v;}}} onVolume={v=>{if(current)patch(current.id,{volume:v});}} loop={current?.loop??false} onLoop={()=>{if(current)patch(current.id,{loop:!current.loop});}}/>
  <div className="panel-head"><div className="panel-title"><AudioLines size={15}/><h2>Âm thanh nhanh</h2></div><div className="source-tools"><button className="icon-btn" title="Tắt tiếng tổng" aria-pressed={masterMuted} onClick={()=>setMasterMuted(!masterMuted)}>{masterMuted?<VolumeX size={16}/>:<Volume2 size={16}/>}</button><button className="subtle" onClick={()=>setMixing(true)}><SlidersHorizontal size={14}/> Mixer</button><button className="subtle" title="Dừng tất cả (F8)" onClick={stopAll}>Dừng tất cả</button><button className="subtle" onClick={()=>void choose(null)}><Plus size={14}/> Thêm</button></div></div>
  <input ref={input} type="file" accept="audio/*,.mp3,.wav,.ogg,.m4a,.aac,.flac,.wma,.opus" hidden onChange={e=>{const f=e.target.files?.[0];if(f)chooseLocal(f);e.target.value='';}}/>
  <div className="sound-grid">{sounds.map((s,i)=><div key={s.id} className={'sound-pad'+(s.url?' loaded':' empty')+(active===s.id?' current':'')+(playing[s.id]?.playing?' playing':'')}>
    {s.url&&<audio key={s.url} src={s.url} preload="metadata" ref={a=>{if(a){players.current.set(s.id,a);apply(s.id);}else players.current.delete(s.id);}} onPlay={e=>report(s.id,e.currentTarget)} onPause={e=>report(s.id,e.currentTarget)} onEnded={e=>report(s.id,e.currentTarget)} onTimeUpdate={e=>report(s.id,e.currentTarget)} onLoadedMetadata={e=>report(s.id,e.currentTarget)} onError={()=>notify('Không đọc được '+s.name)}/>}
    <button className="sound-main" title={(i<9?'Ctrl+'+(i+1)+' · ':'')+(s.fileName||s.name)} onClick={()=>void play(s)}><span className="pad-action">{s.url?playing[s.id]?.playing?<Pause size={14}/>:<Play size={14}/>:<Plus size={14}/>}</span><span className="sound-label">{s.name}</span></button>
    <button className="pad-menu icon-btn" aria-label={'Tùy chỉnh '+s.name} onClick={()=>setMenu(menu===s.id?null:s.id)}><Ellipsis size={15}/></button>
    {menu===s.id&&<><button className="dismiss-menu" aria-label="Đóng tùy chỉnh" onClick={()=>setMenu(null)}/><div className="pad-popover"><button onClick={()=>void choose(s.id)}><Upload size={14}/> Chọn tệp</button><button onClick={()=>{setRenaming(s.id);setLabel(s.name);setMenu(null);}}><Pencil size={14}/> Đổi tên</button><button onClick={()=>{setActive(s.id);setMenu(null);setMixing(true);}}><SlidersHorizontal size={14}/> Mixer</button><button onClick={()=>remove(s.id)}><Trash2 size={14}/> Xóa / bỏ tệp</button></div></>}
    {renaming===s.id&&<form className="rename-form" onSubmit={e=>{e.preventDefault();if(label.trim())patch(s.id,{name:label.trim()});setRenaming(null);}}><input autoFocus value={label} onChange={e=>setLabel(e.target.value)}/><button>Lưu</button><button type="button" onClick={()=>setRenaming(null)}>Hủy</button></form>}
  </div>)}</div>
  {mixing&&<div className="modal-backdrop" onClick={()=>setMixing(false)}><section className="settings-dialog mixer-dialog" role="dialog" aria-modal="true" aria-label="Mixer" onClick={e=>e.stopPropagation()}>
    <div className="panel-head"><h2>Mixer âm thanh</h2><button className="subtle" onClick={()=>setMixing(false)}>Đóng</button></div>
    <label className="setting-row"><span>Thiết bị phát Hunia Cast</span><select value={sinkId} onChange={e=>setSinkId(e.target.value)}><option value="">Mặc định hệ thống</option>{devices.filter(d=>d.deviceId&&d.deviceId!=='default').map((d,i)=><option key={d.deviceId} value={d.deviceId}>{d.label||'Thiết bị '+(i+1)}</option>)}</select></label>
    {devices.filter(d=>d.deviceId&&d.deviceId!=='default').length===0&&<small>WebView2 hiện chỉ cung cấp thiết bị mặc định. Có thể đổi đầu ra trong Windows.</small>}
    <div className="mixer-row"><span>Video trình chiếu</span><input type="range" aria-label="Âm lượng video" min={0} max={100} value={videoVolume} onChange={e=>setVideoVolume(+e.target.value)}/><span>{videoVolume}%</span></div>
    <div className="mixer-head"><strong>Kênh âm thanh nhanh</strong><button className="subtle" onClick={()=>setMasterMuted(!masterMuted)}>{masterMuted?'Bật tiếng':'Tắt tiếng tổng'}</button></div>
    {sounds.map(s=><div className="mixer-channel" key={s.id}><div className="mixer-row"><span title={s.name}>{s.name}</span><input aria-label={'Âm lượng '+s.name} type="range" min={0} max={100} value={s.volume} onChange={e=>patch(s.id,{volume:+e.target.value})}/><span>{s.volume}%</span><button className="subtle" disabled={!s.url} onClick={()=>void play(s)}>{playing[s.id]?.playing?'Tạm dừng':'Phát'}</button><button className="subtle" disabled={!s.url} onClick={()=>stop(s.id,true)}>Dừng</button></div><div className="fade-row"><label>Kênh <select value={audioBus(s)} onChange={e=>patch(s.id,{bus:e.target.value as AudioBus})}><option value="background">Nhạc nền</option><option value="effects">Hiệu ứng</option></select></label><label>Fade in <input type="number" min={0} max={30} step={.5} value={s.fadeIn} onChange={e=>patch(s.id,{fadeIn:Math.min(30,Math.max(0,+e.target.value))})}/>s</label><label>Fade out <input type="number" min={0} max={30} step={.5} value={s.fadeOut} onChange={e=>patch(s.id,{fadeOut:Math.min(30,Math.max(0,+e.target.value))})}/>s</label><label><input type="checkbox" checked={s.loop} onChange={e=>patch(s.id,{loop:e.target.checked})}/> Lặp</label></div></div>)}
    <SessionMixer notify={notify}/>
  </section></div>}
 </section>;
}
