import {Volume2,VolumeX,SlidersHorizontal} from 'lucide-react';
import type {MixChannel,MixerState} from './mixer-bus';
const rows:{id:MixChannel;label:string}[]=[{id:'video',label:'Video'},{id:'background',label:'Nhạc nền'},{id:'effects',label:'Hiệu ứng'},{id:'master',label:'Âm lượng tổng'}];
export function CompactMixer({mix,onLevel,onMute,onAdvanced}:{mix:MixerState;onLevel:(id:MixChannel,value:number)=>void;onMute:(id:MixChannel)=>void;onAdvanced:()=>void}){
 return <aside className="panel compact-mixer" aria-label="Mixer âm thanh">
   <div className="panel-head"><h2>Mixer âm thanh</h2><button className="icon-btn" title="Mixer nâng cao" aria-label="Mixer nâng cao" onClick={onAdvanced}><SlidersHorizontal size={15}/></button></div>
   {rows.map(({id,label})=><div key={id} className={'mix-channel'+(id==='master'?' mix-master':'')+(mix.muted[id]?' mix-muted':'')}>
     <div className="mix-label"><span>{label}</span><output>{mix.levels[id]}%</output></div>
     <div className="mix-fader"><button className="icon-btn" title={(mix.muted[id]?'Bật tiếng ':'Tắt tiếng ')+label} aria-label={(mix.muted[id]?'Bật tiếng ':'Tắt tiếng ')+label} aria-pressed={mix.muted[id]} onClick={()=>onMute(id)}>{mix.muted[id]?<VolumeX size={14}/>:<Volume2 size={14}/>}</button>
      <input type="range" min={0} max={100} step={1} aria-label={label} value={mix.levels[id]} onChange={e=>onLevel(id,+e.target.value)} style={{'--level':mix.levels[id]+'%'} as React.CSSProperties}/></div>
   </div>)}
 </aside>;
}
