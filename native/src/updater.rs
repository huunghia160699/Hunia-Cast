use serde::Deserialize;
use base64::{Engine,engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature,VerifyingKey};
use std::{io::Read,sync::mpsc};
#[derive(Deserialize)]
struct Envelope{payload:String,signature:String}
#[derive(Deserialize)]
pub struct Manifest{pub version:String,pub url:String,pub sha256:String,pub notes:String}
fn verify(bytes:&[u8],key:&[u8;32])->Result<Manifest,String>{
 let e:Envelope=serde_json::from_slice(bytes).map_err(|e|e.to_string())?;
 let payload=STANDARD.decode(e.payload).map_err(|e|e.to_string())?;
 let sig=Signature::from_slice(&STANDARD.decode(e.signature).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
 VerifyingKey::from_bytes(key).map_err(|e|e.to_string())?.verify_strict(&payload,&sig).map_err(|e|e.to_string())?;
 let m:Manifest=serde_json::from_slice(&payload).map_err(|e|e.to_string())?;
 semver::Version::parse(&m.version).map_err(|e|e.to_string())?;
 if !m.url.starts_with("https://")||m.sha256.len()!=64||!m.sha256.bytes().all(|b|b.is_ascii_hexdigit()){return Err("Metadata không hợp lệ".into());}
 Ok(m)
}
fn fetch_manifest()->Result<Manifest,String>{

 let url=option_env!("HUNIA_CAST_UPDATE_URL").ok_or("Chưa cấu hình máy chủ cập nhật")?;
 let key=option_env!("HUNIA_CAST_UPDATE_PUBLIC_KEY").ok_or("Chưa cấu hình khóa xác minh")?;
 if !url.starts_with("https://"){return Err("Yêu cầu HTTPS".into());}
 let key:[u8;32]=STANDARD.decode(key).map_err(|e|e.to_string())?.try_into().map_err(|_|"Khóa không hợp lệ")?;
 let response=ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).redirects(0).build().get(url).call().map_err(|e|e.to_string())?;
 let mut bytes=Vec::new();response.into_reader().take(262145).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 if bytes.len()>262144{return Err("Metadata quá lớn".into());}
 verify(&bytes,&key)
}
pub fn check()->mpsc::Receiver<Result<String,String>>{
 let(tx,rx)=mpsc::channel();std::thread::spawn(move||{let result=(||{let m=fetch_manifest()?;
 let current=semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e|e.to_string())?;
 let latest=semver::Version::parse(&m.version).map_err(|e|e.to_string())?;
 Ok(if latest>current{format!("Có phiên bản đã xác minh: {}. {}",m.version,m.notes)}else{"Đang sử dụng phiên bản mới nhất".into()})
 })();let _=tx.send(result);
 });rx
}

pub enum DownloadEvent{Progress(u64,Option<u64>),Ready(tempfile::TempPath),Error(String)}
pub fn download()->mpsc::Receiver<DownloadEvent>{
 let(tx,rx)=mpsc::channel();
 std::thread::spawn(move||{
 let result=(||->Result<tempfile::TempPath,String>{
 use sha2::{Sha256,Digest};use std::io::Write;
 let m=fetch_manifest()?;
 let current=semver::Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e|e.to_string())?;
 if semver::Version::parse(&m.version).map_err(|e|e.to_string())?<=current{return Err("Không có phiên bản mới".into());}
 let response=ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(300)).redirects(0).build().get(&m.url).call().map_err(|e|e.to_string())?;
 const LIMIT:u64=512*1024*1024;
 let total=response.header("Content-Length").and_then(|s|s.parse::<u64>().ok());
 if total.is_some_and(|n|n>LIMIT){return Err("Bản cập nhật quá lớn".into());}
 let mut reader=response.into_reader();let mut file=tempfile::Builder::new().prefix("hunia-cast-update-").suffix(".exe").tempfile().map_err(|e|e.to_string())?;
 let mut hash=Sha256::new();let mut buf=[0u8;65536];let mut count=0u64;let mut last=std::time::Instant::now();
 loop{let n=reader.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}count+=n as u64;if count>LIMIT{return Err("Bản cập nhật quá lớn".into());}
 hash.update(&buf[..n]);file.write_all(&buf[..n]).map_err(|e|e.to_string())?;
 if last.elapsed().as_millis()>=200{tx.send(DownloadEvent::Progress(count,total)).map_err(|_|"Đã hủy tải")?;last=std::time::Instant::now();}
 }
 if total.is_some_and(|n|n!=count)||!format!("{:x}",hash.finalize()).eq_ignore_ascii_case(&m.sha256){return Err("SHA-256 hoặc kích thước không khớp".into());}
 file.as_file().sync_all().map_err(|e|e.to_string())?;Ok(file.into_temp_path())
 })();
 let _=tx.send(match result{Ok(path)=>DownloadEvent::Ready(path),Err(e)=>DownloadEvent::Error(e)});
 });rx
}
