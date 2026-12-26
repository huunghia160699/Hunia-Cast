import { useRef, useState } from 'react';
import { Plus, Ellipsis, Image, Film, Presentation, GripVertical, FileText, Globe, AppWindow } from 'lucide-react';
import { moveCue, type Cue } from './scenario-order';
const labels = {image:'Ảnh',video:'Video',ppt:'PowerPoint',pdf:'PDF',website:'Website',shortcut:'Shortcut'};
export function Scenario({items, selected, live, query, onSelect, onChange, onAdd, picking}: {
  items:Cue[];selected:string;live?:string|null;query:string;onSelect:(id:string)=>void;
  onChange:(change:(items:Cue[])=>Cue[])=>void;onAdd:()=>void;picking:boolean;
}) {
  const [menu,setMenu]=useState('');
  const [rename,setRename]=useState('');
  const [label,setLabel]=useState('');
  const [drop,setDrop]=useState<{id:string|null;after:boolean}|null>(null);
  const drag=useRef<{id:string;x:number;y:number;moved:boolean;target:string|null;after:boolean}|null>(null);
  const list=useRef<HTMLDivElement>(null);
  return <div className="scenario-list" ref={list} onClick={e=>{if(e.target===e.currentTarget&&!picking)onAdd();}}>
    {items.map((m,i)=>({m,i})).filter(({m})=>(m.name+' '+labels[m.type]).toLocaleLowerCase().includes(query.toLocaleLowerCase())).map(({m,i})=><div key={m.id} data-cue-id={m.id} className={'cue-row'+(selected===m.id?' selected':'')+(live===m.id?' cue-live':'')+(drop?.id===m.id?(drop.after?' drop-after':' drop-before'):'')}>
      <div className="cue-line">
        <button className="cue-grip" title="Kéo để sắp xếp · Shift + kéo để nhân đôi" aria-label={'Kéo mục '+(i+1)}
          onPointerDown={e=>{if(e.button!==0)return;e.preventDefault();e.currentTarget.setPointerCapture(e.pointerId);drag.current={id:m.id,x:e.clientX,y:e.clientY,moved:false,target:m.id,after:true};}}
          onPointerMove={e=>{const d=drag.current;if(!d)return;if(!d.moved&&Math.hypot(e.clientX-d.x,e.clientY-d.y)<5)return;d.moved=true;const hit=document.elementFromPoint(e.clientX,e.clientY)?.closest<HTMLElement>('[data-cue-id]');const bounds=hit?.getBoundingClientRect();d.target=hit?.dataset.cueId??null;d.after=!bounds||e.clientY>bounds.top+bounds.height/2;setDrop({id:d.target,after:d.after});const box=list.current?.getBoundingClientRect();if(box&&list.current){if(e.clientY<box.top+24)list.current.scrollTop-=12;else if(e.clientY>box.bottom-24)list.current.scrollTop+=12;}}}
          onPointerUp={e=>{const d=drag.current;drag.current=null;setDrop(null);if(d?.moved&&list.current?.contains(document.elementFromPoint(e.clientX,e.clientY)))onChange(prev=>moveCue(prev,d.id,d.target,d.after,e.shiftKey?crypto.randomUUID():undefined));}}
          onPointerCancel={()=>{drag.current=null;setDrop(null);}}><GripVertical size={13}/></button>
        <button className="cue-select" title={m.name} aria-pressed={selected===m.id} onClick={()=>{onSelect(m.id);setMenu('');}}>
          <span className="cue-number">{i+1}</span>{m.type==='image'?<Image size={14}/>:m.type==='video'?<Film size={14}/> :m.type==='pdf'?<FileText size={14}/>:m.type==='website'?<Globe size={14}/>:m.type==='shortcut'?<AppWindow size={14}/>:<Presentation size={14}/>}
          <span className="cue-description"><strong>{m.name}</strong><small className={m.missing?'missing-file':undefined}>{m.missing?'Thiếu tệp · ':''}{labels[m.type]}</small></span>
        </button>
        <button className="icon-btn cue-menu" aria-label={'Tùy chỉnh '+m.name} onClick={()=>setMenu(menu===m.id?'':m.id)}><Ellipsis size={15}/></button>
      </div>
      {menu===m.id&&<div className="cue-actions">
        <button onClick={()=>{setRename(m.id);setLabel(m.name);setMenu('');}}>Đổi tên</button>
        <button onClick={()=>{onChange(prev=>moveCue(prev,m.id,m.id,true,crypto.randomUUID()));setMenu('');}}>Nhân đôi</button>
        <button disabled={i===0} onClick={()=>{onChange(prev=>moveCue(prev,m.id,items[i-1].id,false));setMenu('');}}>Lên</button>
        <button disabled={i===items.length-1} onClick={()=>{onChange(prev=>moveCue(prev,m.id,items[i+1].id,true));setMenu('');}}>Xuống</button>
        <button onClick={()=>{onChange(prev=>prev.filter(x=>x.id!==m.id));setMenu('');}}>Xóa</button>
      </div>}
      {rename===m.id&&<form className="cue-rename" onSubmit={e=>{e.preventDefault();if(label.trim())onChange(prev=>prev.map(x=>x.id===m.id?{...x,name:label.trim()}:x));setRename('');}}><input autoFocus value={label} onChange={e=>setLabel(e.target.value)} aria-label="Tên mục" onKeyDown={e=>{if(e.key==='Escape')setRename('');}}/><button type="submit">Lưu</button></form>}
    </div>)}
    <button className={'cue-add'+(drop?.id===null?' drop-before':'')} disabled={picking} onClick={onAdd}><Plus size={15}/>{picking?'Đang mở…':'Thêm tệp'}</button>
  </div>;
}
