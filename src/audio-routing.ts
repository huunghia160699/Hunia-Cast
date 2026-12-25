export type SinkMedia=HTMLMediaElement & {setSinkId?:(id:string)=>Promise<void>};
export async function routeMedia(media:HTMLMediaElement,id:string) {
  const sink=media as SinkMedia;
  if(sink.setSinkId)await sink.setSinkId(id);
  else if(id)throw new Error('WebView2 không hỗ trợ chọn thiết bị âm thanh.');
}

export function fadeFactor(from:number,to:number,progress:number):number {
  const p=Math.max(0,Math.min(1,progress));
  return Math.max(0,Math.min(1,from+(to-from)*p));
}
