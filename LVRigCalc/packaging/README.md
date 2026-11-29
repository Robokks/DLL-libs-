# NI Linux RT packages (.ipk)

`build_ipk.py` packages the Linux library for `opkg` on NI Linux RT. CI builds one package
per RT architecture and attaches it to the release:

| Package | Controllers |
|---|---|
| `lvrigcalc_<version>_core2-64.ipk` | x64: cRIO-903x/904x/905x, PXI RT, IC |
| `lvrigcalc_<version>_cortexa9-vfpv3.ipk` | ARMv7: cRIO-906x, sbRIO, myRIO |

Contents: `/usr/local/lib/liblvrigcalc.so`; `postinst` / `postrm` run `ldconfig`.
Install on the controller: `opkg install lvrigcalc_<version>_<arch>.ipk`. Details: LabVIEW
guide section 12.

Build locally (from `LVRigCalc/`):

```
python packaging/build_ipk.py --library target/x86_64-unknown-linux-gnu/release/liblvrigcalc.so --arch x64 --out dist
```

The build is reproducible (fixed timestamps and owners). CI checks the layout with
`ar` and `dpkg-deb`. Not yet installed with opkg on a real controller: the first install
is the final check.
