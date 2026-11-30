"""Smoke-test the actual packaged executable via its loopback service."""
import argparse,base64,io,json,pathlib,socket,subprocess,tempfile,time,urllib.request,zipfile,os
def main():
    ap=argparse.ArgumentParser();ap.add_argument("exe");args=ap.parse_args()
    exe=pathlib.Path(args.exe).resolve()
    with tempfile.TemporaryDirectory() as tmp:
        with socket.socket() as sock:
            sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
        url=f"http://127.0.0.1:{port}"
        def raw(path,d=None):
            body=json.dumps(d).encode() if d is not None else None
            req=urllib.request.Request(url+path,data=body,headers={"Content-Type":"application/json"} if body else {})
            with urllib.request.urlopen(req,timeout=20) as r:return r.read()
        def api(path,d=None):return json.loads(raw(path,d))
        log=pathlib.Path(tmp)/"server.log"
        with log.open("wb") as stream:
            proc=subprocess.Popen([str(exe),"--no-browser","--port",str(port),"--folder",str(pathlib.Path(tmp)/"session")],stdout=stream,stderr=subprocess.STDOUT,cwd=tmp)
            try:
                for _ in range(120):
                    if proc.poll() is not None:raise RuntimeError("EXE exited before startup")
                    try:
                        api("/api/status");break
                    except (OSError,ValueError):time.sleep(.5)
                else:raise RuntimeError("EXE startup timeout")
                html=raw("/").decode()
                for page in ("Virtual rig & PID","Profile generator","RLD profile","Performance & QA"):assert page in html,page
                settings=api("/api/config");assert len(settings["steps"])>=1
                result=api("/api/rld",{});assert len(result["steps"])>=2
                gen=api("/api/generate",{"kind":"matrix","gears":[1,2],"points":3});assert len(gen["steps"])==18
                # Verify spreadsheet packages are bundled in EXE, including XLS reader import.
                workbook=raw("/api/profile.xlsx")
                with zipfile.ZipFile(io.BytesIO(workbook)) as z:assert "xl/workbook.xml" in z.namelist()
                api("/api/config",{"settings":settings,"excel":base64.b64encode(workbook).decode(),"filename":"profile.xlsx"})
                api("/api/action",{"action":"fresh"})
                state=api("/api/action",{"action":"advance","ticks":1000})
                assert state["profile"]["state"]==12,state["profile"]
                assert state["profile"]["total_dwell_ms"]==12000
                assert state["performance"]["max_us"]>=0
                api("/api/action",{"action":"stop"})
                state=api("/api/action",{"action":"advance","ticks":200})
                assert state["shutdown"]["completed"]==1,state["shutdown"]
                print("PASS: packaged EXE startup, embedded UI, native profile, RLD, generator, XLSX roundtrip, shutdown")
            finally:
                if os.name=="nt":
                    subprocess.run(["taskkill","/PID",str(proc.pid),"/T","/F"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=False)
                else:proc.terminate()
                try:proc.wait(timeout=15)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
        print(log.read_text(errors="replace")[-5000:])
if __name__=="__main__":main()
