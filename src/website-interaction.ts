import {useEffect,useRef,type RefObject} from 'react';
import {getCurrentWindow} from '@tauri-apps/api/window';
import {desktop,native} from './native';

import {physicalBounds} from './website-bounds';
// Serialize dock/undock operations so cleanup cannot overtake a subsequent mode switch.
export function useWebsiteInteraction(id:string|null,frame:RefObject<HTMLDivElement|null>,onError:(error:string)=>void){
 const queue=useRef<Promise<unknown>>(Promise.resolve());
 const errorRef=useRef(onError);errorRef.current=onError;
 useEffect(()=>{
  if(!desktop||!id||!frame.current)return;
  let alive=true,last='',timer=0;
  const node=frame.current;
  const submit=(force=false)=>{
   window.clearTimeout(timer);
   timer=window.setTimeout(()=>{
    if(!alive)return;
    const b=physicalBounds(node.getBoundingClientRect(),window.devicePixelRatio||1);
    const key=JSON.stringify(b);
    if(!force&&key===last)return;
    last=key;
    queue.current=queue.current.catch(()=>{}).then(async()=>{
     if(!alive)return;
     try{await native.websiteDock(id,b);}catch(e){if(alive)errorRef.current(String(e));}
    });
   },35);
  };
  const observer=new ResizeObserver(()=>submit());observer.observe(node);
  const moved=getCurrentWindow().onMoved(()=>submit(true));
  const resized=getCurrentWindow().onResized(()=>submit(true));
  const scroll=()=>submit(true);
  window.addEventListener('scroll',scroll,true);
  window.addEventListener('resize',scroll);
  submit(true);
  // A status message or sibling panel may move the frame without resizing it.
  const poll=window.setInterval(()=>submit(),250);
  return()=>{
   alive=false;window.clearTimeout(timer);window.clearInterval(poll);observer.disconnect();
   window.removeEventListener('scroll',scroll,true);window.removeEventListener('resize',scroll);
   void moved.then(f=>f()).catch(()=>{});void resized.then(f=>f()).catch(()=>{});
   queue.current=queue.current.catch(()=>{}).then(()=>native.websiteDock(id,null)).catch(()=>{});
  };
 },[id,frame]);
}
