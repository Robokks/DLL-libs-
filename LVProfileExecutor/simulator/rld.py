"""Road-load trace import and conversion. Recorded time is not native step wall time."""
import csv,io,math,bisect
from decimal import Decimal, InvalidOperation
MAX_ROWS=200000
def finite(x,name):
    v=float(x)
    if not math.isfinite(v):raise ValueError("Invalid "+name)
    return v
def read_trace(blob,name,mapping,time_unit="s"):
    if name.lower().endswith(".csv"):
        rows=csv.DictReader(io.StringIO(blob.decode("utf-8-sig")))
        return normalize(rows,mapping,time_unit)
    if name.lower().endswith(".xlsx"):
        import openpyxl
        w=openpyxl.load_workbook(io.BytesIO(blob),read_only=True,data_only=True)
        try:
            rows=w["RLD" if "RLD" in w.sheetnames else w.sheetnames[0]].values
            keys=next(rows,None)
            if not keys:raise ValueError("Empty workbook")
            return normalize((dict(zip(keys,row)) for row in rows),mapping,time_unit)
        finally:w.close()
    if name.lower().endswith(".xls"):
        import xlrd
        w=xlrd.open_workbook(file_contents=blob);sh=w.sheet_by_name("RLD") if "RLD" in w.sheet_names() else w.sheet_by_index(0)
        if not sh.nrows:raise ValueError("Empty workbook")
        keys=sh.row_values(0)
        return normalize((dict(zip(keys,sh.row_values(i))) for i in range(1,sh.nrows)),mapping,time_unit)
    raise ValueError("Use CSV, XLS or XLSX")
def normalize(rows,mapping,time_unit="s"):
    if time_unit not in ("s","ms"):raise ValueError("Time unit must be s or ms")
    keys=[mapping.get(k,k) for k in ("time","speed","torque","gear")]
    if len(set(keys))!=4:raise ValueError("Column mappings must be distinct")
    result=[];origin=None
    for i,row in enumerate(rows):
        if i>=MAX_ROWS:raise ValueError("Trace row limit exceeded")
        if all(row.get(k) in (None,"") for k in keys):continue
        try:
            ts=Decimal(str(row[keys[0]]))
            if not ts.is_finite():raise ValueError("Invalid time")
            if origin is None:origin=ts
            ms=(ts-origin)*(1000 if time_unit=="s" else 1)
            if ms!=ms.to_integral_value() or ms<0 or ms>31536000000:raise ValueError("Time must resolve to integer ms within one year")
            tm=int(ms);speed=finite(row[keys[1]],"speed");torque=finite(row[keys[2]],"torque")
            gear=Decimal(str(row[keys[3]]))
            if not gear.is_finite() or gear!=gear.to_integral_value() or not -2147483648<=gear<=2147483647:raise ValueError("Invalid gear")
            if result and tm<=result[-1]["time_ms"]:raise ValueError("Time must be strictly increasing")
            result.append(dict(time_ms=tm,speed=speed,torque=torque,gear=int(gear)))
        except (KeyError,TypeError,ValueError,InvalidOperation,OverflowError) as e:raise ValueError("RLD row "+str(i+2)+": "+str(e)) from e
    if len(result)<2:raise ValueError("At least two samples required")
    return result
def demo():
    return normalize([dict(time=t,speed=s,torque=q,gear=g) for t,s,q,g in [(0,0,0,1),(2,600,80,1),(4,1200,180,1),(5,100,0,1),(6,100,0,2),(8,1500,220,2),(10,1300,-80,2),(12,0,0,2)]],{})
def integer(v,name,lo,hi):
    x=finite(v,name)
    if int(x)!=x or not lo<=x<=hi:raise ValueError("Invalid "+name)
    return int(x)
def convert(trace,options):
    """Native profile conversion preserves samples or resamples; actual cycle time includes handshakes."""
    interval=integer(options.get("interval_ms",50),"interval_ms",50,86400000)
    if interval%50:raise ValueError("Interval must be a multiple of 50 ms")
    cycles=integer(options.get("cycles",1),"cycles",1,1000000)
    speed_scale=finite(options.get("speed_scale",1),"speed_scale");torque_scale=finite(options.get("torque_scale",1),"torque_scale")
    first_ramp=finite(options.get("initial_ramp_s",1),"initial_ramp_s")
    if not 0<=first_ramp<=86400:raise ValueError("Invalid initial ramp")
    max_gap=integer(options.get("max_gap_ms",10000),"max_gap_ms",50,31536000000)
    times=[r["time_ms"] for r in trace]
    if any(b-a>max_gap for a,b in zip(times,times[1:])):raise ValueError("Recorded gap exceeds configured maximum")
    mode=options.get("mode","recorded")
    if mode not in ("recorded","resampled"):raise ValueError("Unknown conversion mode")
    if mode=="recorded":
        points=trace
    else:
        if times[-1]//interval+len(trace)>MAX_ROWS:raise ValueError("Resampled trace too large")
        grid=set(range(0,times[-1]+1,interval));grid.add(times[-1])
        # Retain exact recorded gear-change times, even off-grid.
        grid.update(b["time_ms"] for a,b in zip(trace,trace[1:]) if a["gear"]!=b["gear"])
        points=[]
        for tm in sorted(grid):
            j=bisect.bisect_right(times,tm)-1;a=trace[j]
            if j+1==len(trace):sp,tq=a["speed"],a["torque"]
            else:
                b=trace[j+1];f=(tm-a["time_ms"])/(b["time_ms"]-a["time_ms"])
                sp=a["speed"]+(b["speed"]-a["speed"])*f;tq=a["torque"]+(b["torque"]-a["torque"])*f
            points.append(dict(time_ms=tm,speed=sp,torque=tq,gear=a["gear"]))
    if len(points)>4096:raise ValueError("Native profile limit 4096 steps; increase resample interval or split trace")
    steps=[];previous=None
    for i,r in enumerate(points):
        sp=finite(r["speed"]*speed_scale,"scaled speed");tq=finite(r["torque"]*torque_scale,"scaled torque")
        dt=first_ramp if previous is None else (r["time_ms"]-previous["time_ms"])/1000
        steps.append(dict(id=i+1,gear=r["gear"],block=0,repeats=1,speed=sp,torque=tq,speed_ramp=dt,torque_ramp=dt,dwell_ms=0,interlock=0,log_ramp_ms=interval,log_deramp_ms=interval,log_dwell_ms=interval))
        previous=r
    return dict(steps=steps,cycles=cycles,recorded_duration_ms=times[-1],planned_dwell_ms=0,nominal_ramp_ms=round((times[-1]+first_ramp*1000)*cycles),gear_changes=sum(a["gear"]!=b["gear"] for a,b in zip(points,points[1:])),source_samples=len(trace),converted_samples=len(points),preview=[dict(time_ms=r["time_ms"],speed=r["speed"]*speed_scale,torque=r["torque"]*torque_scale,gear=r["gear"]) for r in points[:400]],warning="Step mode adds handshake, gear shifting and settling time. It is not time-exact recorded replay.")
