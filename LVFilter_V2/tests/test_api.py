import ctypes as C, math, os, sys, unittest, random, concurrent.futures
P=C.POINTER(C.c_double)
lib=C.CDLL(os.path.abspath(sys.argv.pop(1)))
f=lib.LVF_AutoFilter
f.argtypes=[C.c_uint32,C.c_int32,C.c_int32,P,C.c_int32,P,C.c_int32,P,C.c_int32];f.restype=C.c_int32
A=lambda xs:(C.c_double*len(xs))(*xs)
def call(i,mode=3,x=(),cfg=(),reset=0):
    a=A(x);b=A(cfg);o=A([-777.]*len(x));r=f(i,mode,reset,a,len(a),b,len(b),o,len(o));return r,list(o)
def config(t,fs=100,f1=5,f2=20,w=4,alpha=.2):return [t,fs,f1,f2,w,alpha]
def release(i):return call(i,2)[0]
class Tests(unittest.TestCase):
    def tearDown(self):
        for i in range(1,65):release(i)
    def test_all_filters(self):
        cfg=sum([config(t) for t in range(9)],[]); rng=random.Random(22);hist=[];ema=0
        for k in range(400):
            v=rng.uniform(-10,10);hist.append(v);r,y=call(1,x=[v]*9,cfg=cfg);self.assertEqual(r,0)
            ema=v if k==0 else ema+.2*(v-ema)
            for a,b in [(y[0],v),(y[4],sum(hist[-4:])/len(hist[-4:])),(y[5],sum(hist)/len(hist)),(y[6],ema),(y[8],math.sqrt(sum(z*z for z in hist[-4:])/len(hist[-4:])))]: self.assertAlmostEqual(a,b,places=10)
            self.assertTrue(all(math.isfinite(z) for z in y))
    def test_iir_reference(self):
        for t in (1,2,3,7):
            k=math.tan(math.pi*.05);k2=math.tan(math.pi*.2)
            if t in (1,2):
                d=1+math.sqrt(2)*k+k*k;a1=2*(k*k-1)/d;a2=(1-math.sqrt(2)*k+k*k)/d;b0=(k*k if t==1 else 1)/d;b1=(2 if t==1 else -2)*b0;b2=b0
            else:
                bw=k2-k;p=k*k2;d=1+bw+p;a1=2*(p-1)/d;a2=(1-bw+p)/d;b0=(bw if t==3 else 1+p)/d;b1=0 if t==3 else a1;b2=-b0 if t==3 else b0
            x1=x2=y1=y2=0.
            for j in range(1000):
                v=math.sin(j*.13)+.4*math.sin(j*1.6);expected=b0*v+b1*x1+b2*x2-a1*y1-a2*y2;r,y=call(1,x=[v],cfg=config(t),reset=int(j==0));self.assertEqual(r,0);self.assertAlmostEqual(y[0],expected,places=10);x2,x1=x1,v;y2,y1=y1,expected
    def test_rt_modes(self):
        self.assertEqual(call(1,1,[1])[0],-9);self.assertEqual(call(1,0,cfg=config(4))[0],0);self.assertEqual(call(1,1,[2]),(0,[2.]));self.assertEqual(call(1,1,[4]),(0,[3.]));self.assertEqual(call(1,1,[10],reset=1),(0,[10.]));self.assertEqual(release(1),0);self.assertEqual(release(1),0);self.assertEqual(call(1,1,[1])[0],-9)
    def test_isolation(self):
        cfg=config(4)+config(5);self.assertEqual(call(1,x=[2,100],cfg=cfg),(0,[2,100]));self.assertEqual(call(2,x=[20,1000],cfg=cfg),(0,[20,1000]));self.assertEqual(call(1,x=[4,300],cfg=cfg),(0,[3,200]));self.assertEqual(call(2,x=[40,3000],cfg=cfg),(0,[30,2000]))
    def test_transaction(self):
        cfg=config(4);call(1,x=[2],cfg=cfg);self.assertEqual(call(1,x=[4],cfg=config(1,f1=60)),(-4,[-777.]));self.assertEqual(call(1,x=[4],cfg=cfg),(0,[3.]));self.assertEqual(call(1,x=[100,200],cfg=config(0)*2),(0,[100,200]));self.assertEqual(call(1,x=[9],cfg=config(5)),(0,[9.]))
    def test_bad_inputs(self):
        for v in [math.nan,math.inf,1e151]:self.assertEqual(call(1,x=[v],cfg=config(0)),(-6,[-777.]))
        self.assertEqual(call(0,x=[1],cfg=config(0))[0],-1);self.assertEqual(call(1,x=[1],cfg=[0])[0],-2);self.assertEqual(call(1,x=[1],cfg=config(4,w=1.5))[0],-4)
        a=A([1]);b=A(config(0));self.assertEqual(f(1,3,0,a,1,b,6,a,1),-1);self.assertEqual(f(1,3,0,None,1,b,6,a,1),-1);self.assertEqual(f(1,3,0,a,1,b,6,a,0),-2)
    def test_memory_limit(self):
        self.assertEqual(call(1,0,cfg=config(4,w=1_000_000)*10)[0],-7)
        self.assertEqual(call(1,0,cfg=config(4,w=1000))[0],0);self.assertEqual(release(1),0)
    def test_parallel(self):
        def worker(i):
            cfg=config(4);self.assertEqual(call(i,0,cfg=cfg)[0],0)
            for j in range(2000):self.assertEqual(call(i,1,[i]),(0,[float(i)]))
            self.assertEqual(release(i),0)
        with concurrent.futures.ThreadPoolExecutor(8) as ex:list(ex.map(worker,range(1,9)))
    def test_same_id_contention(self):
        n=1024;self.assertEqual(call(1,0,cfg=config(0)*n)[0],0)
        a=A([2]*n)
        def worker(_):
            b=A([0]*n);counts=[0,0]
            for j in range(2000):
                r=f(1,1,0,a,n,None,0,b,n);self.assertIn(r,(0,-8));counts[r==-8]+=1
                if r==0:self.assertEqual(b[n-1],2.)
            return counts
        with concurrent.futures.ThreadPoolExecutor(8) as ex:counts=list(ex.map(worker,range(8)))
        print('Same-ID calls success/busy:',[sum(x[i] for x in counts) for i in (0,1)])
    def test_scipy_optional(self):
        try: from scipy.signal import butter,lfilter,lfilter_zi
        except ImportError:self.skipTest('SciPy optional')
        for t in (1,2):
            b,a=butter(2,5,fs=100,btype='low' if t==1 else 'high');x=[2+math.sin(i*.3) for i in range(500)];ref,_=lfilter(b,a,x,zi=lfilter_zi(b,a)*x[0]);y=[call(1,x=[v],cfg=config(t),reset=int(i==0))[1][0] for i,v in enumerate(x)];self.assertLess(max(abs(p-q) for p,q in zip(ref,y)),1e-10)
if __name__=='__main__':unittest.main(verbosity=2)
