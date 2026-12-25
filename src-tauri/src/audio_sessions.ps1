$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[Text.Encoding]::UTF8
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
namespace HuniaAudio {
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Enumerator {}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("A95664D2-9614-4F35-A746-DE8DB63617E6")] interface IEnum {
  void EnumAudioEndpoints(int flow,uint mask,out IDevices devices);
  void GetDefaultAudioEndpoint(int flow,int role,out IDevice device);
}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("0BD7A1BE-7A1A-44DB-8397-C0A0D020F02D")] interface IDevices {void GetCount(out uint n);void Item(uint n,out IDevice device);}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("D666063F-1587-4E43-81F1-B948E807363F")] interface IDevice {
  void Activate(ref Guid iid,uint context,IntPtr p,[MarshalAs(UnmanagedType.IUnknown)]out object result);
}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F")] interface IManager {
  void GetAudioSessionControl(ref Guid g,uint flags,out IntPtr p);
  void GetSimpleAudioVolume(ref Guid g,uint flags,out IntPtr p);
  void GetSessionEnumerator(out ISessions s);
}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8")] interface ISessions {void GetCount(out int n);void GetSession(int i,out IControl c);}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("F4B1A599-7266-4319-A8CA-E70ACB11E8CD")] interface IControl {
  void GetState(out int s);
  void GetDisplayName([MarshalAs(UnmanagedType.LPWStr)]out string name);
  void SetDisplayName([MarshalAs(UnmanagedType.LPWStr)]string name,ref Guid ctx);
  void GetIconPath([MarshalAs(UnmanagedType.LPWStr)]out string path);
  void SetIconPath([MarshalAs(UnmanagedType.LPWStr)]string path,ref Guid ctx);
  void GetGroupingParam(out Guid g);
  void SetGroupingParam(ref Guid g,ref Guid ctx);
  void RegisterAudioSessionNotification(IntPtr p);
  void UnregisterAudioSessionNotification(IntPtr p);
}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D")] interface IControl2 {
  void GetState(out int s);
  void GetDisplayName([MarshalAs(UnmanagedType.LPWStr)]out string name);
  void SetDisplayName([MarshalAs(UnmanagedType.LPWStr)]string name,ref Guid ctx);
  void GetIconPath([MarshalAs(UnmanagedType.LPWStr)]out string path);
  void SetIconPath([MarshalAs(UnmanagedType.LPWStr)]string path,ref Guid ctx);
  void GetGroupingParam(out Guid g);
  void SetGroupingParam(ref Guid g,ref Guid ctx);
  void RegisterAudioSessionNotification(IntPtr p);
  void UnregisterAudioSessionNotification(IntPtr p);
  void GetSessionIdentifier([MarshalAs(UnmanagedType.LPWStr)]out string id);
  void GetSessionInstanceIdentifier([MarshalAs(UnmanagedType.LPWStr)]out string id);
  void GetProcessId(out uint pid);
  [PreserveSig] int IsSystemSoundsSession();
}
[ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8")] interface IVolume {
  void SetMasterVolume(float v,ref Guid ctx);
  void GetMasterVolume(out float v);
  void SetMute([MarshalAs(UnmanagedType.Bool)]bool muted,ref Guid ctx);
  void GetMute([MarshalAs(UnmanagedType.Bool)]out bool muted);
}
public class Session {public string id{get;set;} public string name{get;set;} public uint pid{get;set;} public float volume{get;set;} public bool muted{get;set;}}
public static class Mixer {
 public static Session[] Run(string action,string wanted,float value){
  List<Session> result=new List<Session>(); bool found=false;
  IEnum e=(IEnum)new Enumerator(); IDevices devices;
  e.EnumAudioEndpoints(0,1,out devices); uint count;devices.GetCount(out count);
  for(uint d=0;d<count;d++){
   IDevice device;devices.Item(d,out device); object obj;Guid guid=typeof(IManager).GUID;
   device.Activate(ref guid,23,IntPtr.Zero,out obj); IManager mgr=(IManager)obj;ISessions sessions;mgr.GetSessionEnumerator(out sessions);int n;sessions.GetCount(out n);
   for(int i=0;i<n;i++){
    try{
     IControl c;sessions.GetSession(i,out c); IControl2 c2=(IControl2)c; IVolume v=(IVolume)c;
     string id,name;uint pid;int state;c2.GetState(out state);if(state==2)continue;c2.GetSessionInstanceIdentifier(out id);c2.GetProcessId(out pid);
     if(action!="list"&&id!=wanted)continue;
     if(action=="volume"||action=="mute"){Guid ctx=Guid.Empty;if(action=="volume")v.SetMasterVolume(value,ref ctx);else v.SetMute(value>0.5f,ref ctx);found=true;}
     c2.GetDisplayName(out name);if(String.IsNullOrWhiteSpace(name)){try{name=Process.GetProcessById((int)pid).ProcessName;}catch{name=pid==0?"System sounds":"Process "+pid;}}
     float vol;bool muted;v.GetMasterVolume(out vol);v.GetMute(out muted);result.Add(new Session{id=id,name=name,pid=pid,volume=vol,muted=muted});
    }catch(COMException){if(action!="list")throw;}
   }
  }
  if(action!="list"&&!found)throw new InvalidOperationException("Audio session ended");
  return result.ToArray();
 }
}
}
'@
$value=[float]::Parse($env:HUNIA_AUDIO_VALUE,[Globalization.CultureInfo]::InvariantCulture)
$result=[HuniaAudio.Mixer]::Run($env:HUNIA_AUDIO_ACTION,$env:HUNIA_AUDIO_ID,$value)
ConvertTo-Json -InputObject @($result) -Compress -Depth 3
