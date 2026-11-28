//! Single-function filter engine. Only the ABI boundary uses unsafe code.
use std::{mem::size_of, panic::{catch_unwind, AssertUnwindSafe}, slice,
    sync::{Mutex, TryLockError, atomic::{AtomicUsize, Ordering}}};
const MAX_CH: usize = 4096;
const MAX_WINDOW: usize = 1_000_000;
const SLOTS: usize = if cfg!(target_pointer_width="32") {256} else {1024};
const TOTAL: usize = if cfg!(target_pointer_width="32") {128<<20} else {512<<20};
const PER: usize = if cfg!(target_pointer_width="32") {32<<20} else {64<<20};
const ARG:i32=-1; const COUNT:i32=-2; const CONFIG:i32=-4; const MEMORY:i32=-5;
const SAMPLE:i32=-6; const LIMIT:i32=-7; const BUSY:i32=-8; const READY:i32=-9; const INTERNAL:i32=-10;
static USED: AtomicUsize = AtomicUsize::new(0);
static REGISTRY: [Mutex<Option<Instance>>; SLOTS] = [const { Mutex::new(None) }; SLOTS];
struct Reservation(usize);
impl Reservation { fn new(n:usize)->Result<Self,i32>{let mut old=USED.load(Ordering::Relaxed); for _ in 0..32 {if n>TOTAL-old{return Err(LIMIT)} match USED.compare_exchange_weak(old,old+n,Ordering::Relaxed,Ordering::Relaxed){Ok(_)=>return Ok(Self(n)),Err(v)=>old=v}} Err(BUSY)} }
impl Drop for Reservation {fn drop(&mut self){USED.fetch_sub(self.0,Ordering::Relaxed);}}
fn exact(x:f64,lo:usize,hi:usize)->bool {x.is_finite()&&x>=lo as f64&&x<=hi as f64&&x.trunc()==x}
fn sample(x:f64)->bool {x.is_finite()&&x.abs()<=1e150}
fn vec_capacity<T>(n:usize)->Result<Vec<T>,i32>{let mut v=Vec::new();v.try_reserve_exact(n).map_err(|_|MEMORY)?;Ok(v)}
#[derive(Default)]
struct Channel { kind:u8, ring:Vec<f64>, pos:usize, used:usize, n:u64, started:bool, b:[f64;3], a:[f64;2], z:[f64;2], alpha:f64, mean:f64, sum:f64, comp:f64 }
impl Channel {
 fn new(p:&[f64])->Result<Self,i32>{let kind=p[0] as u8; let mut c=Self{kind,..Self::default()};
    match kind {
      1|2|3|7=>{let r=p[2]/p[1];if !(p[1]>0.0&&(1e-6..=0.499999).contains(&r)){return Err(CONFIG)}
        let k=(std::f64::consts::PI*r).tan();let kk=k*k;
        if kind==1||kind==2 {let d=1.0+std::f64::consts::SQRT_2*k+kk;c.a=[2.0*(kk-1.0)/d,(1.0-std::f64::consts::SQRT_2*k+kk)/d];let b=if kind==1 {kk/d}else{1.0/d};c.b=[b,if kind==1{2.0*b}else{-2.0*b},b];}
        else {let r2=p[3]/p[1];if !(r2-r>=1e-6&&r2<=0.499999){return Err(CONFIG)}let k2=(std::f64::consts::PI*r2).tan();let bw=k2-k;let prod=k*k2;let d=1.0+bw+prod;c.a=[2.0*(prod-1.0)/d,(1.0-bw+prod)/d];c.b=if kind==3{[bw/d,0.0,-bw/d]}else{[(1.0+prod)/d,c.a[0],(1.0+prod)/d]};}
        let [a1,a2]=c.a;if !(a2.abs()<1.0&&1.0+a1+a2>0.0&&1.0-a1+a2>0.0){return Err(CONFIG)}
      },
      4|8=>{let w=p[4] as usize;if w==0{return Err(CONFIG)}c.ring=vec_capacity(w)?;c.ring.resize(w,0.0);},
      6=>{if !(p[5]>0.0&&p[5]<=1.0){return Err(CONFIG)}c.alpha=p[5];}, _=>{}
    } Ok(c)
 }
 fn reset(&mut self){self.pos=0;self.used=0;self.n=0;self.started=false;self.z=[0.0;2];self.mean=0.0;self.sum=0.0;self.comp=0.0;}
 fn add(&mut self,v:f64){let t=self.sum+v;self.comp+=if self.sum.abs()>=v.abs(){(self.sum-t)+v}else{(v-t)+self.sum};self.sum=t;}
 fn process(&mut self,x:f64)->f64 {match self.kind {
  1|2|3|7=>{let [b0,b1,b2]=self.b;let [a1,a2]=self.a;if !self.started{let y=if self.kind==1||self.kind==7{x}else{0.0};self.z=[y-b0*x,b2*x-a2*y];self.started=true;y}else{let y=b0*x+self.z[0];self.z=[b1*x-a1*y+self.z[1],b2*x-a2*y];y}},
  4|8=>{let v=if self.kind==8{x*x}else{x};if self.used==self.ring.len(){let old=self.ring[self.pos];self.add(-old);}else{self.used+=1;}self.ring[self.pos]=v;self.add(v);self.pos+=1;if self.pos==self.ring.len(){self.pos=0;}let y=(self.sum+self.comp)/self.used as f64;if self.kind==8{y.max(0.0).sqrt()}else{y}},
  5=>{self.n+=1;self.mean+=(x-self.mean)/self.n as f64;self.mean},
  6=>{if !self.started{self.mean=x;self.started=true;}else{self.mean+=self.alpha*(x-self.mean);}self.mean},_=>x}}
}
struct Instance { channels:Vec<Channel>, config:Vec<f64>, _reservation:Reservation }
impl Instance {
 fn new(cfg:&[f64])->Result<Self,i32>{let n=cfg.len()/6;let mut bytes=size_of::<Self>()+n*(size_of::<Channel>()+6*8);let mut ring_values=0usize;
    for p in cfg.chunks_exact(6){if !p.iter().all(|x|x.is_finite())||!exact(p[0],0,8)||!exact(p[4],0,MAX_WINDOW){return Err(CONFIG)}if p[0]==4.0||p[0]==8.0{if p[4]==0.0{return Err(CONFIG)}ring_values=ring_values.checked_add(p[4] as usize).ok_or(LIMIT)?;if ring_values>8_000_000{return Err(LIMIT)}}}
    bytes=bytes.checked_add(ring_values.checked_mul(8).ok_or(LIMIT)?).ok_or(LIMIT)?;if bytes>PER{return Err(LIMIT)}let reservation=Reservation::new(bytes)?;
    let mut channels=vec_capacity(n)?;let mut config=vec_capacity(cfg.len())?;config.extend_from_slice(cfg);for p in cfg.chunks_exact(6){channels.push(Channel::new(p)?);}Ok(Self{channels,config,_reservation:reservation})
 }
}
fn range_ok(p:*const f64,n:usize)->bool {n==0||(!p.is_null()&&(p as usize)%8==0&&(p as usize).checked_add(n*8).is_some())}
fn overlap(a:*const f64,n:usize,b:*const f64,m:usize)->bool {if n==0||m==0{return false}let x=a as usize;let y=b as usize;if x<=y{y-x<n*8}else{x-y<m*8}}
fn run(id:u32,mode:i32,reset:i32,input:&[f64],cfg:&[f64],output:&mut[f64])->i32 {
 let mut slot=match REGISTRY[id as usize-1].try_lock(){Ok(g)=>g,Err(TryLockError::WouldBlock)=>return BUSY,Err(TryLockError::Poisoned(e))=>{if mode==2{let mut g=e.into_inner();*g=None;REGISTRY[id as usize-1].clear_poison();return 0}return INTERNAL}};
 if mode==2{*slot=None;return 0}if mode==1&&slot.as_ref().map(|s|s.channels.len())!=Some(input.len()){return READY}
 if !input.iter().copied().all(sample){return SAMPLE}
 if (mode==0||mode==3)&&slot.as_ref().map(|s|s.config.as_slice())!=Some(cfg){match Instance::new(cfg){Ok(new)=>*slot=Some(new),Err(e)=>return e}}
 let s=match slot.as_mut(){Some(s)=>s,None=>return READY};
 if reset==0&&s.channels.iter().any(|c|c.kind==5&&c.n==u64::MAX)&&(mode==1||mode==3){return LIMIT}
 if reset==1{for c in &mut s.channels{c.reset();}}
 if mode==1||mode==3{for ((c,&x),y) in s.channels.iter_mut().zip(input).zip(output){*y=c.process(x);}}
 0
}
/// # Safety
/// Nonempty arrays must be valid for the declared lengths, aligned, and stable until return.
/// The caller must not access/mutate output concurrently or mutate input/config. No output aliasing.
#[no_mangle]
pub unsafe extern "C" fn LVF_AutoFilter(id:u32,mode:i32,reset:i32,input:*const f64,n:i32,config:*const f64,cn:i32,output:*mut f64,on:i32)->i32 {
 if id==0||id as usize>SLOTS||!(0..=3).contains(&mode)||!(0..=1).contains(&reset){return ARG}
 if !(0..=MAX_CH as i32).contains(&n)||!(0..=MAX_CH as i32).contains(&on)||!(0..=6*MAX_CH as i32).contains(&cn){return COUNT}
 if match mode{2=>n!=0||cn!=0||on!=0||reset!=0,0=>n!=0||on!=0||cn<6||cn%6!=0,1=>n<1||on!=n||cn!=0,_=>n<1||on!=n||cn!=6*n}{return COUNT}
 let (n,cn,on)=(n as usize,cn as usize,on as usize);
 if !range_ok(input,n)||!range_ok(config,cn)||!range_ok(output,on)||overlap(input,n,output,on)||overlap(config,cn,output,on){return ARG}
 match catch_unwind(AssertUnwindSafe(||{
    let a=if n==0{&[]}else{unsafe{slice::from_raw_parts(input,n)}};
    let b=if cn==0{&[]}else{unsafe{slice::from_raw_parts(config,cn)}};
    let c=if on==0{&mut []}else{unsafe{slice::from_raw_parts_mut(output,on)}};
    run(id,mode,reset,a,b,c)
 })){Ok(rc)=>rc,Err(_)=>INTERNAL}
}
#[cfg(target_os="linux")]
#[used]
#[link_section=".fini_array"]
static CLEANUP: extern "C" fn() = {extern "C" fn cleanup(){for slot in &REGISTRY {if let Ok(mut g)=slot.try_lock(){*g=None;}}}cleanup};
// Windows users must explicitly release each instance before unloading the DLL.
