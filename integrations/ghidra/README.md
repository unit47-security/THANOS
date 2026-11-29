# Ghidra Trace RMI integration

Implemented, bounded modeled-state export with a genuine Trace RMI client/server test.
Validated on **Ghidra 12.1.4 / JDK 21 / macOS ARM64**, using original v1/v2 fixtures.
The acceptance opens a real Ghidra PluginTool with Debugger services and Time window;
it checks actual active/view snapshots, memory knownness and native mapped register banks,
then closes the JVM and repeats navigation after reopening the saved project.

This imports supplied synthetic observations. It does not demonstrate native execution,
native rr import, arbitrary-program replay, CPU emulation or inferred causality.

## Components

- Rust `thanos-ghidra` validates/replays the source and produces a bounded display plan.
- `client.py` uses the **official ghidratrace package shipped with the selected Ghidra**.
- `java/ThanosOfflineTimeline.java` enables read-only historical navigation in an existing
  Debugger tool. The default live-target control mode can keep the view at the latest snap;
  use RO_TRACE for this offline importer.
- `java/ThanosTraceRmiServer.java` is an original standalone integration harness using real
  Ghidra services. Its local request files are acceptance control, not a public protocol.

## Usage with an existing Ghidra Debugger

Install the ghidratrace wheel and dependencies from your Ghidra distribution into a dedicated
Python virtual environment. The distribution's `Debugger-rmi-trace/pypkg/dist` contains them.
Do not mix a client from a different Ghidra release: master documentation may use another
wire version. In the Debugger Connections window accept a single connection on **127.0.0.1**
and note the assigned port. Then, from this repository:

```sh
cargo build --workspace --release --locked
python integrations/ghidra/client.py   --thanos target/release/thanos   --trace fixtures/scoped.trace   --connect 127.0.0.1:PORT   --output NEW_EXPORT_DIRECTORY   --register-map r0=RAX
```

Use the Python executable from that virtual environment. Every export directory must be new.
The client generates its plan through the validated Rust CLI before connecting. Its export
report confirms transport, not navigation; the independent observer acceptance proves
navigation. Run `ThanosOfflineTimeline.java` in the Debugger Script Manager, or select the
read-only Trace control mode, to browse historical snapshots. The helper also disables
closing the trace automatically on backend disconnect. Source instruction observations are
not disassembled/executed automatically.

For the plan alone, without Ghidra:

```sh
thanos ghidra plan fixtures/scoped.trace --output NEW_PLAN.json --register-map r0=RAX --json
```

The x86 language is explicitly a **display layout**. The r0->RAX mapping is user-supplied;
it does not assert that a synthetic r0 was physically an x86 register. Omit the map to keep
register observations as named string-valued objects. Memory spaces become independent RAM
overlays. Native register overlays are separated by process and thread. Removed known bytes
are marked UNKNOWN, even if Ghidra retains older underlying byte storage.

## Actual acceptance

```sh
python scripts/validate_ghidra_rmi.py   --ghidra-home /PATH/ghidra_12.1.4_PUBLIC   --java-home /PATH/JDK21   --thanos target/release/thanos   --trace fixtures/fixture.trace   --output NEW_VALIDATION_DIRECTORY
```

Repeat with `fixtures/scoped.trace`. The script starts an isolated Ghidra GUI/service instance
and project, uses a literal loopback ephemeral port, and then independently reopens the
project in a new JVM. Settings/cache/temp files are confined to the validation directory.
A display server is required; the GUI acceptance is not a mocked headless RMI server.
Do not run acceptance with Python -O. Unit endpoint checks need no external Ghidra:
`python -m unittest discover -s integrations/ghidra/tests -v`.

Limits: 1024 frames, 1,000,000 aggregate known byte observations, 16 MiB plan, 64-bit
little-endian sources, signed-64-bit event IDs. Register names must fit safe ASCII key paths;
only explicit listed x86-64 mappings are supported. Memory regions/permission visualization,
other architectures, native recording import and efficient large-trace export are unfinished.
Current byte-by-byte RMI writes are deliberately bounded; this is not the large-trace module.

[Results and limitations](../../docs/ACCEPTANCE-010-011.md),
[v1 observations](../../docs/validation/ghidra-rmi-v1.json),
[v2 observations](../../docs/validation/ghidra-rmi-v2.json).

Official references: [TraceRmiService](https://ghidra.re/ghidra_docs/api/ghidra/app/services/TraceRmiService.html),
[upstream client](https://github.com/NationalSecurityAgency/ghidra/blob/master/Ghidra/Debug/Debugger-rmi-trace/src/main/py/src/ghidratrace/client.py).
Ghidra/ghidratrace are external Apache-2.0 software, not redistributed here.
