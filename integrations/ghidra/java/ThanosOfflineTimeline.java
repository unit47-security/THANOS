// MIT, UNIT-47. Run in Ghidra's Debugger tool after importing a THANOS trace.
// @category Debugger.THANOS
import ghidra.app.script.GhidraScript;
import ghidra.app.services.DebuggerControlService;
import ghidra.app.services.DebuggerTraceManagerService;
import ghidra.debug.api.control.ControlMode;
public class ThanosOfflineTimeline extends GhidraScript {
    @Override protected void run() throws Exception {
        var manager=state.getTool().getService(DebuggerTraceManagerService.class);
        var control=state.getTool().getService(DebuggerControlService.class);
        if(manager==null || control==null || manager.getCurrentTrace()==null) {
            throw new IllegalStateException("Open a THANOS trace in the Debugger tool first");
        }
        control.setCurrentMode(manager.getCurrentTrace(),ControlMode.RO_TRACE);
        manager.setAutoCloseOnTerminate(false);
        println("Read-only offline trace navigation enabled; no target execution requested.");
    }
}
