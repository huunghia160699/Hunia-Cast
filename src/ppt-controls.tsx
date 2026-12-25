import { useEffect, useRef, useState } from 'react';
import { ChevronLeft, ChevronRight, SkipBack, SkipForward, NotebookPen, Presentation } from 'lucide-react';
import { native, type PptSlide, type PptStatus } from './native';

export function usePowerPoint(id: string | undefined, live: boolean, notify: (s: string) => void) {
  const [deck, setDeck] = useState<{ id: string; count: number } | null>(null);
  const deckRef = useRef(deck);
  deckRef.current = deck;
  const [index, setIndex] = useState(1);
  const [slide, setSlide] = useState<{ id: string; index: number; data: PptSlide } | null>(null);
  const [error, setError] = useState('');
  const [thumbnailPreview,setThumbnailPreview]=useState<{id:string;index:number;url:string}|null>(null);
  const [status, setStatus] = useState<PptStatus>({ active: false, id: '', index: 0 });
  const [navigating, setNavigating] = useState(false);
  const requestLock = useRef(false);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let alive = true;
    setDeck(null); setIndex(1); setSlide(null); setThumbnailPreview(null); setError('');
    if (!id) return;
    void native.pptInfo(id).then(info => {
      if (alive) setDeck({ id, count: info.count });
    }).catch(e => { if (alive) setError(String(e)); });
    return () => { alive = false; };
  }, [id, retry]);
  useEffect(() => {
    if (!id || deck?.id !== id || !deck.count || index < 1 || index > deck.count) return;
    let alive = true;
    setError('');
    void native.pptSlide(id,index).then(data => {
      if (alive) { setSlide({ id,index,data }); setError(''); }
    }).catch(async e => {
      if (!alive) return;
      try {
        const data = await native.pptSlide(id,index,true);
        if (alive) { setSlide({id,index,data}); setError(''); }
      } catch { if (alive) setError(String(e)); }
    });
    return () => { alive = false; };
  }, [id, deck, index]);
  useEffect(() => {
    if (!live) { setStatus({active:false,id:'',index:0}); return; }
    let alive = true, busy = false;
    const poll = async () => {
      if (busy || requestLock.current) return;
      busy = true;
      try { const next = await native.pptStatus(); if (alive) {
        setStatus(next);
        if (next.active && next.id === id && next.index > 0 && next.index <= (deckRef.current?.count ?? 0)) setIndex(next.index);
      } } catch { /* office may be busy */ }
      finally { busy = false; }
    };
    void poll();
    const timer = window.setInterval(poll,900);
    return () => { alive = false; window.clearInterval(timer); };
  },[id,live]);
  const count = deck?.id === id ? deck?.count ?? 0 : 0;
  const active = !!(live && status.active && status.id === id);
  async function navigate(action: 'next'|'previous'|'goto', target?: number) {
    if (!id || !count || requestLock.current) return;
    const wanted = Math.max(1,Math.min(count,target ?? (action === 'next' ? index+1 : index-1)));
    if (!active) { setIndex(wanted); return; }
    requestLock.current = true; setNavigating(true);
    try {
      const next = await native.pptNavigate(id,action, action === 'goto' ? wanted : undefined);
      setStatus(next);
      if (next.index > 0 && next.index <= count) setIndex(next.index);
    } catch (e) { notify(String(e)); }
    finally { requestLock.current = false; setNavigating(false); }
  }
  return { count, index, slide: slide && slide.id === id && slide.index === index ? slide.data : thumbnailPreview?.id === id && thumbnailPreview?.index === index ? {url:thumbnailPreview!.url,note:''} : null, setThumbnailPreview, error, active, mode: active ? status.mode : undefined, navigating, navigate, retry: () => setRetry(x=>x+1) };
}
type PowerPoint = ReturnType<typeof usePowerPoint>;

export function PptPreview({ ppt, fit }: { ppt: PowerPoint; fit: 'contain'|'cover' }) {
  if (ppt.slide) return <img className={'preview-media '+fit} src={ppt.slide.url} alt={'Slide '+ppt.index}/>;
  return <div className="preview-empty"><Presentation size={30}/><span>{ppt.error || 'Đang tải slide PowerPoint…'}</span>
    {ppt.error && <button className="subtle" onClick={ppt.retry}>Thử lại</button>}</div>;
}

export function PptControls({ id,ppt }: { id: string; ppt: PowerPoint }) {
  const [notes,setNotes]=useState(false);
  const [jump,setJump]=useState(String(ppt.index));
  const [thumbs,setThumbs]=useState<Record<number,string>>({});
  const thumbCache=useRef<Record<number,string>>({});
  useEffect(()=>{setJump(String(ppt.index));},[ppt.index]);
  useEffect(()=>{setThumbs({});thumbCache.current={};setNotes(false);},[id]);
  const start = Math.max(1,Math.min(Math.max(1,ppt.count-6),ppt.index-3));
  const visible = Array.from({length:Math.max(0,Math.min(7,ppt.count-start+1))},(_,i)=>start+i);
  useEffect(()=>{
    let cancelled=false;
    const load=async()=>{
      for (const i of visible) {
        if (cancelled) return;
        if (thumbCache.current[i]) continue;
        try {
          const result=await native.pptSlide(id,i,true);
          if (cancelled) return;
          // Keep at most 30 small previews in memory.
          const next={...thumbCache.current,[i]:result.url};
          const keys=Object.keys(next).map(Number).sort((a,b)=>Math.abs(a-ppt.index)-Math.abs(b-ppt.index));
          for(const key of keys.slice(30)) delete next[key];
          thumbCache.current=next;setThumbs(next);
          if (i===ppt.index) ppt.setThumbnailPreview({id,index:i,url:result.url});
        } catch { /* slide numbers still remain navigable */ }
      }
    };
    void load();
    return ()=>{cancelled=true;};
  },[id,start,ppt.count]);
  useEffect(()=>{const url=thumbCache.current[ppt.index];if(url)ppt.setThumbnailPreview({id,index:ppt.index,url});},[id,ppt.index]);
  if (!ppt.count) return null;
  return <div className="ppt-controls">
    <div className="ppt-nav">
      <button className="icon-btn" title="Slide đầu" disabled={ppt.navigating||ppt.index===1} onClick={()=>void ppt.navigate('goto',1)}><SkipBack size={16}/></button>
      <button className="icon-btn" title="Slide trước" disabled={ppt.navigating||(!ppt.active&&ppt.index===1)} onClick={()=>void ppt.navigate('previous')}><ChevronLeft size={18}/></button>
      <form className="ppt-jump" onSubmit={e=>{e.preventDefault();const n=Number(jump);if(Number.isFinite(n))void ppt.navigate('goto',Math.trunc(n));}}>
        <input aria-label="Số slide" type="number" min={1} max={ppt.count} value={jump} onChange={e=>setJump(e.target.value)}/><span>/ {ppt.count}</span>
      </form>
      <button className="icon-btn" title="Slide tiếp theo" disabled={ppt.navigating||(!ppt.active&&ppt.index===ppt.count)} onClick={()=>void ppt.navigate('next')}><ChevronRight size={18}/></button>
      <button className="icon-btn" title="Slide cuối" disabled={ppt.navigating||ppt.index===ppt.count} onClick={()=>void ppt.navigate('goto',ppt.count)}><SkipForward size={16}/></button>
      <span className="toolbar-spacer"/>
      {ppt.mode === 'native' && <span className="time" title="PowerPoint Slide Show gốc đang chạy">Có hiệu ứng</span>}
      {ppt.mode === 'static' && <span className="time" title="Không hỗ trợ animation hoặc video nhúng">Slide tĩnh</span>}
      <button className="subtle" aria-pressed={notes} onClick={()=>setNotes(!notes)}><NotebookPen size={14}/> Ghi chú</button>
    </div>
    <div className="ppt-strip">{visible.map(i=><button className={'ppt-thumb '+(i===ppt.index?'selected':'')} key={i} aria-label={'Đến slide '+i} aria-pressed={i===ppt.index} onClick={()=>{if(thumbs[i])ppt.setThumbnailPreview({id,index:i,url:thumbs[i]});void ppt.navigate('goto',i);}} disabled={ppt.navigating}>
      {thumbs[i] ? <img src={thumbs[i]} alt=""/> : <Presentation size={18}/>}<span>{i}</span>
    </button>)}</div>
    {notes&&<div className="ppt-notes">{ppt.slide?.note || 'Không có ghi chú.'}</div>}
  </div>;
}
