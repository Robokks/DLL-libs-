# CLFN Injector

Replaces every call of a placeholder (stub) subVI on a VI's block diagram with a
configured **Call Library Function node** (CLFN), keeps every wire and saves the VI.
It exists because AIXML cannot create or configure a CLFN: wrapper VIs are generated
with typed stub subVIs (`labview\Private\CLFN Stubs\`), then this tool swaps each stub
for the real node using VI Scripting. It is a development tool; it does not ship.

LabVIEW 2026 (64-bit). Built from the AIXML sources in `aixml\`.

## How to run

Open `Replace Stub With CLFN.vi` and fill in:

| input | example |
|---|---|
| target VI | `...\labview\Public\RGS Get Version.vi` |
| stub VI name | `RGS_GetVersion.vi` (matched case-insensitively) |
| function spec (JSON) | the text of `specs\RGS_GetVersion.json` |
| save target? (T) | TRUE: save the target after a clean replacement |

Run it. `calls replaced` gives the number of stub calls found, `report` gives one line per
stub terminal, and `error out` reports any error. On error the target is **not** saved; the
changes stay only in memory and are thrown away when the reference closes.

Before you run it, close the target VI's front panel (and any VI that calls the target), so the
tool edits the copy on disk. The stub VI file itself is not changed.

To check the result, run `Read CLFN Settings.vi` on the target. It returns Function Name,
Library Path, Calling Convention, Any Thread? and ParamInfo for every CLFN on the diagram.
Library Path shows the file LabVIEW actually loaded, e.g. `...\lvrgs.dll`. The VI file still
stores the bare name `lvrgs.*`.

An agent can drive it with `lvai_run_vi_and_read_values`. Pass the three inputs as strings
and give the spec file's text as `function spec (JSON)`.

## Stub naming rule (what gets wired to what)

| stub terminal | CLFN terminal |
|---|---|
| input labelled `X` | input of parameter `X` |
| output labelled `X out` | output of parameter `X` |
| output labelled `return type` | return value |

Unassigned connector-pane slots are skipped. If an **unwired** stub terminal has no matching
parameter, it is only reported. If a **wired** one has none, the tool stops with error 5003.
Two names are reserved because a CLFN also has path and error terminals: do not name a
parameter `path` or `error`. Parameter names must also not end in ` out`.

## Spec format (JSON)

**Every key must be present.** LabVIEW's Unflatten From JSON answers error -375006 for a
missing key. For a parameter that does not use a minimum size, write `"minimum size": ""`.

```json
{
  "library": "lvrgs.*",
  "function": "RGS_GetErrorText",
  "calling convention": "C",
  "any thread": true,
  "parameters": [
    { "name": "return type", "type": "I32",  "minimum size": "" },
    { "name": "code",        "type": "I32",  "minimum size": "" },
    { "name": "buffer",      "type": "CStr", "minimum size": "512" },
    { "name": "size",        "type": "U32",  "minimum size": "" }
  ]
}
```

| key | meaning |
|---|---|
| library | Library Path. Use the bare name `lvrgs.*` (project rule): "Specify path on diagram" stays OFF, and LabVIEW resolves `.dll` on Windows and `.so` on Linux RT |
| function | exported C function name |
| calling convention | `C` (cdecl, project rule) or `stdcall` |
| any thread | `true` = Run in any thread (reentrant, project rule); `false` = UI thread |
| parameters | the return value **first**, then the C arguments in order |

The `name` of a parameter is the label of the stub's input terminal (the return value is `return type`).

| type token | CLFN setting |
|---|---|
| `I8 I16 I32 I64 U8 U16 U32 U64 SGL DBL` | Numeric, by value |
| `U32*` (any numeric + `*`) | Numeric, Pointer to Value |
| `DBL[]` (any numeric + `[]`) | Array, 1 dimension, Array Data Pointer |
| `DBL[][]` | Array, 2 dimensions, Array Data Pointer |
| `CStr` | String, C String Pointer (set `minimum size`, e.g. `512`) |
| `void` | no value (return value only) |

`minimum size` is copied into the CLFN's Minimum Size. Use it for strings, and for arrays
filled by the DLL (e.g. `"3200"`, or the name of the parameter that holds the size).
Error checking stays at LabVIEW's default.

Function examples:

* `RGS_Init(void)` / `RGS_Close(void)`: `parameters` = only the `return type` entry.
* `RGS_GetTrace(double *buffer, uint32_t rows, uint32_t *count)`:
  `buffer` `DBL[]` (minimum size as needed), `rows` `U32`, `count` `U32*`.

Ready-made specs for the current stubs are in `specs\`.

Errors: 5001 invalid spec (the source lists every problem), 5002 the target has no call of
the stub, 5003 a wired stub terminal has no matching parameter.

## Where LabVIEW finds `lvrgs.*` (measured, LabVIEW 2026 64-bit, Windows)

* DLL **beside the VI** that holds the CLFN: works.
* VI in `<dir>\Public\`, DLL only in `<dir>\`, VI opened on its own: **broken** ("Library
  not found or failed to load"). This happened even while lvrgs.dll was already loaded
  in the process from another folder.
* The same VI loaded as a subVI of a top-level VI that sits in `<dir>\` (next to the DLL):
  **works**, and the process loaded `<dir>\lvrgs.dll`. LabVIEW searches the folder of the
  top-level VI it is loading.
* Library name `..\lvrgs.*` (a relative path): **broken**.
* PATH: not tested, because LabVIEW's PATH cannot be changed without restarting it.

So in the editor, keep `lvrgs.dll` next to the VIs that are opened as the top level, or next
to the CLFN VI itself. On Linux RT, install `lvrgs.so` in the system library path.

## Files

| VI | role |
|---|---|
| `Replace Stub With CLFN.vi` | top level: spec, open, find, replace each call, save, close |
| `CLFN Spec From JSON.vi` | JSON spec to library path, function name, convention, thread, ParamInfo (error 5001) |
| `CLFN Parse Parameter.vi` | one spec parameter (type token) to one ParamInfo element |
| `CLFN Find Stub Calls.vi` | every call of the stub on the diagram, structures included (NI TRef Traverse) |
| `CLFN Replace One Node.vi` | one stub: create CLFN, move wires, delete stub, clean wires |
| `CLFN Create Node.vi` | New VI Object (style 2062, Call Library Function Node) in the stub's diagram, then writes the properties |
| `CLFN Terminal Key.vi` | match key `parameter <` / `parameter >` for a stub or CLFN terminal |
| `CLFN Move Wire.vi` | moves one stub terminal's wire onto the CLFN terminal |
| `CLFN Check Unmatched Terminal.vi` | reports an unmatched terminal; error 5003 when it is wired |
| `CLFN Remove Loose Ends.vi` | RemoveLooseEnds on the input wires after the stub is gone |
| `Read CLFN Settings.vi` | reads back every CLFN's configuration |

The properties are the ones NI's Import Shared Library wizard writes
(`resource\importtools\sharedlib\...\Call Library Node\`): `{LV.CallLibrary}` Function Name,
Calling Convention (U32, 0 = C), Any Thread? (Boolean), ParamInfo, Library Path.
