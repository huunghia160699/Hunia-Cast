import {useEffect,useState} from 'react';
import {native,desktop,type AudioSession} from './native';
export function SessionMixer({notify}:{notify:(s:string)=>void}){
  const [sessions,setSessions]=useState<AudioSession[]>([]);
  const [busy,setBusy]=useState(false);
  async function refresh(){if(busy)return;setBusy(true);try{setSessions(await native.audioSessions('list'));}catch(e){notify('Windows Audio: '+String(e));}finally{setBusy(false);}}
  useEffect(()=>{if(desktop)void refresh();},[]);
  async function change(id:string,action:'volume'|'mute',value:number){try{const updated=await native.audioSessions(action,id,value);setSessions(prev=>prev.map(s=>updated.find(x=>x.id===s.id)??s));}catch(e){notify(String(e));}}
  return <section className="application-mixer"><div className="mixer-head"><strong>Ứng dụng Windows</strong><button className="subtle" disabled={!desktop||busy} onClick={()=>void refresh()}>Làm mới</button></div>
    {sessions.length===0&&<small>Phát âm thanh trong ứng dụng rồi làm mới.</small>}
    {sessions.map(s=><div className="mixer-row" key={s.id}><span title={s.name}>{s.name}</span><input aria-label={'Âm lượng '+s.name} type="range" min={0} max={100} value={Math.round(s.volume*100)} onChange={e=>setSessions(prev=>prev.map(x=>x.id===s.id?{...x,volume:+e.target.value/100}:x))} onPointerUp={e=>void change(s.id,'volume',+e.currentTarget.value/100)} onKeyUp={e=>void change(s.id,'volume',+e.currentTarget.value/100)}/><button className="subtle" onClick={()=>void change(s.id,'mute',s.muted?0:1)}>{s.muted?'Bật':'Tắt'}</button></div>)}
  </section>;
}
