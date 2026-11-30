import argparse,pathlib,tempfile,unittest,time,json
from server import Sim,bind,defaults
import rld
from virtual_plant import Plant,defaults as plant_defaults,generate
LIB=None
class Tests(unittest.TestCase):
    def setUp(self):self.s=Sim(LIB)
    def tearDown(self):self.s.close()
    def until(self,fn,n=10000):
        for _ in range(n):
            self.s.tick()
            if fn():return
        self.fail("state="+str(self.s.o.state))
    def start(self):self.s.tick(1);self.until(lambda:self.s.o.state==9)
    def test_cycles(self):
        self.s.tick(1);self.until(lambda:self.s.o.state==12)
        self.assertEqual(self.s.o.total_dwell_ms,12000);self.assertGreater(self.s.o.speed_ramps,0)
    def test_pause_hold(self):
        self.start();self.s.tick();before=self.s.o.dwell_ms;self.s.tick(3)
        for _ in range(5):self.s.tick()
        self.assertEqual(self.s.o.dwell_ms,before);self.s.tick(4);self.until(lambda:self.s.o.state==9);self.s.hold=True
        for _ in range(5):self.s.tick()
        self.assertEqual(self.s.o.dwell_ms,before)
    def test_jump_skip(self):
        self.start();self.s.tick(6,jump_step=3);self.until(lambda:self.s.o.state==9);self.assertEqual(self.s.o.step_id,3)
        self.s.tick(5);self.until(lambda:self.s.o.state==9);self.assertEqual(self.s.o.step_id,2);self.assertEqual(self.s.o.block_cycle,2)
    def test_override(self):
        self.start();self.s.tick(8,override_speed=800,override_torque=100,override_dwell_ms=2000,override_speed_ramp=.2,override_torque_ramp=.2)
        self.until(lambda:self.s.o.state==9);self.assertEqual(self.s.o.speed,800);self.s.tick(9);self.until(lambda:self.s.o.state==9);self.assertEqual(self.s.o.speed,500)
    def test_shutdown(self):
        self.start();self.s.stop();self.until(lambda:self.s.sd.stage==4)
        self.assertEqual(self.s.drive,0);self.assertEqual(self.s.speed,0);self.assertEqual(self.s.torque,0)
    def test_stale(self):
        self.s.inject="stale";self.s.tick(1);self.until(lambda:self.s.o.state==13)
        self.assertEqual(self.s.o.timeout,1);self.assertEqual(self.s.o.total_dwell_ms,0)
    def test_internal_independent(self):
        self.s.inject="ramp";self.s.tick(1);self.until(lambda:self.s.o.internal_over==1);self.assertEqual(self.s.o.state,8)
    def test_checkpoint(self):
        with tempfile.TemporaryDirectory() as d:
            self.s.folder=pathlib.Path(d);self.start();self.s.tick();v=self.s.o.dwell_ms;self.s.checkpoint();n=Sim(LIB,folder=d)
            try:
                n.recover();n.tick(4)
                for _ in range(200):
                    n.tick()
                    if n.o.state==9:break
                self.assertEqual(n.o.state,9);self.assertEqual(n.o.dwell_ms,v)
            finally:n.close()
    def test_power(self):
        self.start();r,p=self.s.measure();self.assertTrue(all(x["within"] for x in r));self.assertAlmostEqual(p[-1]["efficiency"],95*.98)
    def test_rld_import_convert(self):
        trace=rld.read_trace(b"Time,RPM,Nm,Gear\n10,0,0,1\n10.075,100,50,1\n10.125,150,-20,2\n10.200,0,0,2\n","trace.csv",dict(time="Time",speed="RPM",torque="Nm",gear="Gear"))
        d=rld.convert(trace,dict(mode="resampled",interval_ms=50,cycles=2,torque_scale=2))
        self.assertEqual(d["recorded_duration_ms"],200);self.assertEqual(d["gear_changes"],1)
        self.assertIn(125,[x["time_ms"] for x in d["preview"]])
        self.assertTrue(any(x["torque"]==-40 for x in d["steps"]))
        c=defaults();c["steps"]=d["steps"];c["config"]["cycles"]=2;n=Sim(LIB,c);n.close()
    def test_rld_invalid(self):
        with self.assertRaises(ValueError):rld.normalize([dict(time=0,speed=0,torque=0,gear=1),dict(time=0,speed=1,torque=1,gear=1)],{})
        with self.assertRaises(ValueError):rld.convert(rld.demo(),dict(max_gap_ms=50))
        with self.assertRaises(ValueError):rld.convert(rld.demo(),dict(interval_ms=75))
    def test_rld_execution(self):
        d=rld.convert(rld.demo(),dict(mode="recorded",cycles=1));c=defaults();c["steps"]=d["steps"];c["config"]["cycles"]=1;n=Sim(LIB,c)
        try:
            n.tick(1)
            for _ in range(3000):
                n.tick()
                if n.o.state==12:break
            self.assertEqual(n.o.state,12);self.assertEqual(n.gear,2);self.assertGreater(n.now,d["recorded_duration_ms"])
        finally:n.close()
    def test_generator(self):
        d=generate(dict(kind="matrix",points=3,gears=[1,2],cycles=2,block_cycles=3,dwell_s=2))
        self.assertEqual(len(d["steps"]),18);self.assertEqual(d["planned_dwell_ms"],216000)
        c=defaults();c["steps"]=d["steps"];c["config"]["cycles"]=d["cycles"];n=Sim(LIB,c);n.close()
    def test_gear_slip_and_wear(self):
        self.start();self.s.model.inject("gear_slip",.3);r,p=self.s.measure()
        self.assertEqual(r[0]["within"],0);self.assertAlmostEqual(r[0]["ratio"],6.5)
        self.s.model.inject("gear_wear",.4);r,p=self.s.measure()
        self.assertAlmostEqual(p[0]["efficiency"],76)
    def test_dynamic_pid(self):
        d=plant_defaults();d["mode"]="dynamic";p=Plant(d)
        for _ in range(500):p.step(1,500,50,1,1,True)
        self.assertAlmostEqual(p.speed_fb,500,delta=10);self.assertAlmostEqual(p.torque_fb,50,delta=5)
        p.inject("motor_trip",1)
        for _ in range(40):p.step(1,500,50,1,1,True)
        self.assertEqual(p.motor_nm,0);self.assertLess(p.speed,500)
    def test_dynamic_native_profile(self):
        d=defaults();d["plant"]["mode"]="dynamic";n=Sim(LIB,d)
        try:
            n.tick(1)
            for _ in range(600):
                n.tick()
                if n.o.state==9:break
            self.assertEqual(n.o.state,9)
        finally:n.close()
    def test_rejected_ui_command(self):
        with self.assertRaises(ValueError):self.s.action({"action":"pause"})
        self.start()
        with self.assertRaises(ValueError):self.s.action({"action":"jump","step":9999})
    def test_shutdown_repeated(self):
        self.start();self.s.stop();self.s.tick();stage=self.s.sd.stage
        self.s.stop();self.assertEqual(self.s.sd.stage,stage)
        self.until(lambda:self.s.sd.completed==1)
    def test_monitor_invalid(self):
        self.start();self.s.inject="feedback";self.s.tick()
        ratios,powers=self.s.measure()
        self.assertTrue(all(not x["valid"] for x in ratios+powers))
    def action_until(self,pred,n=2000):
        for _ in range(n):
            self.s.action({"action":"advance","ticks":1})
            if pred():return
        self.fail("state "+str(self.s.o.state)+" shutdown "+str(self.s.sd.stage))
    def test_restart_after_stop(self):
        for _ in range(5):
            self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
            self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
            self.assertEqual((self.s.speed,self.s.torque,self.s.drive),(0,0,0))
        self.s.action({"action":"fresh"});self.assertEqual(self.s.o.total_dwell_ms,0);self.assertEqual(self.s.sd.stage,0)
    def test_continue_after_stop(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9);self.s.tick();before=self.s.o.dwell_ms
        self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
        self.s.action({"action":"continue"});self.action_until(lambda:self.s.o.state==9);self.assertEqual(self.s.o.dwell_ms,before)
    def test_normal_completion_auto_shutdown(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.sd.completed==1)
        self.assertEqual(self.s.o.state,12);self.assertEqual(self.s.drive,0);self.assertEqual(self.s.o.total_dwell_ms,12000)
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
    def test_timeout_recovery(self):
        self.s.inject="stale";self.s.action({"action":"fresh"})
        self.action_until(lambda:self.s.sd.completed==1);self.assertEqual(self.s.o.state,13)
        self.s.inject="none";self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
    def test_shutdown_failure_retry(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
        self.s.inject="stuck_torque";self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.stage==5)
        with self.assertRaises(ValueError):self.s.action({"action":"fresh"})
        self.s.inject="none";self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
    def test_external_fault_clear_restart(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
        self.s.inject="fault";self.action_until(lambda:self.s.sd.stage==5)
        self.assertEqual(self.s.drive,0)
        with self.assertRaises(ValueError):self.s.action({"action":"fresh"})
        self.s.inject="none";self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
    def test_stop_before_ramp_and_during_shift(self):
        for state in (1,8,7):
            self.s.action({"action":"fresh"})
            if self.s.o.state!=state:self.action_until(lambda:self.s.o.state==state)
            self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
            self.assertEqual(self.s.drive,0)
    def test_dwell_feedback_loss(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
        before=self.s.o.dwell_ms;self.s.inject="feedback"
        for _ in range(10):self.s.tick()
        self.assertEqual(self.s.o.dwell_ms,before)
        self.s.inject="none";self.s.tick();self.assertEqual(self.s.o.dwell_ms,before)
        self.s.tick();self.assertGreater(self.s.o.dwell_ms,before)
    def test_motor_trip_dwell_timeout(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
        before=self.s.o.dwell_ms;self.s.model.inject("motor_trip",1)
        self.action_until(lambda:self.s.o.state==13)
        self.assertEqual(self.s.o.dwell_ms,before)
    def test_idle_fault_no_fake_continue(self):
        self.s.inject="fault";self.s.tick();self.assertEqual(self.s.o.state,0)
        self.s.inject="none"
        with self.assertRaises(ValueError):self.s.action({"action":"continue"})
    def test_final_statistics_retained(self):
        self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==12)
        self.assertGreater(self.s.o.monitor_samples,0)
    def test_checkpoint_does_not_freeze_dwell(self):
        self.start();before=self.s.o.dwell_ms
        self.s.action({"action":"checkpoint"})
        self.assertEqual(self.s.o.dwell_ms,before+50)
    def test_loop_matrix_oracle(self):
        import random
        rng=random.Random(20261130)
        for case in range(80):
            d=defaults();d["config"]["cycles"]=rng.randint(1,4);d["steps"]=[]
            expected=[];total=0
            for block in range(rng.randint(1,4)):
                repeat=rng.randint(1,4);group=[]
                for j in range(rng.randint(1,4)):
                    id=len(d["steps"])+1;dw=rng.choice([0,1,49,50,51,99,150])
                    row=dict(id=id,gear=rng.randint(1,3),block=block+1,repeats=repeat,speed=rng.choice([0,100,300]),torque=rng.choice([-10,0,10]),speed_ramp=0,torque_ramp=0,dwell_ms=dw)
                    d["steps"].append(row);group.append((id,dw))
                for bc in range(1,repeat+1):
                    expected.extend((id,bc) for id,_ in group);total+=sum(dw for _,dw in group)
            n=Sim(LIB,d)
            try:
                n.action({"action":"fresh"});actual=[];previous=None
                for _ in range(40000):
                    n.tick();o=n.o
                    if o.state==9:
                        key=(o.profile_cycle,o.step_id,o.block_cycle)
                        if key!=previous:actual.append(key);previous=key
                    if o.state in (12,13):break
                self.assertEqual(o.state,12,case)
                self.assertEqual(actual,[(cy,id,bc) for cy in range(1,d["config"]["cycles"]+1) for id,bc in expected],case)
                self.assertEqual(o.total_dwell_ms,total*d["config"]["cycles"],case)
            finally:n.close()
    def test_reversal_counts_both_phases(self):
        self.assertEqual(Sim.phase(100,-100,50),2)
        self.assertEqual(Sim.phase(100,-100,-50),1)
        self.assertEqual(Sim.phase(-100,100,-50),2)
        self.assertEqual(Sim.phase(-100,100,50),1)
        d=defaults();d["config"]["cycles"]=1
        d["steps"]=[dict(id=1,gear=1,repeats=1,speed=100,torque=50,speed_ramp=.5,torque_ramp=.5,dwell_ms=100),dict(id=2,gear=1,repeats=1,speed=-100,torque=-50,speed_ramp=1,torque_ramp=1,dwell_ms=100)]
        n=Sim(LIB,d)
        try:
            n.action({"action":"fresh"})
            for _ in range(1000):
                n.tick()
                if n.o.state==12:break
            self.assertEqual(n.o.state,12)
            self.assertEqual((n.o.speed_ramps,n.o.speed_deramps,n.o.torque_ramps,n.o.torque_deramps),(2,1,2,1))
        finally:n.close()
    def test_dynamic_repeated_complete_restart(self):
        d=defaults();d["plant"]["mode"]="dynamic";d["config"]["cycles"]=2
        n=Sim(LIB,d)
        try:
            for _ in range(3):
                n.action({"action":"fresh"})
                for _ in range(30000):
                    n.tick()
                    if n.sd.stage in (4,5):break
                self.assertEqual((n.o.state,n.sd.stage,n.drive),(12,4,0))
                self.assertEqual(n.o.total_dwell_ms,12000)
                self.assertLessEqual(abs(n.speed),5);self.assertLessEqual(abs(n.torque),5)
        finally:n.close()
    def test_fresh_discards_previous_run_backup(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.s.folder=pathlib.Path(tmp)
            self.s.action({"action":"fresh"});self.action_until(lambda:self.s.o.state==9)
            self.s.checkpoint();self.s.checkpoint()
            self.assertTrue((self.s.folder/"Tracker.bak").exists())
            self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
            self.s.action({"action":"fresh"})
            self.assertFalse((self.s.folder/"Tracker.bak").exists())
            self.assertEqual(self.s.read_tracker(self.s.folder/"Tracker.csv")["total_dwell_ms"],0)
    def test_corrupt_tracker_backup_and_recovery_display(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.s.folder=pathlib.Path(tmp);self.start()
            for _ in range(3):self.s.tick()
            self.s.checkpoint();self.s.checkpoint()
            primary=self.s.folder/"Tracker.csv";backup=self.s.folder/"Tracker.bak";data=backup.read_bytes()
            primary.write_text("corrupt")
            n=Sim(LIB,folder=tmp)
            try:
                n.recover()
                self.assertEqual(n.o.remaining_ms+n.o.dwell_ms,1000)
                self.assertEqual(n.o.state,11)
                n.checkpoint();self.assertEqual(backup.read_bytes(),data)
                self.assertEqual(n.read_tracker(primary)["dwell_ms"],n.o.dwell_ms)
            finally:n.close()
    def test_hundred_stop_restart_lifecycles(self):
        import random
        rng=random.Random(412)
        for run in range(100):
            self.s.action({"action":"fresh"})
            for _ in range(rng.randint(0,160)):
                self.s.tick()
                if self.s.sd.completed:break
            self.s.action({"action":"stop"});self.action_until(lambda:self.s.sd.completed==1)
            self.assertEqual((self.s.speed,self.s.torque,self.s.drive),(0,0,0),run)
    def test_validation(self):
        d=defaults();d["steps"]=[d["steps"][0]]*2
        with self.assertRaises(ValueError):Sim(LIB,d)
    def test_invalid_feedback(self):
        self.start();self.s.inject="feedback";self.s.tick();self.assertEqual(self.s.o.monitor_valid,0)
def endurance(n):
    d=defaults();d["config"]["cycles"]=1000000;s=Sim(LIB,d)
    try:
        s.tick(1);t=time.perf_counter()
        for _ in range(n):
            s.tick()
            if s.o.state==13:raise RuntimeError("executor error")
        print("ENDURANCE "+json.dumps(dict(ticks=n,virtual_ms=n*50,wall_seconds=time.perf_counter()-t,profile_cycle=s.o.profile_cycle,latency=s.status()["performance"])))
    finally:s.close()
if __name__=="__main__":
    a=argparse.ArgumentParser();a.add_argument("--library",required=True);a.add_argument("--endurance",type=int,default=0);a=a.parse_args();LIB=bind(a.library)
    if not unittest.TextTestRunner(verbosity=2).run(unittest.defaultTestLoader.loadTestsFromTestCase(Tests)).wasSuccessful():raise SystemExit(1)
    if a.endurance:endurance(a.endurance)
