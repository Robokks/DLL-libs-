"""Deterministic reduced-order test-rig model; no physical IO."""
import math
DT=.05
def clamp(x,a,b):return max(a,min(b,x))
def number(d,k,default,lo,hi):
    x=float(d.get(k,default))
    if not math.isfinite(x) or not lo<=x<=hi:raise ValueError("Invalid "+k)
    return x
def defaults():
    return dict(mode="ideal",motor=dict(max_rpm=6000,max_nm=2500,inertia=3,friction=.04,thermal_mass=15000,cooling=25),load=dict(max_nm=2500,time_constant=.15),speed_pid=dict(kp=8,ki=20,kd=0),torque_pid=dict(kp=1.5,ki=10,kd=0),ambient_c=25,speed_tol=10,torque_tol=5,settle_ms=200)
class PID:
    def __init__(self,c):
        self.kp=number(c,"kp",1,0,10000);self.ki=number(c,"ki",0,0,10000);self.kd=number(c,"kd",0,0,10000);self.reset()
    def reset(self):self.i=0.;self.prev=None;self.d=0.
    def update(self,e,lo,hi,feed=0.):
        derivative=0 if self.prev is None else (e-self.prev)/DT
        self.prev=e;self.d+=.25*(derivative-self.d)
        candidate=clamp(self.i+self.ki*e*DT,lo,hi)
        raw=feed+self.kp*e+candidate+self.kd*self.d
        if lo<=raw<=hi or raw>hi and e<0 or raw<lo and e>0:self.i=candidate
        return clamp(feed+self.kp*e+self.i+self.kd*self.d,lo,hi)
class Plant:
    def __init__(self,c=None):
        d=defaults();d.update(c or {});self.mode=d["mode"]
        if self.mode not in ("ideal","dynamic"):raise ValueError("Unknown plant mode")
        m=d["motor"];l=d["load"]
        self.max_rpm=number(m,"max_rpm",6000,1,100000);self.max_nm=number(m,"max_nm",2500,1,1e7);self.j=number(m,"inertia",3,.01,1e6);self.friction=number(m,"friction",.04,0,1000)
        self.mass=number(m,"thermal_mass",15000,1,1e9);self.cool=number(m,"cooling",25,0,1e6)
        self.load_max=number(l,"max_nm",2500,1,1e7);self.tau=number(l,"time_constant",.15,.01,100)
        self.sp=PID(d["speed_pid"]);self.tp=PID(d["torque_pid"]);self.ambient=number(d,"ambient_c",25,-50,100);self.temp=self.ambient
        self.speed_tol=number(d,"speed_tol",10,.01,1e5);self.torque_tol=number(d,"torque_tol",5,.01,1e6);self.settle=math.ceil(number(d,"settle_ms",200,0,60000)/50)
        self.speed=self.torque=self.motor_nm=self.load_cmd=self.speed_ref=self.torque_ref=self.energy=self.speed_fb=self.torque_fb=0.
        self.key=None;self.elapsed=0.;self.stable=0;self.fault="none";self.severity=.3;self.frozen=(0.,0.)
    def inject(self,kind,severity):
        if kind not in ("none","gear_slip","gear_jam","gear_wear","motor_trip","motor_derate","load_loss","speed_bias","torque_bias","sensor_frozen","overheat","extra_friction"):raise ValueError("Unknown fault")
        self.severity=number({"v":severity},"v",.3,0,1);self.fault=kind
        if kind=="sensor_frozen":self.frozen=(self.speed_fb,self.torque_fb)
    def step(self,key,sp,tq,sr,tr,drive=True):
        if self.key!=key:
            self.key=key;self.elapsed=0.;self.a=self.speed;self.b=self.torque;self.stable=0
        else:self.elapsed+=DT
        fs=min(1,self.elapsed/sr) if sr>0 else 1;ft=min(1,self.elapsed/tr) if tr>0 else 1
        self.speed_ref=self.a+(sp-self.a)*fs;self.torque_ref=self.b+(tq-self.b)*ft
        f=self.fault;v=self.severity;on=drive and f!="motor_trip"
        if self.mode=="ideal":
            self.speed=self.speed_ref;self.torque=self.torque_ref
            if f in ("motor_trip","gear_jam"):self.speed=0.
            if f=="motor_derate":self.speed*=1-v
            if f=="load_loss":self.torque*=1-v
            self.motor_nm=self.torque
        else:
            omega=self.speed*math.tau/60
            cap=self.load_max*(1-v if f=="load_loss" else 1)
            self.load_cmd=self.tp.update(self.torque_ref-self.torque,-cap,cap,self.torque_ref)
            self.torque+=(self.load_cmd-self.torque)*(1-math.exp(-DT/self.tau))
            drag=self.friction*omega*(1+10*v if f=="extra_friction" else 1)
            cap=self.max_nm*(1-v if f=="motor_derate" else 1)
            self.motor_nm=self.sp.update((self.speed_ref-self.speed)*math.tau/60,-cap,cap,self.torque+drag) if on else 0.
            if not on:self.sp.reset()
            omega+=(self.motor_nm-self.torque-drag)/self.j*DT
            self.speed=clamp(omega*60/math.tau,-self.max_rpm,self.max_rpm)
            if f=="gear_jam":self.speed=0.
        kw=abs(self.speed*self.motor_nm*math.tau/60000)
        self.energy+=kw*DT/3600
        self.temp=clamp(self.temp+(kw*50+(5000*v if f=="overheat" else 0)-self.cool*(self.temp-self.ambient))/self.mass*DT,-50,500)
        self.speed_fb=self.speed+(self.max_rpm*.05*v if f=="speed_bias" else 0);self.torque_fb=self.torque+(self.max_nm*.05*v if f=="torque_bias" else 0)
        if f=="sensor_frozen":self.speed_fb,self.torque_fb=self.frozen
        ok=fs>=1 and ft>=1 and abs(self.speed_fb-sp)<=self.speed_tol and abs(self.torque_fb-tq)<=self.torque_tol
        self.stable=self.stable+1 if ok else 0
        return ok and self.stable>=self.settle
    def gearbox(self,r,e,selected):
        if selected and self.fault=="gear_slip":r*=1+self.severity
        if selected and self.fault=="gear_wear":e*=1-.5*self.severity
        return r,e
    def status(self):
        return dict(mode=self.mode,fault=self.fault,speed_ref=self.speed_ref,torque_ref=self.torque_ref,physical_rpm=self.speed,physical_nm=self.torque,motor_nm=self.motor_nm,load_command_nm=self.load_cmd,temperature_c=self.temp,energy_kwh=self.energy,speed_pid_i=self.sp.i,torque_pid_i=self.tp.i)
def generate(spec):
    kind=spec.get("kind","endurance")
    if kind not in ("endurance","speed_sweep","torque_sweep","gear_sweep","matrix","reversal"):raise ValueError("Unknown profile pattern")
    def integer(k,default,lo,hi):
        v=number(spec,k,default,lo,hi)
        if int(v)!=v:raise ValueError(k+" integer required")
        return int(v)
    n=integer("points",5,2,100);cycles=integer("cycles",1,1,1000000);repeat=integer("block_cycles",1,1,1000000)
    a=number(spec,"speed_min",500,-100000,100000);b=number(spec,"speed_max",1500,-100000,100000);c=number(spec,"torque_min",50,-1e7,1e7);d=number(spec,"torque_max",500,-1e7,1e7)
    if a>b or c>d:raise ValueError("Invalid range")
    raw=spec.get("gears",[1,2,3])
    if not isinstance(raw,list) or not 1<=len(raw)<=64:raise ValueError("Invalid gears")
    gears=[]
    for g in raw:
        if isinstance(g,bool) or int(g)!=g or not -2147483648<=g<=2147483647:raise ValueError("Invalid gear")
        if g not in gears:gears.append(int(g))
    sr=number(spec,"speed_ramp_s",1,0,86400);tr=number(spec,"torque_ramp_s",1,0,86400)
    dwell=round(number(spec,"dwell_s",1,0,31536000)*1000);rl=integer("ramp_log_ms",50,0,86400000);dl=integer("dwell_log_ms",1000,0,86400000)
    speed=[a+(b-a)*i/(n-1) for i in range(n)];torque=[c+(d-c)*i/(n-1) for i in range(n)]
    if kind=="speed_sweep":p=[(gears[0],x,d) for x in speed]
    elif kind=="torque_sweep":p=[(gears[0],b,x) for x in torque]
    elif kind=="gear_sweep":p=[(g,b,d) for g in gears]
    elif kind=="matrix":
        if len(gears)*n*n>4096:raise ValueError("Too many steps")
        p=[(g,x,y) for g in gears for x in speed for y in torque]
    elif kind=="reversal":p=[(gears[0],b,d),(gears[0],0,0),(gears[0],-b,-d),(gears[0],0,0)]
    else:p=[(g,x,y) for g in gears for x,y in [(a,c),(b,d),(a,c)]]
    rows=[dict(id=i+1,gear=g,block=1 if repeat>1 else 0,repeats=repeat,speed=x,torque=y,speed_ramp=sr,torque_ramp=tr,dwell_ms=dwell,interlock=0,log_ramp_ms=rl,log_deramp_ms=rl,log_dwell_ms=dl) for i,(g,x,y) in enumerate(p)]
    return dict(steps=rows,cycles=cycles,planned_dwell_ms=len(rows)*repeat*cycles*dwell)
