import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { native, type OutputFrame } from './native';

export function ProjectionView() {
  const [current, setCurrent] = useState<OutputFrame | null>(null);
  useEffect(() => {
    let closed = false;
    let revision = 0;
    const refresh = async () => {
      const data = await native.projectionFrame().catch(() => null);
      if (!closed && data && data.revision >= revision) { revision = data.revision; setCurrent(data); }
    };
    const unlisten = listen<number>('projection-changed', () => void refresh());
    void unlisten.then(() => refresh());
    return () => { closed = true; void unlisten.then(f => f()); };
  }, []);
  function ready() {
    if (!current) return;
    // Wait for paint before revealing the audience window.
    requestAnimationFrame(() => requestAnimationFrame(() => void native.projectionReady(current.revision).catch(() => {})));
  }
  useEffect(() => { if (current && current.frame.kind !== 'image') ready(); }, [current]);
  const frame = current?.frame;
  return <div className="audience-screen">
    {frame?.kind === 'image' && frame.dataUrl && <img key={current?.revision} src={frame.dataUrl} style={{objectFit: frame.fit}} alt="" onLoad={ready}/>}
    {frame?.kind === 'test' && <div className="test-pattern"><div className="test-bars">{['#fff','#fbdf24','#25d9da','#26dc55','#d325c5','#ef2525','#2353ef'].map(c => <div style={{background:c}} key={c}/>)}</div><div className="test-center"><strong>Hunia Cast</strong><span>KIỂM TRA MÁY CHIẾU</span><span className="test-size">Hunia Cast · Output</span></div><div className="test-bottom"/></div>}
  </div>;
}
