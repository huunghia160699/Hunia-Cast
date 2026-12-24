import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { native, type OutputFrame } from './native';

type Layers = { current: OutputFrame | null; pending: OutputFrame | null };

export function ProjectionView() {
  const [layers, setLayers] = useState<Layers>({ current: null, pending: null });
  const latest = useRef(0);
  useEffect(() => {
    let closed = false;
    const refresh = async () => {
      const data = await native.projectionFrame().catch(() => null);
      if (closed || !data || data.revision <= latest.current) return;
      latest.current = data.revision;
      // Non-image frames need no decoding; replace in one React commit.
      setLayers(prev => data.frame.kind === 'image'
        ? { ...prev, pending: data }
        : { current: data, pending: null });
    };
    const unlisten = listen<number>('projection-changed', () => void refresh());
    void unlisten.then(() => refresh());
    return () => { closed = true; void unlisten.then(f => f()); };
  }, []);

  async function reveal(image: HTMLImageElement, data: OutputFrame) {
    try {
      await image.decode();
    } catch {
      reject(data);
      return;
    }
    if (data.revision !== latest.current) return;
    // The decoded image already exists in a hidden layer; retain the same DOM
    // node and make it visible atomically with removal of the old layer.
    setLayers(prev => prev.pending?.revision === data.revision
      ? { current: data, pending: null } : prev);
  }
  function reject(data: OutputFrame) {
    if (data.revision !== latest.current) return;
    setLayers(prev => prev.pending?.revision === data.revision ? { ...prev, pending: null } : prev);
    void native.projectionRejected(data.revision).catch(() => {});
  }

  useEffect(() => {
    if (!layers.current) return;
    const revision = layers.current.revision;
    let second = 0;
    const first = requestAnimationFrame(() => {
      second = requestAnimationFrame(() => {
        void native.projectionReady(revision).catch(() => {});
      });
    });
    return () => { cancelAnimationFrame(first); cancelAnimationFrame(second); };
  }, [layers.current]);

  return <div className="audience-screen">
    {[layers.current, layers.pending].map(data => {
      if (!data) return null;
      const frame = data.frame;
      const pending = layers.pending?.revision === data.revision;
      return <div key={data.revision} className={'audience-layer' + (pending ? ' pending' : '')} aria-hidden={pending}>
        {frame.kind === 'image' && frame.dataUrl && <img src={frame.dataUrl} style={{objectFit: frame.fit}} alt="" onLoad={pending ? e => void reveal(e.currentTarget, data) : undefined} onError={pending ? () => reject(data) : undefined}/>}
        {frame.kind === 'test' && <div className="test-pattern"><div className="test-bars">{['#fff','#fbdf24','#25d9da','#26dc55','#d325c5','#ef2525','#2353ef'].map(c => <div style={{background:c}} key={c}/>)}</div><div className="test-center"><strong>Hunia Cast</strong><span>KIỂM TRA MÁY CHIẾU</span><span className="test-size">Hunia Cast · Output</span></div><div className="test-bottom"/></div>}
      </div>;
    })}
  </div>;
}
