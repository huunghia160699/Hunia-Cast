import { useEffect, useRef, useState } from 'react';
import { native } from './native';

/** Drop obsolete frames, reuse a single canvas and never capture the desktop. */
export function WindowFeed({ token, fit, preview = false, onReady, onFailure, onUnavailable }: {
  token: string; fit: 'contain' | 'cover'; preview?: boolean;
  onReady?: () => void; onFailure?: () => void; onUnavailable?: () => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const callbacks = useRef({ onReady, onFailure, onUnavailable });
  callbacks.current = { onReady, onFailure, onUnavailable };
  const [message, setMessage] = useState('Đang nhận hình cửa sổ…');
  useEffect(() => {
    let stopped = false, after = 0, first = false, displaying = false;
    let timer = 0;
    const start = performance.now();
    const clear = () => {
      const c = canvas.current;
      if (c) c.getContext('2d')?.clearRect(0, 0, c.width, c.height);
      after = 0;
    };
    const poll = async () => {
      if (stopped) return;
      try {
        const data = await native.captureFrame(token, after);
        if (stopped) return;
        if (data.byteLength > 4) {
          const seq = new DataView(data).getUint32(0, true);
          const bitmap = await createImageBitmap(new Blob([data.slice(4)], { type: 'image/jpeg' }));
          try {
            const c = canvas.current;
            if (stopped || !c) return;
            if (c.width !== bitmap.width) c.width = bitmap.width;
            if (c.height !== bitmap.height) c.height = bitmap.height;
            c.getContext('2d', { alpha: false })?.drawImage(bitmap, 0, 0);
            after = seq;
            setMessage('');
            first = true;
            if (!displaying) { displaying = true; callbacks.current.onReady?.(); }
          } finally { bitmap.close(); }
        }
      } catch (error) {
        if (stopped) return;
        clear();
        if (displaying) { displaying = false; callbacks.current.onUnavailable?.(); }
        setMessage(String(error));
      }
      if (stopped) return;
      if (!first && performance.now() - start > 8000) {
        callbacks.current.onFailure?.();
        setMessage('Chưa nhận được hình. Hãy mở cửa sổ và chọn lại.');
        if (!preview) return;
      }
      timer = window.setTimeout(poll, 70);
    };
    void poll();
    return () => { stopped = true; window.clearTimeout(timer); };
  }, [token, preview]);
  return <div className="window-feed">
    <canvas ref={canvas} className="window-feed-canvas" style={{ objectFit: fit }} aria-label={preview ? 'Xem trước cửa sổ' : undefined}/>
    {preview && message && <div className="window-feed-message">{message}</div>}
  </div>;
}
