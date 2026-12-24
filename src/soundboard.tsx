import { useEffect, useRef, useState } from 'react';
import { Flag, Hand, Gift, Music, Users, PartyPopper, Plus, Play, Pause, Square, Repeat, Volume2, Ellipsis, AudioLines, Upload, Trash2, Pencil } from 'lucide-react';

type Sound = { id: string; name: string; color: string; icon: string; url?: string; fileName?: string };
const initial: Sound[] = [
  { id: 'anthem', name: 'Quốc ca', color: 'red', icon: 'flag' },
  { id: 'applause', name: 'Vỗ tay', color: 'amber', icon: 'hand' },
  { id: 'awards', name: 'Trao thưởng', color: 'purple', icon: 'gift' },
  { id: 'background', name: 'Nhạc nền', color: 'blue', icon: 'music' },
  { id: 'welcome', name: 'Đón khách', color: 'teal', icon: 'users' },
  { id: 'opening', name: 'Khai mạc', color: 'pink', icon: 'party' },
];
const icons = { flag: Flag, hand: Hand, gift: Gift, music: Music, users: Users, party: PartyPopper };
const format = (n: number) => !Number.isFinite(n) ? '0:00' : Math.floor(n / 60) + ':' + String(Math.floor(n % 60)).padStart(2, '0');

export function Soundboard({ notify }: { notify: (text: string) => void }) {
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
    else setSounds(prev => [...prev, { id: crypto.randomUUID(), name: file.name.replace(/\.[^.]+$/, ''), color: 'blue', icon: 'music', url, fileName: file.name }]);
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
  return <section className="panel soundboard">
    <div className="panel-head"><div className="panel-title"><AudioLines size={18}/><h2>Âm thanh nhanh</h2><span className="count">{sounds.filter(s => s.url).length}/{sounds.length}</span></div><button className="subtle" onClick={() => choose(null)}><Plus size={15}/> Thêm âm thanh</button></div>
    <input ref={input} type="file" accept="audio/*,.mp3,.wav,.ogg,.m4a,.aac,.flac,.wma,.opus" hidden onChange={e => { const file = e.target.files?.[0]; if (file) attach(file); e.target.value = ''; }}/>
    <audio ref={audio} preload="metadata" onPlay={() => setPlaying(true)} onPause={() => setPlaying(false)} onEnded={() => setPlaying(false)} onTimeUpdate={e => setTime(e.currentTarget.currentTime)} onLoadedMetadata={e => setDuration(e.currentTarget.duration)} onError={() => { setPlaying(false); notify('Không đọc được tệp âm thanh.'); }}/>
    <div className="sound-grid">{sounds.map(sound => {
      const Icon = icons[sound.icon as keyof typeof icons] || Music;
      return <div className={'sound-pad ' + sound.color + (active === sound.id && playing ? ' playing' : '')} key={sound.id}>
        <button className="sound-main" onClick={() => void play(sound)} title={sound.fileName || 'Chọn tệp âm thanh cho ' + sound.name}>
          <span className="sound-icon"><Icon size={23}/></span>
          <span className="sound-label">{sound.name}</span><small>{active === sound.id && playing ? 'Đang phát' : sound.url ? 'Sẵn sàng' : 'Chọn tệp'}</small>
          <span className="pad-action">{sound.url ? active === sound.id && playing ? <Pause size={14}/> : <Play size={14}/> : <Plus size={14}/>}</span>
        </button>
        <button className="pad-menu icon-btn" title={'Tùy chỉnh ' + sound.name} aria-label={'Tùy chỉnh ' + sound.name} onClick={() => setMenu(menu === sound.id ? null : sound.id)}><Ellipsis size={17}/></button>
        {menu === sound.id && <><button className="dismiss-menu" aria-label="Đóng tùy chỉnh" onClick={() => setMenu(null)}/><div className="pad-popover"><button onClick={() => choose(sound.id)}><Upload size={14}/> Chọn tệp</button><button onClick={() => { setRenaming(sound.id); setLabel(sound.name); setMenu(null); }}><Pencil size={14}/> Đổi tên</button><button onClick={() => remove(sound.id)}><Trash2 size={14}/> {initial.some(s => s.id === sound.id) ? 'Bỏ tệp' : 'Xóa nút'}</button></div></>}
        {renaming === sound.id && <form className="rename-form" onSubmit={e => { e.preventDefault(); if (label.trim()) setSounds(prev => prev.map(s => s.id === sound.id ? { ...s, name: label.trim() } : s)); setRenaming(null); }}><input autoFocus value={label} onChange={e => setLabel(e.target.value)} aria-label="Tên nút"/><button type="submit">Lưu</button><button type="button" onClick={() => setRenaming(null)}>Hủy</button></form>}
      </div>;
    })}</div>
    <div className="audio-transport">
      <button className="transport-play" title={playing ? 'Tạm dừng' : 'Phát'} disabled={!current?.url} onClick={() => current && void play(current)}>{playing ? <Pause size={17}/> : <Play size={17}/>}</button>
      <button className="icon-btn" title="Dừng" disabled={!current?.url} onClick={stop}><Square size={16}/></button>
      <div className="audio-name"><strong>{current?.name ?? 'Chưa chọn âm thanh'}</strong><small>{current?.fileName ?? 'Thêm file âm thanh của bạn'}</small></div>
      <span className="time">{format(time)} / {format(duration)}</span>
      <input aria-label="Vị trí phát âm thanh" className="seek" type="range" min={0} max={Number.isFinite(duration) && duration > 0 ? duration : 1} step={0.1} value={time} disabled={!duration || !Number.isFinite(duration)} onChange={e => { if (audio.current) { audio.current.currentTime = +e.target.value; setTime(+e.target.value); } }}/>
      <button className={'icon-btn loop ' + (loop ? 'enabled' : '')} aria-pressed={loop} title="Phát lặp" onClick={() => setLoop(!loop)}><Repeat size={17}/></button>
      <Volume2 size={17} className="volume-icon"/><input aria-label="Âm lượng" className="volume" type="range" min={0} max={100} value={volume} onChange={e => setVolume(+e.target.value)}/><span className="volume-readout">{volume}%</span>
    </div>
  </section>;
}
