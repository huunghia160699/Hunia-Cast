export type MixChannel='video'|'background'|'effects'|'master';
export type AudioBus='background'|'effects';
export type MixerState={levels:Record<MixChannel,number>;muted:Record<MixChannel,boolean>};
export const defaultMixer:MixerState={levels:{video:100,background:100,effects:100,master:100},muted:{video:false,background:false,effects:false,master:false}};
export function audioBus(sound:{id:string;bus?:AudioBus}):AudioBus {
 return sound.bus==='background'||sound.bus==='effects'?sound.bus:['background','welcome'].includes(sound.id)?'background':'effects';
}
export function effectiveGain(mix:MixerState,channel:Exclude<MixChannel,'master'>,local=100,fade=1):number{
 if(mix.muted.master||mix.muted[channel])return 0;
 const clamp=(n:number)=>Number.isFinite(n)?Math.max(0,Math.min(100,n))/100:0;
 return clamp(mix.levels.master)*clamp(mix.levels[channel])*clamp(local)*Math.max(0,Math.min(1,Number.isFinite(fade)?fade:0));
}
export function restoreMixer(input:unknown):MixerState{
 const data=input as Partial<MixerState>|undefined;
 const levels={...defaultMixer.levels},muted={...defaultMixer.muted};
 for(const key of Object.keys(levels) as MixChannel[]){
  const n=data?.levels?.[key];if(typeof n==='number'&&Number.isFinite(n))levels[key]=Math.max(0,Math.min(100,Math.round(n)));
  muted[key]=data?.muted?.[key]===true;
 }
 return {levels,muted};
}
