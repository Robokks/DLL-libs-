#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Step {
    pub id: u32,
    pub gear: i32,
    pub interlock: u32,
    pub block: u32,
    pub repeats: u32,
    pub speed: f64,
    pub torque: f64,
    pub speed_ramp: f64,
    pub torque_ramp: f64,
    pub dwell_ms: u64,
    pub log_ramp_ms: u32,
    pub log_deramp_ms: u32,
    pub log_dwell_ms: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Config {
    pub cycles: u32,
    pub drive_off_shift: u32,
    pub gear_rpm: f64,
    pub zero_torque: f64,
    pub gear_speed_tol: f64,
    pub gear_ramp: f64,
    pub recovery_speed_ramp: f64,
    pub recovery_torque_ramp: f64,
    pub max_gap_ms: u64,
    pub handshake_timeout_ms: u64,
    pub speed_limit: f64,
    pub torque_limit: f64,
    pub speed_tolerance: f64,
    pub torque_tolerance: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfileIn {
    pub now_ms: u64,
    pub command_id: u64,
    pub command: u32,
    pub jump_step: u32,
    pub actual_gear: i32,
    pub actual_speed: f64,
    pub actual_torque: f64,
    pub feedback_valid: u32,
    pub drive_ready: u32,
    pub drive_off: u32,
    pub drive_permit: u32,
    pub shift_safe: u32,
    pub ack_id: u64,
    pub ack_kind: u32,
    pub ack_ok: u32,
    pub external_fault: u32,
    pub ramp_phase: u32,
    pub speed_phase: u32,
    pub torque_phase: u32,
    pub internal_enable: u32,
    pub internal_scurve: u32,
    pub override_speed: f64,
    pub override_torque: f64,
    pub override_dwell_ms: u64,
    pub override_speed_ramp: f64,
    pub override_torque_ramp: f64,
    pub dwell_hold: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ProfileOut {
    pub state: u32,
    pub step_id: u32,
    pub block_id: u32,
    pub block_cycle: u32,
    pub profile_cycle: u32,
    pub gear: i32,
    pub interlock: u32,
    pub request_id: u64,
    pub request_kind: u32,
    pub command_ack: u64,
    pub command_result: i32,
    pub speed: f64,
    pub torque: f64,
    pub speed_ramp: f64,
    pub torque_ramp: f64,
    pub valid: u32,
    pub drive_on: u32,
    pub drive_off: u32,
    pub dwell_ms: u64,
    pub remaining_ms: u64,
    pub total_dwell_ms: u64,
    pub log_trigger: u32,
    pub log_id: u64,
    pub ramp_count: u64,
    pub deramp_count: u64,
    pub speed_error: f64,
    pub torque_error: f64,
    pub monitor_valid: u32,
    pub timing_gap: u32,
    pub checkpoint_request: u32,
    pub internal_speed: f64,
    pub internal_torque: f64,
    pub internal_valid: u32,
    pub internal_over: u32,
    pub speed_ramps: u64,
    pub speed_deramps: u64,
    pub torque_ramps: u64,
    pub torque_deramps: u64,
    pub speed_avg: f64,
    pub torque_avg: f64,
    pub speed_max_error: f64,
    pub torque_max_error: f64,
    pub speed_within_pct: f64,
    pub torque_within_pct: f64,
    pub monitor_samples: u64,
    pub total_elapsed_ms: u64,
    pub loop_ms: u64,
    pub max_loop_ms: u64,
    pub missed_loops: u64,
    pub execution_us: f64,
    pub max_execution_us: f64,
    pub timeout: u32,
    pub override_active: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ShutdownConfig {
    pub torque_ramp: f64,
    pub speed_ramp: f64,
    pub torque_tol: f64,
    pub speed_tol: f64,
    pub stable_ms: u64,
    pub timeout_ms: u64,
    pub drive_off_enable: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ShutdownIn {
    pub now_ms: u64,
    pub start_id: u64,
    pub reset: u32,
    pub actual_speed: f64,
    pub actual_torque: f64,
    pub current_speed: f64,
    pub feedback_valid: u32,
    pub drive_off: u32,
    pub drive_permit: u32,
    pub emergency: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ShutdownOut {
    pub stage: u32,
    pub speed: f64,
    pub torque: f64,
    pub speed_ramp: f64,
    pub torque_ramp: f64,
    pub valid: u32,
    pub drive_off: u32,
    pub completed: u32,
    pub error: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RatioIn {
    pub input_rpm: f64,
    pub output_rpm: f64,
    pub expected: f64,
    pub tolerance_pct: f64,
    pub min_rpm: f64,
    pub enabled: u32,
    pub valid: u32,
    pub shifting: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct RatioOut {
    pub ratio: f64,
    pub error_pct: f64,
    pub expected_output: f64,
    pub valid: u32,
    pub within: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PowerPoint {
    pub rpm: f64,
    pub torque: f64,
    pub direction: f64,
    pub valid: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Boundary {
    pub first: u32,
    pub count: u32,
    pub min_kw: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct BoundaryPort {
    pub point: u32,
    pub direction: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct PowerOut {
    pub input_kw: f64,
    pub output_kw: f64,
    pub loss_kw: f64,
    pub efficiency: f64,
    pub valid: u32,
    pub above100: u32,
}

const MAX:usize=4096;
const IDLE:u32=0; const PREP:u32=1; const INTERLOCK:u32=2;
const DRIVE:u32=3; const UNLOAD:u32=4; const SHIFT_SPEED:u32=5;
const OFF:u32=6; const SHIFT:u32=7; const RAMP:u32=8;
const DWELL:u32=9; const PAUSED:u32=10; const STOPPED:u32=11;
const COMPLETE:u32=12; const ERROR:u32=13;
const ACK_INTERLOCK:u32=1; const ACK_DRIVE:u32=2; const ACK_OFF:u32=3;
const ACK_SHIFT:u32=4; const ACK_RAMP:u32=5;

#[derive(Default)]
struct RampWatch { id:u64, start:u64, speed:f64, torque:f64, sr:f64, tr:f64, sp:u32,tp:u32, counts:[u64;4] }
impl RampWatch {
 fn fraction(elapsed:u64,duration:f64,smooth:bool)->f64{
   let x=if duration<=0.{1.}else{(elapsed as f64/1000./duration).clamp(0.,1.)};
   if smooth{x*x*(3.-2.*x)}else{x}
 }
 fn observe(&mut self,id:u64,i:&ProfileIn,active:bool){
   if self.id!=id {self.id=id;self.start=i.now_ms;self.speed=i.actual_speed;self.torque=i.actual_torque;self.sp=0;self.tp=0;}
   for (phase,prev,k) in [(i.speed_phase,&mut self.sp,0usize),(i.torque_phase,&mut self.tp,2usize)] {
     if active&&phase!=*prev&&matches!(phase,1|2){self.counts[k+(phase-1) as usize]=self.counts[k+(phase-1) as usize].saturating_add(1);}
     *prev=if active{phase}else{0};
   }
 }
}
#[derive(Default)]
struct Stats { n:u64, speed:f64, torque:f64, se:f64,te:f64, sw:u64,tw:u64 }
impl Stats {
 fn add(&mut self,i:&ProfileIn,s:f64,t:f64,c:&Config){
   self.n=self.n.saturating_add(1);let n=self.n as f64;
   self.speed+=(i.actual_speed-self.speed)/n;self.torque+=(i.actual_torque-self.torque)/n;
   let se=(i.actual_speed-s).abs();let te=(i.actual_torque-t).abs();
   self.se=self.se.max(se);self.te=self.te.max(te);
   if se<=c.speed_tolerance{self.sw=self.sw.saturating_add(1);}
   if te<=c.torque_tolerance{self.tw=self.tw.saturating_add(1);}
 }
}
fn finite(v:&[f64])->bool {v.iter().all(|x|x.is_finite())}
fn nonneg(v:&[f64])->bool {finite(v)&&v.iter().all(|x|*x>=0.0)}
fn near(v:f64,target:f64,tol:f64)->bool {v.is_finite()&&(v-target).abs()<=tol}
unsafe fn rd<T:Copy>(p:*const T)->Option<T>{
    if p.is_null()||!p.is_aligned(){None}else{Some(unsafe{*p})}
}
fn good<T>(p:*const T)->bool{!p.is_null()&&p.is_aligned()}
unsafe fn arr<'a,T>(p:*const T,n:u32)->Option<&'a [T]>{
    if n==0||n as usize>MAX||!good(p){None}
    else{Some(unsafe{std::slice::from_raw_parts(p,n as usize)})}
}
pub struct Profile {
    steps:Vec<Step>, cfg:Config, index:usize, state:u32, cycle:u32, block_cycle:u32,
    dwell:u64,total:u64,last:Option<u64>,request:u64,kind:u32,cmd:u64,
    speed:f64,torque:f64,sr:f64,tr:f64,log_id:u64,last_log:u64,phase:u32,
    ramp_count:u64,deramp_count:u64,recover:bool,after_drive:u32,cmd_result:i32,
    watch:RampWatch,stats:Stats,elapsed:u64,max_loop:u64,missed:u64,max_exec:f64,request_start:u64,timeout:bool,override_step:Option<Step>, dwell_blocked_since:Option<u64>, dwell_eligible_previous:bool,
}
fn validate(s:&[Step],c:&Config)->bool{
    if c.cycles==0||c.drive_off_shift>1||c.max_gap_ms==0||!nonneg(&[c.speed_limit,c.torque_limit,c.speed_tolerance,c.torque_tolerance])||
       !nonneg(&[c.gear_rpm,c.zero_torque,c.gear_speed_tol,c.gear_ramp,c.recovery_speed_ramp,c.recovery_torque_ramp]){return false}
    for (i,x) in s.iter().enumerate(){
        if x.id==0||x.repeats==0||!finite(&[x.speed,x.torque])||
           !nonneg(&[x.speed_ramp,x.torque_ramp])||(c.speed_limit>0.&&x.speed.abs()>c.speed_limit)||(c.torque_limit>0.&&x.torque.abs()>c.torque_limit)||s[..i].iter().any(|y|y.id==x.id)||
           (x.block==0&&x.repeats!=1){return false}
        if x.block!=0 {
            if i>0&&s[i-1].block==x.block {
                if s[i-1].repeats!=x.repeats{return false}
            } else if s[..i].iter().any(|y|y.block==x.block){return false}
        }
    }
    s.iter().try_fold(0u64,|a,x|a.checked_add(x.dwell_ms.checked_mul(x.repeats as u64)?))
        .and_then(|x|x.checked_mul(c.cycles as u64)).is_some()
}
impl Profile{
    fn new(steps:Vec<Step>,cfg:Config,seed:u64)->Self{
        Self{steps,cfg,index:0,state:IDLE,cycle:1,block_cycle:1,dwell:0,total:0,last:None,
        request:seed,kind:0,cmd:0,speed:0.,torque:0.,sr:0.,tr:0.,log_id:0,last_log:0,
        phase:0,ramp_count:0,deramp_count:0,recover:false,after_drive:PREP,cmd_result:0,watch:RampWatch::default(),stats:Stats::default(),elapsed:0,max_loop:0,missed:0,max_exec:0.,request_start:0,timeout:false,override_step:None,dwell_blocked_since:None,dwell_eligible_previous:false}
    }
    fn req(&mut self,kind:u32){
        if let Some(v)=self.request.checked_add(1){self.request=v;self.kind=kind;self.request_start=self.last.unwrap_or(0);}
        else{self.state=ERROR;self.kind=0;}
    }
    fn ack(&self,i:&ProfileIn,k:u32)->bool{
        self.kind==k&&i.ack_kind==k&&i.ack_id==self.request&&i.ack_ok==1
    }
    fn active_step(&self)->Step{self.override_step.unwrap_or(self.steps[self.index])}
    fn advance(&mut self){
        let s=self.steps[self.index];
        let end=self.index+1==self.steps.len()||self.steps[self.index+1].block!=s.block;
        if s.block!=0&&end&&self.block_cycle<s.repeats{
            self.block_cycle+=1;
            while self.index>0&&self.steps[self.index-1].block==s.block{self.index-=1;}
        }else if self.index+1==self.steps.len(){
            if self.cycle==self.cfg.cycles{self.state=COMPLETE;self.kind=0;return}
            self.cycle+=1;self.index=0;self.block_cycle=1;
        }else{
            self.index+=1;if self.steps[self.index].block!=s.block{self.block_cycle=1;}
        }
        self.override_step=None;self.stats=Stats::default();self.dwell_blocked_since=None;self.dwell=0;self.state=PREP;self.kind=0;
    }
    fn start_ramp(&mut self){
        let s=self.active_step();
        self.speed=s.speed;self.torque=s.torque;
        self.sr=if self.recover{s.speed_ramp.max(self.cfg.recovery_speed_ramp)}else{s.speed_ramp};
        self.tr=if self.recover{s.torque_ramp.max(self.cfg.recovery_torque_ramp)}else{s.torque_ramp};
        self.state=RAMP;self.req(ACK_RAMP);
    }
    fn tick(&mut self,mut i:ProfileIn)->ProfileOut{
        let timer=std::time::Instant::now();let old=self.state;let old_request=self.request;
        let backwards=self.last.is_some_and(|v|i.now_ms<v);
        if backwards{i.now_ms=self.last.unwrap_or(i.now_ms);}
        let gap=backwards||self.last.is_some_and(|v|i.now_ms-v>self.cfg.max_gap_ms);
        let dt=self.last.map_or(0,|v|i.now_ms-v);
        self.last=Some(i.now_ms);
        self.max_loop=self.max_loop.max(dt);if gap{self.missed=self.missed.saturating_add((dt/50).saturating_sub(1).max(1));}
        if !matches!(old,IDLE|STOPPED|COMPLETE|ERROR)&&!gap{self.elapsed=self.elapsed.saturating_add(dt);}
        let feedback=i.feedback_valid==1&&finite(&[i.actual_speed,i.actual_torque]);
        let mut checkpoint=false;
        let mut changed=false;
        if i.external_fault!=0 {
            if !matches!(self.state,IDLE|COMPLETE|ERROR|STOPPED){self.state=STOPPED;self.kind=0;}changed=true;
        }else if i.command_id!=0&&i.command_id>self.cmd{
            self.cmd=i.command_id;self.cmd_result=0;changed=true;
            match i.command {
                1 if matches!(self.state,IDLE|STOPPED|COMPLETE|ERROR)=> {
                    self.index=0;self.cycle=1;self.block_cycle=1;self.dwell=0;self.total=0;
                    self.ramp_count=0;self.deramp_count=0;self.phase=0;self.max_loop=0;self.missed=0;self.max_exec=0.;self.last_log=i.now_ms;self.watch=RampWatch::default();self.stats=Stats::default();self.elapsed=0;self.override_step=None;self.timeout=false;self.dwell_blocked_since=None;
                    self.speed=if feedback{i.actual_speed}else{0.};
                    self.torque=if feedback{i.actual_torque}else{0.};
                    self.recover=false;self.state=PREP;self.kind=0;
                }
                2 if matches!(self.state,PREP|INTERLOCK|DRIVE|UNLOAD|SHIFT_SPEED|OFF|SHIFT|RAMP|DWELL|PAUSED)=>{self.state=STOPPED;self.kind=0;}
                3 if matches!(self.state,DWELL|RAMP)=>{self.state=PAUSED;self.kind=0;}
                4 if self.state==PAUSED||self.state==STOPPED=>{self.state=PREP;self.recover=true;self.kind=0;self.timeout=false;}
                5 if matches!(self.state,DWELL|RAMP|PAUSED)=>{self.advance();self.recover=true;}
                6 if matches!(self.state,DWELL|RAMP|PAUSED)=>{
                    if let Some(n)=self.steps.iter().position(|x|x.id==i.jump_step){
                        if self.steps[n].block!=self.steps[self.index].block{self.block_cycle=1;}
                        self.index=n;self.dwell=0;self.override_step=None;self.stats=Stats::default();self.state=PREP;self.kind=0;self.recover=true;
                    }else{self.cmd_result=-2;changed=false;}
                }
                7 if self.override_step.is_none()&&!matches!(self.state,IDLE|COMPLETE|ERROR)=>{checkpoint=true;changed=false;}
                8 if matches!(self.state,DWELL|RAMP|PAUSED)=>{
                    if finite(&[i.override_speed,i.override_torque])&&nonneg(&[i.override_speed_ramp,i.override_torque_ramp])
                       &&(self.cfg.speed_limit==0.||i.override_speed.abs()<=self.cfg.speed_limit)
                       &&(self.cfg.torque_limit==0.||i.override_torque.abs()<=self.cfg.torque_limit)
                       &&i.override_dwell_ms>=self.dwell {
                        let mut v=self.steps[self.index];v.speed=i.override_speed;v.torque=i.override_torque;
                        v.speed_ramp=i.override_speed_ramp;v.torque_ramp=i.override_torque_ramp;v.dwell_ms=i.override_dwell_ms;
                        self.override_step=Some(v);self.state=PREP;self.recover=true;self.kind=0;self.stats=Stats::default();
                    }else{self.cmd_result=-2;changed=false;}
                }
                9 if self.override_step.is_some()&&matches!(self.state,DWELL|RAMP|PAUSED)=>{
                    if self.dwell>self.steps[self.index].dwell_ms{self.dwell=self.steps[self.index].dwell_ms;}
                    self.override_step=None;self.state=PREP;self.kind=0;self.recover=true;self.stats=Stats::default();
                }
                10 if matches!(self.state,DWELL|RAMP|PAUSED)=>{
                    self.dwell=0;self.state=PREP;self.kind=0;self.recover=true;self.stats=Stats::default();
                }
                _=>{self.cmd_result=-3;changed=false;}
            }
        }
        let s=self.active_step();
        // Deadline must be checked before processing a potentially late ACK.
        if !changed&&(self.kind!=0||self.state==PREP)&&self.cfg.handshake_timeout_ms>0&&i.now_ms.saturating_sub(self.request_start)>self.cfg.handshake_timeout_ms{
            self.state=ERROR;self.kind=0;self.timeout=true;changed=true;
        }
        let eligible=feedback&&i.drive_ready==1&&i.drive_permit==1&&i.actual_gear==s.gear;
        if self.state==DWELL&&!eligible{
            let start=*self.dwell_blocked_since.get_or_insert(i.now_ms);
            if self.cfg.handshake_timeout_ms>0&&i.now_ms.saturating_sub(start)>self.cfg.handshake_timeout_ms{self.state=ERROR;self.kind=0;self.timeout=true;changed=true;}
        }else{self.dwell_blocked_since=None;}
        if !changed {
            match self.state {
                PREP if feedback&&i.drive_permit==1=>{
                    if s.interlock!=0{self.state=INTERLOCK;self.req(ACK_INTERLOCK);}
                    else{self.state=DRIVE;self.after_drive=PREP;self.req(ACK_DRIVE);}
                }
                INTERLOCK if self.ack(&i,ACK_INTERLOCK)=>{self.state=DRIVE;self.after_drive=PREP;self.req(ACK_DRIVE);}
                DRIVE if self.ack(&i,ACK_DRIVE)&&i.drive_ready==1&&i.drive_permit==1&&feedback=>{
                    if self.after_drive==RAMP||i.actual_gear==s.gear{
                        if i.actual_gear==s.gear{self.start_ramp();}
                        else{self.state=ERROR;self.kind=0;}
                    }else{
                        self.speed=i.actual_speed;self.torque=0.;self.sr=0.;self.tr=self.cfg.gear_ramp;
                        self.state=UNLOAD;self.req(ACK_RAMP);
                    }
                }
                UNLOAD if self.ack(&i,ACK_RAMP)&&feedback&&near(i.actual_torque,0.,self.cfg.zero_torque)=>{
                    self.speed=self.cfg.gear_rpm;self.sr=self.cfg.gear_ramp;self.state=SHIFT_SPEED;self.req(ACK_RAMP);
                }
                SHIFT_SPEED if self.ack(&i,ACK_RAMP)&&feedback&&near(i.actual_speed,self.cfg.gear_rpm,self.cfg.gear_speed_tol)&&near(i.actual_torque,0.,self.cfg.zero_torque)=>{
                    if self.cfg.drive_off_shift==1{self.state=OFF;self.req(ACK_OFF);}
                    else if i.shift_safe==1{self.state=SHIFT;self.req(ACK_SHIFT);}
                }
                OFF if self.ack(&i,ACK_OFF)&&i.drive_off==1&&i.shift_safe==1&&feedback&&near(i.actual_torque,0.,self.cfg.zero_torque)=>{
                    self.state=SHIFT;self.req(ACK_SHIFT);
                }
                SHIFT if self.ack(&i,ACK_SHIFT)&&i.actual_gear==s.gear&&i.shift_safe==1=>{
                    self.state=DRIVE;self.after_drive=RAMP;self.req(ACK_DRIVE);
                }
                RAMP if self.ack(&i,ACK_RAMP)&&feedback&&i.drive_ready==1&&i.drive_permit==1&&i.actual_gear==s.gear=>{
                    self.state=DWELL;self.kind=0;self.recover=false;self.dwell_blocked_since=None;
                }
                DWELL if eligible&&!gap&&i.dwell_hold==0=>{
                    if feedback{self.stats.add(&i,s.speed,s.torque,&self.cfg);}
                    let add=if self.dwell_eligible_previous{dt.min(s.dwell_ms.saturating_sub(self.dwell))}else{0};
                    self.dwell=self.dwell.saturating_add(add);self.total=self.total.saturating_add(add);
                    if self.dwell>=s.dwell_ms{self.advance();}
                }
                _=>{}
            }
        }
        if self.state==PREP&&old!=PREP{self.request_start=i.now_ms;}
        if (self.kind!=0||self.state==PREP)&&self.cfg.handshake_timeout_ms>0&&i.now_ms.saturating_sub(self.request_start)>self.cfg.handshake_timeout_ms{
            self.state=ERROR;self.kind=0;self.timeout=true;
        }
        if matches!(self.state,RAMP|DWELL|UNLOAD|SHIFT_SPEED|PAUSED|INTERLOCK|DRIVE|OFF|SHIFT)&&i.drive_permit!=1{
            self.state=STOPPED;self.kind=0;
        }
        self.dwell_eligible_previous=self.state==DWELL&&eligible&&i.dwell_hold==0&&!gap;
        let active=matches!(self.state,DRIVE|UNLOAD|SHIFT_SPEED|OFF|SHIFT|RAMP|DWELL|PAUSED);
        let ramping=matches!(self.state,RAMP|UNLOAD|SHIFT_SPEED);
        if feedback{self.watch.observe(self.request,&i,ramping&&old_request==self.request);}
        let e=i.now_ms.saturating_sub(self.watch.start);
        let fs=RampWatch::fraction(e,self.sr,i.internal_scurve==1);let ft=RampWatch::fraction(e,self.tr,i.internal_scurve==1);
        let iv=i.internal_enable==1&&feedback&&matches!(self.state,RAMP|DWELL)&&self.watch.id==self.request;
        let ispeed=self.watch.speed+(self.speed-self.watch.speed)*fs;let itorque=self.watch.torque+(self.torque-self.watch.torque)*ft;
        let phase=if matches!(self.state,RAMP|UNLOAD|SHIFT_SPEED){i.ramp_phase}else{0};
        if phase!=self.phase {
            if phase==1{self.ramp_count=self.ramp_count.saturating_add(1);}
            if phase==2{self.deramp_count=self.deramp_count.saturating_add(1);}
            self.phase=phase;
        }
        let log_ms=if self.state==DWELL{s.log_dwell_ms}else if phase==1{s.log_ramp_ms}else if phase==2{s.log_deramp_ms}else{0};
        let log=active&&log_ms!=0&&(old!=self.state||i.now_ms.saturating_sub(self.last_log)>=log_ms as u64);
        if log{self.log_id=self.log_id.saturating_add(1);self.last_log=i.now_ms;}
        let step=self.active_step();let exec=timer.elapsed().as_secs_f64()*1e6;self.max_exec=self.max_exec.max(exec);
        ProfileOut{state:self.state,step_id:step.id,block_id:step.block,block_cycle:self.block_cycle,
            profile_cycle:self.cycle,gear:step.gear,interlock:step.interlock,request_id:self.request,
            request_kind:self.kind,command_ack:self.cmd,command_result:self.cmd_result,
            speed:self.speed,torque:self.torque,speed_ramp:self.sr,torque_ramp:self.tr,
            valid:u32::from(active&&matches!(self.state,UNLOAD|SHIFT_SPEED|RAMP|DWELL|PAUSED)&&i.drive_permit==1),
            drive_on:u32::from(active&&!matches!(self.state,OFF|SHIFT)&&i.drive_permit==1||
              self.state==SHIFT&&self.cfg.drive_off_shift==0&&i.drive_permit==1),
            drive_off:u32::from(self.state==OFF||self.state==SHIFT&&self.cfg.drive_off_shift==1),
            dwell_ms:self.dwell,remaining_ms:step.dwell_ms.saturating_sub(self.dwell),total_dwell_ms:self.total,
            log_trigger:u32::from(log),log_id:self.log_id,ramp_count:self.ramp_count,deramp_count:self.deramp_count,
            speed_error:if feedback{i.actual_speed-step.speed}else{0.},torque_error:if feedback{i.actual_torque-step.torque}else{0.},
            monitor_valid:u32::from(feedback),timing_gap:u32::from(gap),
            checkpoint_request:u32::from(checkpoint||old!=self.state),
            internal_speed:if iv{ispeed}else{0.},internal_torque:if iv{itorque}else{0.},
            internal_valid:u32::from(iv),internal_over:u32::from(iv&&fs>=1.&&ft>=1.),
            speed_ramps:self.watch.counts[0],speed_deramps:self.watch.counts[1],torque_ramps:self.watch.counts[2],torque_deramps:self.watch.counts[3],
            speed_avg:self.stats.speed,torque_avg:self.stats.torque,speed_max_error:self.stats.se,torque_max_error:self.stats.te,
            speed_within_pct:if self.stats.n>0{100.*self.stats.sw as f64/self.stats.n as f64}else{0.},
            torque_within_pct:if self.stats.n>0{100.*self.stats.tw as f64/self.stats.n as f64}else{0.},
            monitor_samples:self.stats.n,total_elapsed_ms:self.elapsed,loop_ms:dt,max_loop_ms:self.max_loop,
            missed_loops:self.missed,execution_us:exec,max_execution_us:self.max_exec,timeout:u32::from(self.timeout),
            override_active:u32::from(self.override_step.is_some())}
    }
}
#[no_mangle]
pub unsafe extern "C" fn LVP_CreateProfile(s:*const Step,n:u32,c:*const Config,seed:u64)->*mut Profile{
    let Some(s)= (unsafe{arr(s,n)}) else{return std::ptr::null_mut()};
    let Some(c)= (unsafe{rd(c)}) else{return std::ptr::null_mut()};
    if seed==0||!validate(s,&c){return std::ptr::null_mut()}
    Box::into_raw(Box::new(Profile::new(s.to_vec(),c,seed)))
}
#[no_mangle]
pub unsafe extern "C" fn LVP_DestroyProfile(p:*mut Profile){if !p.is_null(){drop(unsafe{Box::from_raw(p)});}}
#[no_mangle]
pub unsafe extern "C" fn LVP_ExecuteProfile(p:*mut Profile,i:*const ProfileIn,o:*mut ProfileOut)->i32{
    if !good(p)||!good(o){return -1}
    let Some(i)= (unsafe{rd(i)}) else{return -1};
    unsafe{o.write((&mut *p).tick(i));} 0
}
pub struct Shutdown{cfg:ShutdownConfig,stage:u32,id:u64,start:u64,stable:Option<u64>,last:Option<u64>,speed:f64,error:i32}
impl Shutdown{
    fn new(cfg:ShutdownConfig)->Self{Self{cfg,stage:0,id:0,start:0,stable:None,last:None,speed:0.,error:0}}
    fn next(&mut self,stage:u32,t:u64){self.stage=stage;self.start=t;self.stable=None;}
    fn settled(&mut self,ok:bool,t:u64)->bool{
        if !ok{self.stable=None;return false}
        t.saturating_sub(*self.stable.get_or_insert(t))>=self.cfg.stable_ms
    }
    fn tick(&mut self,i:ShutdownIn)->ShutdownOut{
        if i.emergency!=0{self.error=-4;self.stage=5;}
        else if i.reset!=0&&matches!(self.stage,0|4|5){self.stage=0;self.error=0;}
        else if i.start_id>self.id&&self.stage==0&&i.current_speed.is_finite()&&i.drive_permit==1{
            self.id=i.start_id;self.speed=i.current_speed;self.next(1,i.now_ms);
        }
        if matches!(self.stage,1..=3){
            if self.last.is_some_and(|x|i.now_ms<x)||i.now_ms.saturating_sub(self.start)>self.cfg.timeout_ms{
                self.stage=5;self.error=-2;
            }else if self.stage!=3&&i.drive_permit!=1{self.stage=5;self.error=-3;}
            else{
                let valid=i.feedback_valid==1&&finite(&[i.actual_speed,i.actual_torque]);
                let tq=valid&&near(i.actual_torque,0.,self.cfg.torque_tol);
                let sp=valid&&near(i.actual_speed,0.,self.cfg.speed_tol);
                match self.stage{
                    1 => {if self.settled(tq,i.now_ms){self.next(2,i.now_ms);}},
                    2 => {if self.settled(tq&&sp,i.now_ms){self.next(if self.cfg.drive_off_enable==1{3}else{4},i.now_ms);}},
                    3 if i.drive_off==1&&tq&&sp=>self.next(4,i.now_ms),
                    _=>{}
                }
            }
        }
        self.last=Some(i.now_ms);
        ShutdownOut{stage:self.stage,speed:if self.stage==1{self.speed}else{0.},torque:0.,
            speed_ramp:if self.stage==1{0.}else{self.cfg.speed_ramp},torque_ramp:self.cfg.torque_ramp,
            valid:u32::from(matches!(self.stage,1..=3)),drive_off:u32::from(self.cfg.drive_off_enable==1&&matches!(self.stage,3|4)),
            completed:u32::from(self.stage==4),error:self.error}
    }
}
#[no_mangle]
pub unsafe extern "C" fn LVP_CreateShutdown(c:*const ShutdownConfig)->*mut Shutdown{
    let Some(c)= (unsafe{rd(c)}) else{return std::ptr::null_mut()};
    if !nonneg(&[c.torque_ramp,c.speed_ramp,c.torque_tol,c.speed_tol])||c.timeout_ms==0||c.stable_ms>c.timeout_ms||c.drive_off_enable>1{return std::ptr::null_mut()}
    Box::into_raw(Box::new(Shutdown::new(c)))
}
#[no_mangle]
pub unsafe extern "C" fn LVP_DestroyShutdown(p:*mut Shutdown){if !p.is_null(){drop(unsafe{Box::from_raw(p)});}}
#[no_mangle]
pub unsafe extern "C" fn LVP_ExecuteShutdown(p:*mut Shutdown,i:*const ShutdownIn,o:*mut ShutdownOut)->i32{
    if !good(p)||!good(o){return -1}
    let Some(i)= (unsafe{rd(i)}) else{return -1};
    unsafe{o.write((&mut *p).tick(i));}0
}
fn ratio(x:RatioIn)->RatioOut{
    if x.enabled!=1||x.valid!=1||x.shifting!=0||!finite(&[x.input_rpm,x.output_rpm,x.expected,x.tolerance_pct,x.min_rpm])
    ||x.min_rpm<=0.||x.tolerance_pct<0.||x.expected==0.||x.output_rpm.abs()<x.min_rpm||x.input_rpm.abs()<x.min_rpm{return RatioOut::default()}
    let r=x.input_rpm/x.output_rpm;let e=(r-x.expected)/x.expected.abs()*100.;let n=x.input_rpm/x.expected;
    if !finite(&[r,e,n]){return RatioOut::default()}
    RatioOut{ratio:r,error_pct:e,expected_output:n,valid:1,within:u32::from(e.abs()<=x.tolerance_pct)}
}
#[no_mangle]
pub unsafe extern "C" fn LVP_MonitorGearRatio(i:*const RatioIn,o:*mut RatioOut,n:u32)->i32{
    let Some(a)= (unsafe{arr(i,n)}) else{return -1};
    if !good(o){return -1} for (j,x) in a.iter().enumerate(){unsafe{o.add(j).write(ratio(*x));}}0
}
fn power(p:&[PowerPoint],ports:&[BoundaryPort],b:Boundary)->PowerOut{
    if !b.min_kw.is_finite()||b.min_kw<=0.||b.count<2{return PowerOut::default()}
    let Some(end)=b.first.checked_add(b.count) else{return PowerOut::default()};
    let Some(ps)=ports.get(b.first as usize..end as usize) else{return PowerOut::default()};
    let(mut pin,mut pout)=(0.,0.);
    for (j,q) in ps.iter().enumerate(){
        if ps[..j].iter().any(|x|x.point==q.point)||!matches!(q.direction,-1|1){return PowerOut::default()}
        let Some(v)=p.get(q.point as usize) else{return PowerOut::default()};
        if v.valid!=1||!finite(&[v.rpm,v.torque,v.direction])||v.direction.abs()!=1.{return PowerOut::default()}
        let w=v.rpm*v.torque*(std::f64::consts::TAU/60000.)*v.direction*q.direction as f64;
        if w>=0.{pin+=w;}else{pout-=w;}
    }
    if !finite(&[pin,pout]){return PowerOut::default()}
    let mut o=PowerOut{input_kw:pin,output_kw:pout,loss_kw:pin-pout,..PowerOut::default()};
    if pin>=b.min_kw{let e=pout/pin*100.;if e.is_finite(){o.efficiency=e;o.valid=1;o.above100=u32::from(e>100.);}}
    o
}
#[no_mangle]
pub unsafe extern "C" fn LVP_CalculatePowerEfficiency(p:*const PowerPoint,np:u32,q:*const BoundaryPort,nq:u32,b:*const Boundary,o:*mut PowerOut,nb:u32)->i32{
    let Some(p)= (unsafe{arr(p,np)}) else{return -1};
    let Some(q)= (unsafe{arr(q,nq)}) else{return -1};
    let Some(b)= (unsafe{arr(b,nb)}) else{return -1};
    if !good(o){return -1} for(j,x)in b.iter().enumerate(){unsafe{o.add(j).write(power(p,q,*x));}}0
}

#[repr(C)]
#[derive(Clone,Copy,Default,Debug)]
pub struct Checkpoint {
    pub fingerprint: u64,
    pub step_id: u32,
    pub cycle: u32,
    pub block_cycle: u32,
    pub dwell_ms: u64,
    pub total_dwell_ms: u64,
    pub elapsed_ms: u64,
    pub speed_ramps: u64,
    pub speed_deramps: u64,
    pub torque_ramps: u64,
    pub torque_deramps: u64,
}

fn fingerprint(p:&Profile)->u64 {
    let mut h=0xcbf29ce484222325u64;
    let mut add=|v:u64|{for b in v.to_le_bytes(){h^=b as u64;h=h.wrapping_mul(0x100000001b3);}};
    add(p.steps.len() as u64);add(p.cfg.cycles as u64);add(p.cfg.drive_off_shift as u64);
    for v in [p.cfg.gear_rpm,p.cfg.zero_torque,p.cfg.gear_speed_tol,p.cfg.gear_ramp,p.cfg.recovery_speed_ramp,p.cfg.recovery_torque_ramp,p.cfg.speed_limit,p.cfg.torque_limit,p.cfg.speed_tolerance,p.cfg.torque_tolerance]{add(v.to_bits());}
    add(p.cfg.max_gap_ms);add(p.cfg.handshake_timeout_ms);
    for x in &p.steps{for v in [x.id as u64,x.gear as u64,x.interlock as u64,x.block as u64,x.repeats as u64,x.speed.to_bits(),x.torque.to_bits(),x.speed_ramp.to_bits(),x.torque_ramp.to_bits(),x.dwell_ms,x.log_ramp_ms as u64,x.log_deramp_ms as u64,x.log_dwell_ms as u64]{add(v);}}
    h
}
#[no_mangle]
pub unsafe extern "C" fn LVP_GetCheckpoint(p:*const Profile,o:*mut Checkpoint)->i32{
 if !good(p)||!good(o){return -1} let p=unsafe{&*p};
 if p.override_step.is_some()||matches!(p.state,IDLE|COMPLETE|ERROR){return -2}
 let x=Checkpoint{fingerprint:fingerprint(p),step_id:p.steps[p.index].id,cycle:p.cycle,block_cycle:p.block_cycle,dwell_ms:p.dwell,total_dwell_ms:p.total,elapsed_ms:p.elapsed,
 speed_ramps:p.watch.counts[0],speed_deramps:p.watch.counts[1],torque_ramps:p.watch.counts[2],torque_deramps:p.watch.counts[3]};
 unsafe{o.write(x);}0
}
#[no_mangle]
pub unsafe extern "C" fn LVP_RestoreCheckpoint(p:*mut Profile,c:*const Checkpoint)->i32{
 if !good(p){return -1} let Some(c)=(unsafe{rd(c)})else{return -1};let p=unsafe{&mut *p};
 if p.state!=IDLE||c.fingerprint!=fingerprint(p)||c.cycle==0||c.cycle>p.cfg.cycles{return -2}
 let Some(n)=p.steps.iter().position(|x|x.id==c.step_id)else{return -2};
 if c.block_cycle==0||c.block_cycle>p.steps[n].repeats||c.dwell_ms>p.steps[n].dwell_ms||c.total_dwell_ms<c.dwell_ms{return -2}
 p.index=n;p.cycle=c.cycle;p.block_cycle=c.block_cycle;p.dwell=c.dwell_ms;p.total=c.total_dwell_ms;p.elapsed=c.elapsed_ms;
 p.watch.counts=[c.speed_ramps,c.speed_deramps,c.torque_ramps,c.torque_deramps];p.state=STOPPED;p.recover=true;0
}

#[cfg(test)]
mod tests{
    use super::*;
    fn cfg()->Config{Config{cycles:2,gear_rpm:100.,zero_torque:5.,gear_speed_tol:5.,gear_ramp:1.,recovery_speed_ramp:2.,recovery_torque_ramp:2.,max_gap_ms:100,..Config::default()}}
    fn step(id:u32)->Step{Step{id,gear:1,repeats:1,dwell_ms:100,speed:1500.,torque:500.,log_dwell_ms:50,..Step::default()}}
    #[test]fn validates(){assert!(validate(&[step(1)],&cfg()));assert!(!validate(&[step(1),step(1)],&cfg()));}
    #[test]fn stale_ack(){
        let mut p=Profile::new(vec![step(1)],cfg(),100);
        let mut i=ProfileIn{command:1,command_id:1,actual_gear:1,feedback_valid:1,drive_ready:1,drive_permit:1,..ProfileIn::default()};
        assert_eq!(p.tick(i).state,PREP);
        i.now_ms=50;let o=p.tick(i);assert_eq!(o.state,DRIVE);
        i.ack_kind=ACK_DRIVE;i.ack_id=o.request_id;i.ack_ok=1;i.now_ms=100;let o=p.tick(i);assert_eq!(o.state,RAMP);
        i.ack_kind=ACK_RAMP;i.now_ms=150;assert_eq!(p.tick(i).state,RAMP);
        i.ack_id=o.request_id;i.now_ms=200;assert_eq!(p.tick(i).state,DWELL);
        i.now_ms=250;assert_eq!(p.tick(i).dwell_ms,50);
        i.now_ms=500;assert_eq!(p.tick(i).dwell_ms,50);
        i.command=3;i.command_id=2;assert_eq!(p.tick(i).state,PAUSED);
        i.now_ms=550;assert_eq!(p.tick(i).dwell_ms,50);
    }
    #[test]fn block_cycles(){let mut a=step(1);a.block=1;a.repeats=2;let mut b=step(2);b.block=1;b.repeats=2;
        let mut p=Profile::new(vec![a,b,step(3)],cfg(),1);
        p.advance();assert_eq!(p.index,1);p.advance();assert_eq!((p.index,p.block_cycle),(0,2));
        p.advance();p.advance();assert_eq!((p.index,p.block_cycle),(2,1));p.advance();assert_eq!(p.cycle,2);
    }
    #[test]fn shutdown_order(){
        let mut s=Shutdown::new(ShutdownConfig{torque_tol:5.,speed_tol:5.,stable_ms:50,timeout_ms:1000,drive_off_enable:1,..ShutdownConfig::default()});
        let mut i=ShutdownIn{start_id:1,current_speed:1500.,actual_speed:1500.,actual_torque:500.,feedback_valid:1,drive_permit:1,..ShutdownIn::default()};
        assert_eq!(s.tick(i).speed,1500.);
        i.actual_torque=0.;i.now_ms=50;assert_eq!(s.tick(i).stage,1);
        i.now_ms=100;assert_eq!(s.tick(i).stage,2);
        i.actual_speed=0.;i.now_ms=150;assert_eq!(s.tick(i).stage,2);
        i.now_ms=200;assert_eq!(s.tick(i).stage,3);
        i.drive_off=1;i.now_ms=250;assert_eq!(s.tick(i).completed,1);
    }
    #[test]fn ratio_cases(){let mut x=RatioIn{input_rpm:1500.,output_rpm:300.,expected:5.,tolerance_pct:1.,min_rpm:5.,enabled:1,valid:1,..RatioIn::default()};
        assert_eq!(ratio(x).within,1);x.output_rpm=0.;assert_eq!(ratio(x).valid,0);}
    #[test]fn signed_power(){let p=[PowerPoint{rpm:1000.,torque:100.,direction:1.,valid:1},PowerPoint{rpm:500.,torque:180.,direction:1.,valid:1}];
        let q=[BoundaryPort{point:0,direction:1},BoundaryPort{point:1,direction:-1}];let b=Boundary{first:0,count:2,min_kw:0.1};
        assert!((power(&p,&q,b).efficiency-90.).abs()<1e-10);}
    #[test]fn independent_instances(){let mut a=Profile::new(vec![step(1)],cfg(),1);let mut b=Profile::new(vec![step(2)],cfg(),100);
        a.advance();assert_eq!(a.cycle,2);assert_eq!(b.tick(ProfileIn::default()).step_id,2);assert_eq!(b.cycle,1);}
    #[test]fn checkpoint_roundtrip(){
        let mut p=Profile::new(vec![step(1)],cfg(),10);p.state=DWELL;p.dwell=50;p.total=50;
        let mut c=Checkpoint::default();assert_eq!(unsafe{LVP_GetCheckpoint(&p,&mut c)},0);
        let mut q=Profile::new(vec![step(1)],cfg(),100);assert_eq!(unsafe{LVP_RestoreCheckpoint(&mut q,&c)},0);
        assert_eq!((q.state,q.dwell),(STOPPED,50));c.fingerprint^=1;
        let mut r=Profile::new(vec![step(1)],cfg(),200);assert_eq!(unsafe{LVP_RestoreCheckpoint(&mut r,&c)},-2);
    }
    #[test]fn invalid_limit(){let mut c=cfg();c.speed_limit=100.;assert!(!validate(&[step(1)],&c));}
    #[test]fn ramp_fraction(){assert_eq!(RampWatch::fraction(500,1.,false),0.5);assert_eq!(RampWatch::fraction(1000,1.,true),1.);}
    #[test]fn late_ack_cannot_escape_deadline(){
        let mut c=cfg();c.handshake_timeout_ms=100;
        let mut p=Profile::new(vec![step(1)],c,100);
        let mut i=ProfileIn{command:1,command_id:1,actual_gear:1,feedback_valid:1,drive_ready:1,drive_permit:1,..ProfileIn::default()};
        p.tick(i);i.now_ms=50;let o=p.tick(i);assert_eq!(o.state,DRIVE);
        i.now_ms=151;i.ack_kind=ACK_DRIVE;i.ack_id=o.request_id;i.ack_ok=1;
        let o=p.tick(i);assert_eq!(o.state,ERROR);assert_eq!(o.timeout,1);
    }
    #[test]fn clock_rollback_does_not_double_count(){
        let mut p=Profile::new(vec![Step{dwell_ms:1000,..step(1)}],cfg(),100);
        p.state=DWELL;p.last=Some(100);p.dwell_eligible_previous=true;
        let mut i=ProfileIn{now_ms:150,actual_gear:1,feedback_valid:1,drive_ready:1,drive_permit:1,..ProfileIn::default()};
        assert_eq!(p.tick(i).dwell_ms,50);i.now_ms=125;assert_eq!(p.tick(i).dwell_ms,50);
        i.now_ms=150;assert_eq!(p.tick(i).dwell_ms,50);
        i.now_ms=200;assert_eq!(p.tick(i).dwell_ms,100);
    }
    #[test]fn invalid_dwell_interval_never_credited(){
        let mut p=Profile::new(vec![Step{dwell_ms:1000,..step(1)}],cfg(),100);
        p.state=DWELL;p.last=Some(100);p.dwell_eligible_previous=true;
        let mut i=ProfileIn{now_ms:150,actual_gear:1,feedback_valid:0,drive_ready:1,drive_permit:1,..ProfileIn::default()};
        assert_eq!(p.tick(i).dwell_ms,0);i.feedback_valid=1;i.now_ms=200;assert_eq!(p.tick(i).dwell_ms,0);
        i.now_ms=250;assert_eq!(p.tick(i).dwell_ms,50);
    }
    #[test]fn million_ratio_calls(){let x=RatioIn{input_rpm:1500.,output_rpm:300.,expected:5.,tolerance_pct:1.,min_rpm:5.,enabled:1,valid:1,..RatioIn::default()};
        let t=std::time::Instant::now();for _ in 0..1_000_000{assert_eq!(ratio(std::hint::black_box(x)).within,1);}
        eprintln!("ratio million calls: {:?}",t.elapsed());}
}
