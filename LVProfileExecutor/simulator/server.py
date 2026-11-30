"""Local native DLL simulation. No hardware transport."""
import argparse,base64,csv,ctypes as C,hashlib,io,json,math,os,pathlib,re,secrets,time,collections,sys,webbrowser
from http.server import HTTPServer,BaseHTTPRequestHandler
from virtual_plant import Plant,defaults as plant_defaults,generate
import rld
FROZEN=getattr(sys,"frozen",False)
ROOT=pathlib.Path(sys._MEIPASS) if FROZEN else pathlib.Path(__file__).resolve().parent.parent
HERE=ROOT/"simulator"
T={"uint32_t":C.c_uint32,"int32_t":C.c_int32,"uint64_t":C.c_uint64,"double":C.c_double}
for name,body in re.findall(r"typedef struct (\w+) \{(.*?)\} \1;",(ROOT/"include/lvprofile.h").read_text(),re.S):
    globals()[name]=type(name,(C.Structure,),{"_fields_":[(f,T[t]) for t,f in re.findall(r"(\w+)\s+(\w+);",body)]})
def obj(x):return {f:getattr(x,f) for f,_ in x._fields_}
def st(cls,d):
    types=dict(cls._fields_);o={}
    for k,v in d.items():
        t=types[k]
        if t is C.c_double:
            v=float(v)
            if not math.isfinite(v):raise ValueError(k)
        else:
            n=int(v);b=C.sizeof(t)*8;s=t is C.c_int32
            if (isinstance(v,float) and n!=v) or not (-(1<<(b-1)) if s else 0)<=n<(1<<(b-1) if s else 1<<b):raise ValueError(k)
            v=n
        o[k]=v
    return cls(**o)
def bind(path):
    l=C.CDLL(str(pathlib.Path(path).resolve()));P=C.POINTER;u=C.c_uint32;h=C.c_void_p
    for n,a,r in [
      ("CreateProfile",[P(Step),u,P(Config),C.c_uint64],h),("DestroyProfile",[h],None),
      ("ExecuteProfile",[h,P(ProfileIn),P(ProfileOut)],C.c_int32),
      ("GetCheckpoint",[h,P(Checkpoint)],C.c_int32),("RestoreCheckpoint",[h,P(Checkpoint)],C.c_int32),
      ("CreateShutdown",[P(ShutdownConfig)],h),("DestroyShutdown",[h],None),
      ("ExecuteShutdown",[h,P(ShutdownIn),P(ShutdownOut)],C.c_int32),
      ("MonitorGearRatio",[P(RatioIn),P(RatioOut),u],C.c_int32),
      ("CalculatePowerEfficiency",[P(PowerPoint),u,P(BoundaryPort),u,P(Boundary),P(PowerOut),u],C.c_int32)]:
        f=getattr(l,"LVP_"+n);f.argtypes=a;f.restype=r
    return l
def defaults():
    steps=[]
    for id,g,b,rep,sp,tq,dw in [(1,1,0,1,500,50,1000),(2,2,1,2,1000,200,1500),(3,2,1,2,700,100,1000)]:
        steps.append(dict(id=id,gear=g,block=b,repeats=rep,speed=sp,torque=tq,speed_ramp=.5,torque_ramp=.5,dwell_ms=dw,interlock=int(id==2),log_ramp_ms=50,log_deramp_ms=50,log_dwell_ms=250))
    return dict(plant=plant_defaults(),steps=steps,config=dict(cycles=2,drive_off_shift=1,gear_rpm=100,zero_torque=5,gear_speed_tol=5,gear_ramp=.25,recovery_speed_ramp=.5,recovery_torque_ramp=.5,max_gap_ms=150,handshake_timeout_ms=30000,speed_limit=6000,torque_limit=20000,speed_tolerance=10,torque_tolerance=5),rig=[dict(name="DUT",ratio=5,efficiency=.95),dict(name="Output SGB",ratio=2,efficiency=.98)])
def excel(blob,name):
    if name.lower().endswith(".xlsx"):
        import openpyxl
        w=openpyxl.load_workbook(io.BytesIO(blob),read_only=True,data_only=True)
        try:rows=list(w["Steps" if "Steps" in w.sheetnames else w.sheetnames[0]].values)
        finally:w.close()
    elif name.lower().endswith(".xls"):
        import xlrd
        w=xlrd.open_workbook(file_contents=blob);s=w.sheet_by_name("Steps") if "Steps" in w.sheet_names() else w.sheet_by_index(0);rows=[s.row_values(i) for i in range(s.nrows)]
    else:raise ValueError("XLS or XLSX required")
    keys=[str(x or "").strip().lower() for x in rows[0]];out=[]
    for r in rows[1:]:
        if not any(x not in ("",None) for x in r):continue
        d={k:v for k,v in zip(keys,r) if k and v not in ("",None)}
        if "dwell_ms" not in d:d["dwell_ms"]=round((float(d.pop("dwell_hr",0))*3600+float(d.pop("dwell_min",0))*60)*1000)
        d.setdefault("repeats",1);out.append(d)
    return out
class Sim:
    def __init__(self,l,settings=None,folder=None):
        self.l=l;self.settings=settings or defaults();self.folder=pathlib.Path(folder) if folder else None
        d=self.settings;self.rig=d["rig"];self.model=Plant(d.get("plant"));self.fault_gb=0
        if not 1<=len(d["steps"])<=4096 or not 1<=len(self.rig)<=64:raise ValueError("Invalid count")
        for g in self.rig:
            if not math.isfinite(float(g["ratio"])) or float(g["ratio"])<=0 or not 0<float(g["efficiency"])<=1:raise ValueError("Invalid gearbox")
            for value in g.get("gears",{}).values():
                if not math.isfinite(float(value)) or float(value)<=0:raise ValueError("Invalid gear ratio")
        a=(Step*len(d["steps"]))(*(st(Step,x) for x in d["steps"]));c=st(Config,d["config"])
        self.p=l.LVP_CreateProfile(a,len(a),C.byref(c),secrets.randbits(40)<<20|1)
        if not self.p:raise ValueError("Profile validation failed")
        self.s=None;self.new_shutdown()
        self.o=ProfileOut();self.sd=ShutdownOut();self.now=0;self.cid=0;self.gear=1;self.speed=0.;self.torque=0.;self.drive=0
        self.ramp=None;self.shutdown=False;self.hold=False;self.internal=True;self.scurve=False;self.inject="none"
        self.history=collections.deque(maxlen=1000);self.logs=collections.deque(maxlen=5000);self.lat=collections.deque(maxlen=10000)
        self.calls=0;self.saved=0;self.checkpoint_status="none";self.shutdown_reason="none";self.run_active=False
    def new_shutdown(self):
        if self.s:self.l.LVP_DestroyShutdown(self.s);self.s=None
        c=ShutdownConfig(torque_ramp=.5,speed_ramp=.5,torque_tol=5,speed_tol=5,stable_ms=100,timeout_ms=30000,drive_off_enable=1)
        self.s=self.l.LVP_CreateShutdown(C.byref(c))
        if not self.s:raise RuntimeError("Shutdown init failed")
    def close(self):
        if self.p:self.l.LVP_DestroyProfile(self.p);self.p=None
        if self.s:self.l.LVP_DestroyShutdown(self.s);self.s=None
    def event(self,e):
        r=dict(time_ms=self.now,event=e,step=self.o.step_id,block=self.o.block_cycle,cycle=self.o.profile_cycle,dwell_ms=self.o.dwell_ms);self.history.append(r)
        if self.folder:
            self.folder.mkdir(parents=True,exist_ok=True);p=self.folder/"Execution_History.csv";new=not p.exists()
            with p.open("a",newline="",encoding="utf-8") as f:
                w=csv.DictWriter(f,fieldnames=list(r));w.writeheader() if new else None;w.writerow(r)
    @staticmethod
    def read_tracker(path):
        with path.open(newline="",encoding="utf-8") as f:r={v["field"]:v["value"] for v in csv.DictReader(f)}
        digest=r.pop("sha256");d={k:int(v) for k,v in r.items()}
        if hashlib.sha256(json.dumps(d,sort_keys=True).encode()).hexdigest()!=digest:raise ValueError("Tracker checksum mismatch")
        return d
    def discard_tracker(self):
        if self.folder:
            for name in ("Tracker.csv","Tracker.bak","Tracker.tmp","Tracker.bak.tmp"):
                (self.folder/name).unlink(missing_ok=True)
    def checkpoint(self):
        c=Checkpoint()
        if self.l.LVP_GetCheckpoint(self.p,C.byref(c))!=0:self.checkpoint_status="not available";return
        d=obj(c);digest=hashlib.sha256(json.dumps(d,sort_keys=True).encode()).hexdigest()
        if self.folder:
            self.folder.mkdir(parents=True,exist_ok=True);p=self.folder/"Tracker.csv";tmp=self.folder/"Tracker.tmp"
            with tmp.open("w",newline="",encoding="utf-8") as f:
                w=csv.writer(f);w.writerow(["field","value"]);w.writerows(d.items());w.writerow(["sha256",digest]);f.flush();os.fsync(f.fileno())
            if p.exists():
                try:self.read_tracker(p)
                except (OSError,KeyError,ValueError,TypeError):pass
                else:
                    backup_tmp=self.folder/"Tracker.bak.tmp"
                    with backup_tmp.open("wb") as f:f.write(p.read_bytes());f.flush();os.fsync(f.fileno())
                    os.replace(backup_tmp,self.folder/"Tracker.bak")
            os.replace(tmp,p)
        self.saved=self.now;self.checkpoint_status="saved"
    def recover(self):
        if not self.folder:raise ValueError("No folder")
        for p in [self.folder/"Tracker.csv",self.folder/"Tracker.bak"]:
            try:
                c=st(Checkpoint,self.read_tracker(p))
                if self.l.LVP_RestoreCheckpoint(self.p,C.byref(c))==0:
                    step=next(x for x in self.settings["steps"] if x["id"]==c.step_id)
                    self.checkpoint_status="restored "+p.name
                    self.o.state=11;self.o.step_id=c.step_id;self.o.profile_cycle=c.cycle;self.o.block_cycle=c.block_cycle
                    self.o.block_id=step.get("block",0);self.o.gear=step["gear"];self.o.interlock=step.get("interlock",0)
                    self.o.dwell_ms=c.dwell_ms;self.o.remaining_ms=step["dwell_ms"]-c.dwell_ms;self.o.total_dwell_ms=c.total_dwell_ms
                    self.o.total_elapsed_ms=c.elapsed_ms
                    for field in ("speed_ramps","speed_deramps","torque_ramps","torque_deramps"):setattr(self.o,field,getattr(c,field))
                    self.event("restore");return
            except (OSError,KeyError,ValueError,TypeError):pass
        raise ValueError("No matching checkpoint")
    @staticmethod
    def phase(a,b,current):
        if a==b:return 0
        if a*b<0:return 2 if current*a>0 else 1
        return 1 if abs(b)>abs(a) else 2
    def plant(self,key,sp,tq,sr,tr):
        k=(key,sp,tq,sr,tr)
        if self.ramp is None or self.ramp[0]!=k:self.ramp=(k,self.now,self.speed,self.torque)
        _,t,a,b=self.ramp;e=(self.now-t)/1000
        fs=min(1,e/sr) if sr>0 else 1;ft=min(1,e/tr) if tr>0 else 1
        self.speed=a+(sp-a)*fs;self.torque=b+(tq-b)*ft
        done=self.model.step(k,sp,tq,sr,tr,bool(self.drive))
        if self.model.mode=="dynamic" or self.model.fault!="none":
            self.speed=self.model.speed_fb;self.torque=self.model.torque_fb
            fs=1 if done else min(fs,.999);ft=1 if done else min(ft,.999)
        if self.inject=="stuck_torque":self.torque=100.;ft=0
        return fs>=1 and ft>=1,self.phase(a,sp,self.speed) if fs<1 else 0,self.phase(b,tq,self.torque) if ft<1 else 0
    def tick(self,cmd=0,**kw):
        self.now+=50;self.calls+=1;p=self.o;old=(p.state,p.step_id,p.block_cycle,p.profile_cycle);kind=p.request_kind;ack=sp=tp=0
        if not self.shutdown:
            if self.inject=="fault" or self.model.fault=="motor_trip":self.drive=0
            if p.drive_on and self.inject!="fault":self.drive=int(self.model.fault!="motor_trip")
            if p.drive_off:self.drive=0
            if kind==1:ack=int(self.inject!="interlock")
            elif kind==2:ack=int(self.drive and self.inject!="drive")
            elif kind==3:ack=int(not self.drive)
            elif kind==4:
                if self.inject!="gear" and self.model.fault!="gear_jam":self.gear=p.gear;ack=1
            elif kind==5:
                done,sp,tp=self.plant(p.request_id,p.speed,p.torque,p.speed_ramp,p.torque_ramp);ack=int(done and self.inject!="ramp")
            elif p.state==9 and (self.model.mode=="dynamic" or self.model.fault!="none"):
                self.plant(p.request_id,p.speed,p.torque,p.speed_ramp,p.torque_ramp)
            elif p.state==10 and self.model.mode=="dynamic":
                self.plant("pause",self.speed,self.torque,0.,0.)
        if cmd:self.cid+=1
        i=ProfileIn(now_ms=self.now,command_id=self.cid if cmd else 0,command=cmd,actual_gear=self.gear,actual_speed=self.speed,actual_torque=self.torque,feedback_valid=int(self.inject!="feedback"),drive_ready=self.drive,drive_off=1-self.drive,drive_permit=1,shift_safe=int(self.inject!="gear" and self.model.fault!="gear_jam"),ack_id=p.request_id-(1 if p.request_id and self.inject=="stale" else 0),ack_kind=kind,ack_ok=ack,external_fault=int(self.inject=="fault"),ramp_phase=1 if 1 in (sp,tp) else 2 if 2 in (sp,tp) else 0,speed_phase=sp,torque_phase=tp,internal_enable=int(self.internal),internal_scurve=int(self.scurve),dwell_hold=int(self.hold),**kw)
        t=time.perf_counter_ns()
        if self.l.LVP_ExecuteProfile(self.p,C.byref(i),C.byref(self.o)):raise RuntimeError("Native call rejected")
        self.lat.append((time.perf_counter_ns()-t)/1000)
        if self.run_active and not self.shutdown and (p.state in (11,12,13) or self.inject=="fault"):
            self.begin_shutdown("complete" if p.state==12 else "external fault" if self.inject=="fault" else "operator stop" if cmd==2 else "profile error")
        if self.shutdown:
            if self.inject=="fault":
                self.drive=0
                # Emergency path in synthetic plant, never use controlled sequence as safety.
                if self.model.mode=="ideal":self.speed=self.torque=0.;self.model.speed=self.model.torque=0.
            elif self.sd.stage in (1,2):self.plant(-self.sd.stage,self.sd.speed,self.sd.torque,self.sd.speed_ramp,self.sd.torque_ramp)
            if self.sd.drive_off:self.drive=0
            si=ShutdownIn(now_ms=self.now,start_id=1,current_speed=self.speed,actual_speed=self.speed,actual_torque=self.torque,feedback_valid=int(self.inject!="feedback"),drive_permit=1,drive_off=1-self.drive,emergency=int(self.inject=="fault"))
            stage=self.sd.stage
            if self.l.LVP_ExecuteShutdown(self.s,C.byref(si),C.byref(self.sd)):raise RuntimeError("Shutdown call rejected")
            if stage!=self.sd.stage:self.event("shutdown stage:"+str(self.sd.stage))
            if self.sd.stage in (4,5):self.run_active=False
        if old!=(p.state,p.step_id,p.block_cycle,p.profile_cycle):
            self.event("state:"+str(p.state))
            if p.state==12:
                self.checkpoint_status="completed"
                self.discard_tracker()
        if cmd:self.event("command:"+str(cmd)+" result:"+str(p.command_result))
        if p.log_trigger:self.logs.append(dict(time_ms=self.now,step=p.step_id,speed=self.speed,torque=self.torque,target_speed=p.speed,target_torque=p.torque,log_id=p.log_id))
        if self.folder and (p.checkpoint_request or (p.state not in (0,11,12,13) and self.now-self.saved>=1000)) and p.state not in (0,12,13):self.checkpoint()
        return p
    def checked_command(self,cmd,**kw):
        self.tick(cmd,**kw)
        if self.o.command_ack!=self.cid or self.o.command_result!=0:
            raise ValueError("Command rejected (state "+str(self.o.state)+", code "+str(self.o.command_result)+")")
    def begin_shutdown(self,reason):
        self.new_shutdown();self.shutdown=True;self.shutdown_reason=reason;self.sd=ShutdownOut();self.ramp=None
        self.event("shutdown requested:"+reason)
    def stop(self):
        if self.shutdown and self.sd.stage!=5:return
        if self.inject=="fault":
            self.tick()
        elif self.o.state not in (0,11,12,13):self.checked_command(2)
        if not self.shutdown or self.sd.stage==5:self.begin_shutdown("operator stop")
    def ready_to_start(self):
        if self.inject=="fault":raise ValueError("Clear external fault before restarting")
        if self.model.fault in ("motor_trip","gear_jam"):raise ValueError("Clear motor trip or gearbox jam before restarting")
        if self.shutdown and not self.sd.completed:raise ValueError("Shutdown incomplete: clear injection and retry Stop")
        if self.inject=="feedback":raise ValueError("Restore feedback before restarting")
    def measure(self):
        n=len(self.rig);ri=(RatioIn*n)();ro=(RatioOut*n)();pp=(PowerPoint*(n+1))();q=(BoundaryPort*(2*n+2))();b=(Boundary*(n+1))();o=(PowerOut*(n+1))()
        rpm=self.speed;tq=self.torque;valid=int(self.inject!="feedback");pp[0]=PowerPoint(rpm=rpm,torque=tq,direction=1,valid=valid)
        for k,g in enumerate(self.rig):
            r=float(g.get("gears",{}).get(str(self.gear),g["ratio"]));e=float(g["efficiency"]);ar,ae=self.model.gearbox(r,e,k==self.fault_gb);nr=rpm/ar;nt=tq*ar*ae
            if self.model.fault=="gear_jam" and k==self.fault_gb:nr=0.;nt=0.
            ri[k]=RatioIn(input_rpm=rpm,output_rpm=nr,expected=r,tolerance_pct=2,min_rpm=1,enabled=1,valid=valid,shifting=int(self.o.state in (4,5,6,7)))
            pp[k+1]=PowerPoint(rpm=nr,torque=nt,direction=1,valid=valid);q[2*k]=BoundaryPort(point=k,direction=1);q[2*k+1]=BoundaryPort(point=k+1,direction=-1);b[k]=Boundary(first=2*k,count=2,min_kw=.01);rpm,tq=nr,nt
        q[2*n]=BoundaryPort(point=0,direction=1);q[2*n+1]=BoundaryPort(point=n,direction=-1);b[n]=Boundary(first=2*n,count=2,min_kw=.01)
        self.l.LVP_MonitorGearRatio(ri,ro,n);self.l.LVP_CalculatePowerEfficiency(pp,n+1,q,2*n+2,b,o,n+1)
        return [dict(name=g["name"],**obj(ro[k])) for k,g in enumerate(self.rig)],[dict(name=self.rig[k]["name"] if k<n else "Overall",**obj(o[k])) for k in range(n+1)]
    def status(self):
        r,p=self.measure();ts=sorted(self.lat)
        def pct(x):return ts[int(x*(len(ts)-1))] if ts else 0
        return dict(plant=self.model.status(),shutdown_active=self.shutdown,shutdown_reason=self.shutdown_reason,hold=self.hold,internal=self.internal,scurve=self.scurve,injection=self.inject,now_ms=self.now,calls=self.calls,profile=obj(self.o),shutdown=obj(self.sd),speed=self.speed,torque=self.torque,gear=self.gear,drive=self.drive,checkpoint=self.checkpoint_status,ratios=r,powers=p,history=list(self.history)[-50:],logs=list(self.logs)[-200:],performance=dict(p50_us=pct(.5),p95_us=pct(.95),p99_us=pct(.99),max_us=max(ts,default=0)))
    def action(self,d):
        a=d["action"]
        if a in ("fresh","continue"):
            self.ready_to_start()
            expected=(0,11,12,13) if a=="fresh" else (10,11)
            if self.o.state not in expected:raise ValueError("Command rejected: invalid state")
            self.shutdown=False;self.shutdown_reason="none";self.sd=ShutdownOut();self.ramp=None
            if a=="fresh":
                self.discard_tracker();self.hold=False;self.logs.clear();self.lat.clear();self.checkpoint_status="new run"
            self.checked_command(1 if a=="fresh" else 4);self.run_active=True
        elif a=="stop":self.stop()
        elif a in ("pause","skip","repeat","clear_override"):self.checked_command({"pause":3,"skip":5,"repeat":10,"clear_override":9}[a])
        elif a=="jump":self.checked_command(6,jump_step=int(d["step"]))
        elif a=="override":self.checked_command(8,override_speed=float(d["speed"]),override_torque=float(d["torque"]),override_dwell_ms=int(d["dwell_ms"]),override_speed_ramp=float(d["speed_ramp"]),override_torque_ramp=float(d["torque_ramp"]))
        elif a=="checkpoint":
            if self.o.state in (0,12,13) or self.o.override_active:raise ValueError("Checkpoint unavailable in this state")
            self.checked_command(7);self.checkpoint()
            if self.checkpoint_status!="saved":raise ValueError("Checkpoint unavailable in this state")
        elif a=="hold":self.hold=bool(d["enabled"])
        elif a=="internal":self.internal=bool(d["enabled"]);self.scurve=bool(d.get("scurve"))
        elif a=="plant_fault":
            k=int(d.get("gearbox",0))
            if not 0<=k<len(self.rig):raise ValueError("Invalid gearbox index")
            self.model.inject(d["kind"],d.get("severity",.3));self.fault_gb=k;self.event("plant fault:"+d["kind"])
        elif a=="inject":
            if d["kind"] not in ("none","gear","drive","ramp","interlock","stale","feedback","fault","stuck_torque"):raise ValueError("Unknown injection")
            self.inject=d["kind"]
        elif a=="advance":
            for _ in range(max(1,min(2000,int(d.get("ticks",1))))):
                self.tick()
                if self.shutdown and self.sd.stage in (4,5) or self.o.state in (12,13) and not self.shutdown:break
        else:raise ValueError("Unknown action")
        return self.status()
def main():
    a=argparse.ArgumentParser(description="LVProfile Simulator — offline, no hardware")
    default_lib=ROOT/"native"/"LVProfileExecutor.dll" if FROZEN else ROOT/"target"/"release"/("LVProfileExecutor.dll" if os.name=="nt" else "libLVProfileExecutor.so")
    default_folder=pathlib.Path(os.environ.get("LOCALAPPDATA",str(pathlib.Path.home())))/"LVProfileSimulator"/"session" if FROZEN else HERE/"session"
    a.add_argument("--library",default=str(default_lib));a.add_argument("--port",type=int,default=8765);a.add_argument("--folder",default=str(default_folder));a.add_argument("--no-browser",action="store_true");a=a.parse_args()
    l=bind(a.library);sim=Sim(l,folder=a.folder)
    class H(BaseHTTPRequestHandler):
        def reply(self,v,code=200,typ="application/json"):
            if typ=="application/json":v=json.dumps(v,allow_nan=False).encode()
            self.send_response(code);self.send_header("Content-Type",typ);self.send_header("Content-Length",str(len(v)));self.send_header("Cache-Control","no-store");self.end_headers();self.wfile.write(v)
        def do_GET(self):
            if self.path=="/":self.reply((HERE/"index.html").read_bytes(),typ="text/html; charset=utf-8")
            elif self.path=="/api/status":self.reply(sim.status())
            elif self.path=="/api/config":self.reply(sim.settings)
            elif self.path=="/api/profile.csv":
                f=io.StringIO();rows=sim.settings["steps"];w=csv.DictWriter(f,fieldnames=[k for k,_ in Step._fields_]);w.writeheader();w.writerows(rows);self.reply(f.getvalue().encode(),typ="text/csv")
            elif self.path=="/api/profile.xlsx":
                try:
                    import openpyxl
                    w=openpyxl.Workbook();sheet=w.active;sheet.title="Steps";keys=[k for k,_ in Step._fields_];sheet.append(keys)
                    for row in sim.settings["steps"]:sheet.append([row.get(k,0) for k in keys])
                    cfg=w.create_sheet("Profile");cfg.append(["parameter","value"]);cfg.append(["cycles",sim.settings["config"]["cycles"]]);out=io.BytesIO();w.save(out);self.reply(out.getvalue(),typ="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
                except ImportError:self.reply({"error":"Install openpyxl for XLSX export"},400)
            elif self.path in ("/api/history.csv","/api/log.csv"):
                r=list(sim.history if self.path.endswith("history.csv") else sim.logs);f=io.StringIO()
                if r:w=csv.DictWriter(f,fieldnames=list(r[0]));w.writeheader();w.writerows(r)
                self.reply(f.getvalue().encode(),typ="text/csv")
            else:self.reply({"error":"not found"},404)
        def do_POST(self):
            nonlocal sim
            if self.headers.get("Content-Type","").split(";")[0]!="application/json":self.reply({"error":"JSON required"},415);return
            if self.headers.get("Origin") not in (None,f"http://127.0.0.1:{a.port}",f"http://localhost:{a.port}"):self.reply({"error":"origin rejected"},403);return
            try:
                n=int(self.headers.get("Content-Length","0"))
                if not 0<n<=8000000:raise ValueError("Invalid body")
                d=json.loads(self.rfile.read(n))
                if self.path=="/api/action":self.reply(sim.action(d))
                elif self.path=="/api/generate":self.reply(generate(d))
                elif self.path=="/api/rld":
                    trace=rld.read_trace(base64.b64decode(d["file"],validate=True),d["filename"],d.get("mapping",{}),d.get("time_unit","s")) if "file" in d else rld.demo()
                    self.reply(rld.convert(trace,d.get("options",{})))
                elif self.path=="/api/config":
                    if sim.o.state not in (0,11,12,13) or sim.shutdown and not sim.sd.completed or sim.drive:raise ValueError("Complete shutdown before changing configuration")
                    settings=d["settings"]
                    if "excel" in d:settings["steps"]=excel(base64.b64decode(d["excel"],validate=True),d["filename"])
                    new=Sim(l,settings,a.folder)
                    try:
                        if d.get("recover"):new.recover()
                    except Exception:new.close();raise
                    sim.close();sim=new;self.reply(sim.status())
                else:self.reply({"error":"not found"},404)
            except Exception as e:self.reply({"error":str(e)},400)
    try:
        with HTTPServer(("127.0.0.1",a.port),H) as http:
            a.port=http.server_port
            url="http://127.0.0.1:"+str(a.port)
            print("Simulation only: "+url,flush=True)
            print("Session folder: "+str(pathlib.Path(a.folder).resolve()),flush=True)
            print("Close this console or press Ctrl+C to exit.",flush=True)
            if FROZEN and not a.no_browser:
                try:webbrowser.open(url)
                except Exception as exc:print("Open the URL manually:",exc,flush=True)
            try:http.serve_forever()
            except KeyboardInterrupt:pass
    finally:sim.close()
if __name__=="__main__":main()
