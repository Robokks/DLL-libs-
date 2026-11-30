import argparse,pathlib,tempfile,unittest,time,json
from server import Sim,bind,defaults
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
