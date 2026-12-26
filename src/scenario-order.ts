export type Cue = { id: string; sourceId?: string; name: string; url: string; type: 'image' | 'video' | 'ppt' | 'pdf' | 'website' | 'shortcut'; missing?: boolean; file?: File };
export function moveCue(items: Cue[], id: string, target: string | null, after: boolean, copyId?: string): Cue[] {
  const item = items.find(m => m.id === id);
  if (!item || (!copyId && target === id)) return items;
  const result = copyId ? [...items] : items.filter(m => m.id !== id);
  const index = target === null ? -1 : result.findIndex(m => m.id === target);
  result.splice(index < 0 ? result.length : index + Number(after), 0, copyId ? {...item, id:copyId, sourceId:item.sourceId ?? item.id} : item);
  return result;
}
