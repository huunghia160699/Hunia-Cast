import { useEffect, useRef, useState } from 'react';
import { native } from './native';

/** Drop obsolete frames, reuse a single canvas and never capture the desktop. */
export function WindowFeed({ token, fit, preview = false, slowPreview = false, onReady, onFailure, onUnavailable }: {
  token: string; fit: 'contain' | 'cover'; preview?: boolean; slowPreview?: boolean;
  onReady?: () => void; onFailure?: () => void; onUnavailable?: () => void;
}) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const previewThrottled = useRef(slowPreview);
  previewThrottled.current = slowPreview;
  const callbacks = useRef({ onReady, onFailure, onUnavailable });
  callbacks.current = { onReady, onFailure, onUnavailable };
  const [message, setMessage] = useState('Đang nhận hình cửa sổ…');
  useEffect(() => {
    let stopped = false, after = 0, first = false, displaying = false, timedOut = false;
    let timer = 0;
    const start = performance.now();
    const context = canvas.current?.getContext('2d', { alpha: false, desynchronized: true });
    const clear = () => {
      const c = canvas.current;
      if (c) context?.clearRect(0, 0, c.width, c.height);
      after = 0;
    };
    const poll = async () => {
      if (stopped) return;
      const began = performance.now();
      let received = false, failed = false;
      try {
        const data = await native.captureFrame(token, after);
        if (stopped) return;
        if (data.byteLength > 4) {
          const seq = new DataView(data).getUint32(0, true);
          const bitmap = await createImageBitmap(new Blob([new Uint8Array(data, 4)], { type: 'image/jpeg' }));
          try {
            const c = canvas.current;
            if (stopped || !c) return;
            if (c.width !== bitmap.width) c.width = bitmap.width;
            if (c.height !== bitmap.height) c.height = bitmap.height;
            context?.drawImage(bitmap, 0, 0);
            after = seq;
            received = true;
            first = true;
            if (!displaying) { displaying = true; setMessage(''); callbacks.current.onReady?.(); }
          } finally { bitmap.close(); }
        }
      } catch (error) {
        if (stopped) return;
        failed = true;
        clear();
        if (displaying) { displaying = false; callbacks.current.onUnavailable?.(); }
        setMessage(String(error));
      }
      if (stopped) return;
      if (!first && !timedOut && performance.now() - start > 8000) {
        timedOut = true;
        callbacks.current.onFailure?.();
        setMessage('Chưa nhận được hình. Hãy mở cửa sổ và chọn lại.');
        if (!preview) return;
      }
      // Schedule against the whole cycle, not an extra fixed delay after decoding.
      // Output has priority; preview reads fewer frames while the projector is live.
      const period = preview ? (previewThrottled.current ? 100 : 42) : 33;
      const cadence = received || preview ? period : 16;
      const delay = failed ? 200 : Math.max(4, cadence - (performance.now() - began));
      timer = window.setTimeout(poll, delay);
    };
    void poll();
    return () => { stopped = true; window.clearTimeout(timer); };
  }, [token, preview]);
  return <div className="window-feed">
    <canvas ref={canvas} className="window-feed-canvas" style={{ objectFit: fit }} aria-label={preview ? 'Xem trước cửa sổ' : undefined}/>
    {preview && message && <div className="window-feed-message">{message}</div>}
  </div>;
}
