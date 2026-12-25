import { useEffect, useRef, useState } from 'react';
import { Transport } from './transport';
import { createPortal } from 'react-dom';
import { Plus, Play, Pause, Ellipsis, AudioLines, Upload, Trash2, Pencil } from 'lucide-react';

type Sound = { id: string; name: string; url?: string; fileName?: string };
const initial: Sound[] = [
  { id: 'anthem', name: 'Quốc ca' },
  { id: 'applause', name: 'Vỗ tay' },
  { id: 'awards', name: 'Trao thưởng' },
  { id: 'background', name: 'Nhạc nền' },
  { id: 'welcome', name: 'Đón khách' },
  { id: 'opening', name: 'Khai mạc' },
];

export function Soundboard({ notify, transportHost }: { notify: (text: string) => void; transportHost?:HTMLElement|null }) {
  const [sounds, setSounds] = useState(initial);
  const [active, setActive] = useState<string | null>(null);
  const [playing, setPlaying] = useState(false);
  const [volume, setVolume] = useState(75);
  const [loop, setLoop] = useState(false);
  const [time, setTime] = useState(0);
  const [duration, setDuration] = useState(0);
  const [menu, setMenu] = useState<string | null>(null);
  const [renaming, setRenaming] = useState<string | null>(null);
  const [label, setLabel] = useState('');
  const audio = useRef<HTMLAudioElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const target = useRef<string | null>(null);
  const urls = useRef(new Set<string>());
  useEffect(() => () => { for (const url of urls.current) URL.revokeObjectURL(url); urls.current.clear(); }, []);
  useEffect(() => { if (audio.current) { audio.current.volume = volume / 100; audio.current.loop = loop; } }, [volume, loop]);
  const current = sounds.find(s => s.id === active);
  function choose(id: string | null) { target.current = id; setMenu(null); input.current?.click(); }
  function stop() { const a = audio.current; if (a) { a.pause(); a.currentTime = 0; } setPlaying(false); setTime(0); }
  function remove(id: string) {
    if (active === id) { stop(); audio.current?.removeAttribute('src'); audio.current?.load(); setActive(null); setDuration(0); }
    const old = sounds.find(s => s.id === id);
    if (old?.url) { URL.revokeObjectURL(old.url); urls.current.delete(old.url); }
    setSounds(prev => initial.some(s => s.id === id) ? prev.map(s => s.id === id ? { ...s, url: undefined, fileName: undefined } : s) : prev.filter(s => s.id !== id));
    setMenu(null);
  }
  function attach(file: File) {
    if (!file.type.startsWith('audio/') && !/\.(mp3|wav|ogg|m4a|aac|flac|wma|opus)$/i.test(file.name)) { notify('Vui lòng chọn tệp âm thanh.'); return; }
    const id = target.current;
    const old = sounds.find(s => s.id === id);
    if (id && active === id) { stop(); audio.current?.removeAttribute('src'); audio.current?.load(); setActive(null); setDuration(0); }
    if (old?.url) { URL.revokeObjectURL(old.url); urls.current.delete(old.url); }
    const url = URL.createObjectURL(file);
    urls.current.add(url);
    if (id) setSounds(prev => prev.map(s => s.id === id ? { ...s, url, fileName: file.name } : s));
    else setSounds(prev => [...prev, { id: crypto.randomUUID(), name: file.name.replace(/\.[^.]+$/, ''), url, fileName: file.name }]);
  }
  async function play(sound: Sound) {
    if (!sound.url) { choose(sound.id); return; }
    const a = audio.current;
    if (!a) return;
    if (active === sound.id && !a.paused) { a.pause(); return; }
    if (active !== sound.id || a.getAttribute('src') !== sound.url) {
      a.pause(); a.src = sound.url; setActive(sound.id); setTime(0); setDuration(0);
    }
    try { await a.play(); } catch { notify('Không phát được âm thanh. Hãy kiểm tra định dạng tệp.'); }
  }
  return <section className="panel soundboard soundboard-column">
    {transportHost && createPortal(<Transport label="Âm thanh" name={current?.name} enabled={!!current?.url} playing={playing} time={time} duration={duration} volume={volume}
      onPlay={() => { if (current) void play(current); }} onStop={stop} onSeek={value => { if (audio.current) { audio.current.currentTime = value; setTime(value); } }}
      onVolume={value => { setVolume(value); if (audio.current) audio.current.volume = value / 100; }} loop={loop} onLoop={() => setLoop(!loop)}/>,transportHost)}
    <div className="panel-head"><div className="panel-title"><AudioLines size={15}/><h2>Âm thanh nhanh</h2></div><button className="subtle" aria-label="Thêm âm thanh" title="Thêm âm thanh" onClick={() => choose(null)}><Plus size={14}/></button></div>
    <input ref={input} type="file" accept="audio/*,.mp3,.wav,.ogg,.m4a,.aac,.flac,.wma,.opus" hidden onChange={e => { const file = e.target.files?.[0]; if (file) attach(file); e.target.value = ''; }}/>
    <audio ref={audio} preload="metadata" onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} onEnded={() => setPlaying(false)} onTimeUpdate={e => setTime(e.currentTarget.currentTime)} onLoadedMetadata={e => setDuration(e.currentTarget.duration)} onError={() => { setPlaying(false); notify('Không đọc được tệp âm thanh.'); }}/>
    <div className="sound-grid">{sounds.map(sound => {
      return <div className={'sound-pad' + (sound.url ? ' loaded' : ' empty') + (active === sound.id ? ' current' : '') + (active === sound.id && playing ? ' playing' : '')} key={sound.id}>
        <button className="sound-main" onClick={() => void play(sound)} aria-label={(sound.url ? active === sound.id && playing ? 'Tạm dừng ' : 'Phát ' : 'Chọn tệp cho ') + sound.name} title={sound.fileName || 'Chọn tệp âm thanh cho ' + sound.name}>
          <span className="pad-action">{sound.url ? active === sound.id && playing ? <Pause size={14}/> : <Play size={14}/> : <Plus size={14}/>}</span>
          <span className="sound-label">{sound.name}</span>
        </button>
        <button className="pad-menu icon-btn" title={'Tùy chỉnh ' + sound.name} aria-label={'Tùy chỉnh ' + sound.name} onClick={() => setMenu(menu === sound.id ? null : sound.id)}><Ellipsis size={15}/></button>
        {menu === sound.id && <><button className="dismiss-menu" aria-label="Đóng tùy chỉnh" onClick={() => setMenu(null)}/><div className="pad-popover"><button onClick={() => choose(sound.id)}><Upload size={14}/> Chọn tệp</button><button onClick={() => { setRenaming(sound.id); setLabel(sound.name); setMenu(null); }}><Pencil size={14}/> Đổi tên</button><button onClick={() => remove(sound.id)}><Trash2 size={14}/> {initial.some(s => s.id === sound.id) ? 'Bỏ tệp' : 'Xóa nút'}</button></div></>}
        {renaming === sound.id && <form className="rename-form" onSubmit={e => { e.preventDefault(); if (label.trim()) setSounds(prev => prev.map(s => s.id === sound.id ? { ...s, name: label.trim() } : s)); setRenaming(null); }}><input autoFocus value={label} onChange={e => setLabel(e.target.value)} aria-label="Tên nút"/><button type="submit">Lưu</button><button type="button" onClick={() => setRenaming(null)}>Hủy</button></form>}
      </div>;
    })}</div>

  </section>;
}


