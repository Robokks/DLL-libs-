"""Browser regression suite against the packaged Windows simulator."""
import argparse,pathlib,subprocess,tempfile,time,socket,urllib.request,os
from playwright.sync_api import sync_playwright,expect
def main():
    p=argparse.ArgumentParser();p.add_argument("exe");p.add_argument("--screenshots",default="dist/screenshots");a=p.parse_args()
    exe=pathlib.Path(a.exe).resolve();shots=pathlib.Path(a.screenshots).resolve();shots.mkdir(parents=True,exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        with socket.socket() as sock:sock.bind(("127.0.0.1",0));port=sock.getsockname()[1]
        url=f"http://127.0.0.1:{port}"
        log=pathlib.Path(tmp)/"app.log"
        with log.open("wb") as out:
            proc=subprocess.Popen([str(exe),"--port",str(port),"--folder",str(pathlib.Path(tmp)/"session"),"--no-browser"],stdout=out,stderr=subprocess.STDOUT,cwd=tmp)
            try:
                for _ in range(120):
                    if proc.poll() is not None:raise RuntimeError("EXE exited")
                    try:
                        with urllib.request.urlopen(url+"/api/status",timeout=2) as response:assert response.status==200
                        break
                    except OSError:time.sleep(.5)
                else:raise RuntimeError("Startup timeout")
                with sync_playwright() as pw:
                    browser=pw.chromium.launch(headless=True)
                    page=browser.new_page(viewport={"width":1440,"height":900},device_scale_factor=1)
                    errors=[];page.on("pageerror",lambda error:errors.append(str(error)))
                    page.goto(url);expect(page.locator("#stateBadge")).to_have_text("Idle")
                    expect(page.locator("#rigDiagram .machine")).to_have_count(4)
                    expect(page.locator('[data-action="pause"]')).to_be_disabled()
                    expect(page.locator('[data-action="fresh"]')).to_be_enabled()
                    page.screenshot(path=str(shots/"01-execution-light.png"),full_page=True)
                    page.locator("#theme").click();expect(page.locator("html")).to_have_attribute("data-theme","dark")
                    page.screenshot(path=str(shots/"02-execution-dark.png"),full_page=True)
                    page.locator("#theme").click()
                    def tab(name):page.locator('[data-tab="'+name+'"]').click();expect(page.locator("#"+name)).to_be_visible()
                    tab("configuration");expect(page.locator("#stepEditor tbody tr")).to_have_count(3)
                    page.locator("#addStep").click();expect(page.locator("#stepEditor tbody tr")).to_have_count(4)
                    page.locator("#removeStep").click();expect(page.locator("#stepEditor tbody tr")).to_have_count(3)
                    page.locator('[data-step="1"][data-key="id"]').fill("1")
                    page.locator("#apply").click();expect(page.locator("#err")).to_contain_text("validation",ignore_case=True)
                    page.locator('[data-step="1"][data-key="id"]').fill("2")
                    page.locator("#apply").click();expect(page.locator("#notice")).to_have_text("Configuration applied")
                    page.screenshot(path=str(shots/"03-profile-setup.png"),full_page=True)
                    tab("plant");expect(page.locator('[data-path="plant.speed_pid.kp"]')).to_be_visible()
                    page.locator("#addGear").click();expect(page.locator("#gearEditor tbody tr")).to_have_count(3)
                    page.locator("#removeGear").click();expect(page.locator("#gearEditor tbody tr")).to_have_count(2)
                    page.locator("#modelApply").click();expect(page.locator("#notice")).to_have_text("Configuration applied")
                    page.screenshot(path=str(shots/"04-rig-pid.png"),full_page=True)
                    tab("generator");page.locator("#genKind").select_option("matrix");page.locator("#genGears").fill("1,2");page.locator("#genPoints").fill("3")
                    page.locator("#generate").click();expect(page.locator("#genSummary")).to_contain_text("18 steps")
                    page.screenshot(path=str(shots/"05-generator.png"),full_page=True)
                    tab("rld");page.locator("#rldDemo").click();expect(page.locator("#rldInfo")).to_contain_text("8 recorded samples")
                    page.screenshot(path=str(shots/"06-rld.png"),full_page=True)
                    tab("run");page.locator('[data-action="fresh"]').click();expect(page.locator("#play")).to_have_text("Freeze simulation clock")
                    expect(page.locator("#stateBadge")).to_have_text("Dwell",timeout=15000)
                    page.locator('[data-action="pause"]').click();expect(page.locator("#stateBadge")).to_have_text("Paused")
                    page.locator('[data-action="checkpoint"]').click();expect(page.locator("#notice")).to_have_text("Checkpoint saved")
                    page.locator('[data-action="continue"]').click();expect(page.locator("#stateBadge")).to_have_text("Dwell",timeout=15000)
                    page.locator('[data-action="stop"]').click();expect(page.locator("#stateBadge")).to_have_text("Shutdown in progress")
                    expect(page.locator("#shutdown")).to_contain_text("Complete",timeout=15000)
                    # Regression: completed shutdown must permit both continuation and fresh restart.
                    for command in ("continue","fresh","fresh"):
                        expect(page.locator('[data-action="'+command+'"]')).to_be_enabled()
                        page.locator('[data-action="'+command+'"]').click()
                        expect(page.locator("#stateBadge")).to_have_text("Dwell",timeout=15000)
                        page.locator('[data-action="stop"]').click()
                        expect(page.locator("#shutdown")).to_contain_text("Complete",timeout=15000)
                    # Normal completion triggers independent shutdown automatically.
                    page.locator("#rate").select_option("100")
                    page.locator('[data-action="fresh"]').click()
                    expect(page.locator("#stateBadge")).to_have_text("Complete",timeout=30000)
                    expect(page.locator("#shutdown")).to_contain_text("Complete")
                    expect(page.locator('[data-action="fresh"]')).to_be_enabled()
                    page.screenshot(path=str(shots/"10-completed-shutdown.png"),full_page=True)
                    tab("monitor");expect(page.locator("#ratio table")).to_be_visible();expect(page.locator("#power table")).to_be_visible()
                    page.screenshot(path=str(shots/"07-monitoring.png"),full_page=True)
                    tab("history");expect(page.locator("#events table")).to_be_visible()
                    tab("qa");expect(page.locator("#perf .tile").first).to_be_visible()
                    page.screenshot(path=str(shots/"08-qa.png"),full_page=True)
                    page.set_viewport_size({"width":390,"height":844});tab("run")
                    assert page.evaluate("document.documentElement.scrollWidth <= innerWidth+1"),"Mobile page horizontal overflow"
                    page.screenshot(path=str(shots/"09-mobile.png"),full_page=True)
                    assert not errors,errors
                    browser.close()
                print("PASS: browser navigation, theme, profile validation, editable steps/gearboxes, PID fields, generation, RLD, fresh/pause/checkpoint/resume/shutdown, monitoring, responsive layout; no JavaScript page errors")
            finally:
                if os.name=="nt":subprocess.run(["taskkill","/PID",str(proc.pid),"/T","/F"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=False)
                else:proc.terminate()
                try:proc.wait(timeout=15)
                except subprocess.TimeoutExpired:proc.kill();proc.wait()
        print(log.read_text(errors="replace")[-3000:])
if __name__=="__main__":main()
