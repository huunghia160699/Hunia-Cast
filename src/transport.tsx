import { useState } from 'react';
import { Play, Pause, Square, Repeat, Volume2 } from 'lucide-react';

const format = (n: number) => !Number.isFinite(n) ? '0:00' : Math.floor(n / 60) + ':' + String(Math.floor(n % 60)).padStart(2, '0');
interface TransportProps {
  label: string; name?: string; enabled: boolean; playing: boolean; time: number; duration: number;
  volume: number; onPlay: () => void; onStop: () => void; onSeek: (value: number) => void; onVolume: (value: number) => void;
  loop?: boolean; onLoop?: () => void;
}
export function Transport(p: TransportProps) {
  const [dragTime, setDragTime] = useState<number | null>(null);
  const [dragging, setDragging] = useState(false);
  const duration = Number.isFinite(p.duration) && p.duration > 0 ? p.duration : 0;
  const shownTime = dragging && dragTime !== null ? dragTime : p.time;
  return <div className="media-transport">
    <span className="transport-label" title={p.name || p.label}>{p.label}</span>
    <button className="transport-play" title={p.playing ? 'Tạm dừng ' + p.label : 'Phát ' + p.label} aria-label={p.playing ? 'Tạm dừng ' + p.label : 'Phát ' + p.label} disabled={!p.enabled} onClick={p.onPlay}>{p.playing ? <Pause size={15}/> : <Play size={15}/>}</button>
    <button className="icon-btn" title={'Dừng ' + p.label} aria-label={'Dừng ' + p.label} disabled={!p.enabled} onClick={p.onStop}><Square size={14}/></button>
    <span className="time">{format(shownTime)} / {format(duration)}</span>
    <input className="seek" aria-label={'Tiến trình ' + p.label} type="range" min={0} max={duration || 1} step={0.1} value={Math.max(0, Math.min(shownTime || 0, duration || 1))} disabled={!p.enabled || !duration} onPointerDown={() => { setDragTime(p.time); setDragging(true); }} onPointerUp={() => setDragging(false)} onPointerCancel={() => setDragging(false)} onChange={e => { const value = +e.target.value; setDragTime(value); p.onSeek(value); }}/>
    {p.onLoop ? <button className={'icon-btn loop ' + (p.loop ? 'enabled' : '')} aria-pressed={p.loop} title="Phát lặp" aria-label="Phát lặp âm thanh" onClick={p.onLoop}><Repeat size={15}/></button> : <span className="transport-spacer"/>}
    <Volume2 size={15} className="volume-icon"/><input aria-label={'Âm lượng ' + p.label} className="volume" type="range" min={0} max={100} value={p.volume} onChange={e => p.onVolume(+e.target.value)}/><span className="volume-readout">{p.volume}%</span>
  </div>;
}
