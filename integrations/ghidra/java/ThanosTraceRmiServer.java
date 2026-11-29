// Original THANOS integration harness, MIT. Uses real Ghidra services and trace databases.
import java.io.*;
import java.net.*;
import java.nio.*;
import java.nio.file.*;
import java.util.*;
import javax.swing.SwingUtilities;
import com.google.gson.*;
import ghidra.*;
import ghidra.framework.*;
import ghidra.framework.main.AppInfo;
import ghidra.framework.model.*;
import ghidra.framework.project.DefaultProjectManager;
import ghidra.framework.plugintool.PluginTool;
import ghidra.app.services.*;
import ghidra.debug.api.tracermi.*;
import ghidra.debug.api.control.ControlMode;
import ghidra.trace.model.Trace;
import ghidra.trace.model.memory.*;
import ghidra.program.model.address.*;
import ghidra.util.task.TaskMonitor;

public class ThanosTraceRmiServer {
    static class PM extends DefaultProjectManager { public PM() { super(); } }
    static class Tool extends PluginTool { Tool(Project p) {super(p,"THANOS Trace RMI validation",true,true,false);} public void cleanup(){dispose();} }
    static Tool tool;
    static Project project;
    static DebuggerTraceManagerService manager;
    static TraceRmiService rmi;
    static final Gson JSON=new GsonBuilder().serializeNulls().setPrettyPrinting().create();
    static void write(Path path,Object value) throws Exception {Path pending=path.resolveSibling(path.getFileName()+".pending");Files.writeString(pending,JSON.toJson(value));Files.move(pending,path,StandardCopyOption.ATOMIC_MOVE);}
    public static void main(String[] args) throws Exception {
        Path work=Path.of(args[1]);
        boolean reopen=args.length>2 && args[2].equals("reopen");
        Path requests=work.resolve(reopen?"requests-reopen":"requests"),responses=work.resolve(reopen?"responses-reopen":"responses");
        GhidraApplicationConfiguration config=new GhidraApplicationConfiguration();config.setShowSplashScreen(false);
        Application.initializeApplication(new GhidraApplicationLayout(new File(args[0])),config);
        PM pm=new PM();
        project=reopen?pm.openProject(new ProjectLocator(work.toString(),"THANOS_RMI"),false,false):pm.createProject(new ProjectLocator(work.toString(),"THANOS_RMI"),null,false);
        AppInfo.setActiveProject(project);
        SwingUtilities.invokeAndWait(()->{
            try {
                tool=new Tool(project);
                tool.addPlugin("ghidra.app.plugin.core.debug.service.tracemgr.DebuggerTraceManagerServicePlugin");
                tool.addPlugin("ghidra.app.plugin.core.debug.service.control.DebuggerControlServicePlugin");
                tool.addPlugin("ghidra.app.plugin.core.debug.service.tracermi.TraceRmiPlugin");
                tool.addPlugin("ghidra.app.plugin.core.debug.gui.time.DebuggerTimePlugin");
                manager=tool.getService(DebuggerTraceManagerService.class);
                rmi=tool.getService(TraceRmiService.class);
                tool.setVisible(true);
            } catch(Exception e) {throw new RuntimeException(e);}
        });
        TraceRmiConnection connection=null;
        if(reopen) {
            for(DomainFile file:project.getProjectData().getRootFolder().getFolder("New Traces").getFiles()) {
                manager.openTrace(file,-1);
            }
            write(work.resolve("ready-reopen.json"),Map.of("reopened_from_project",true,"pid",ProcessHandle.current().pid()));
        } else {
            TraceRmiAcceptor acceptor=rmi.acceptOne(new InetSocketAddress("127.0.0.1",0));
            int port=((InetSocketAddress)acceptor.getAddress()).getPort();
            write(work.resolve("ready.json"),Map.of("port",port,"ghidra_version",Application.getApplicationVersion(),"pid",ProcessHandle.current().pid()));
            connection=acceptor.accept();
        }
        long deadline=System.currentTimeMillis()+180000;
        while(System.currentTimeMillis()<deadline) {
            for(File f:Objects.requireNonNull(requests.toFile().listFiles())) {
                if(!f.getName().endsWith(".json"))continue;
                Path response=responses.resolve(f.getName());
                if(Files.exists(response))continue;
                try {
                    JsonObject request=JsonParser.parseString(Files.readString(f.toPath())).getAsJsonObject();
                    if(request.get("action").getAsString().equals("shutdown")) {
                        write(response,Map.of("closed",true));
                        if(connection!=null)connection.close();
                        SwingUtilities.invokeAndWait(()->tool.cleanup());project.close();System.exit(0);
                    }
                    String name=request.get("trace_name").getAsString();
                    Trace trace=manager.getOpenTraces().stream().filter(t->t.getName().equals(name)).findFirst().orElseThrow();
                    long snap=request.get("snap").getAsLong();
                    SwingUtilities.invokeAndWait(()->{tool.getService(DebuggerControlService.class).setCurrentMode(trace,ControlMode.RO_TRACE);manager.activateTrace(trace);manager.activateSnap(snap);});
                    SwingUtilities.invokeAndWait(()->{});
                    Map<String,Object> result=new LinkedHashMap<>();
                    result.put("active_snap",manager.getCurrentSnap());result.put("view_snap",manager.getCurrentView().getSnap());
                    List<Map<String,Object>> memory=new ArrayList<>();
                    for(JsonElement element:request.getAsJsonArray("memory")) {
                        JsonObject q=element.getAsJsonObject();String space=q.get("space").getAsString();
                        Address address=trace.getBaseAddressFactory().getAddressSpace(space).getAddress(Long.parseUnsignedLong(q.get("address").getAsString()));
                        TraceMemoryState state=trace.getMemoryManager().getState(snap,address);
                        ByteBuffer bytes=ByteBuffer.allocate(1);trace.getMemoryManager().getBytes(snap,address,bytes);
                        Map<String,Object> value=new LinkedHashMap<>();value.put("space",space);value.put("address",q.get("address").getAsString());value.put("state",state.toString());
                        value.put("value",state==TraceMemoryState.KNOWN?(bytes.array()[0]&255):null);memory.add(value);
                    }
                    result.put("memory",memory);
                    List<Map<String,Object>> registers=new ArrayList<>();
                    for(JsonElement element:request.getAsJsonArray("registers")) {
                        JsonObject q=element.getAsJsonObject();String space=q.get("space").getAsString(),nameReg=q.get("name").getAsString();
                        var addressSpace=trace.getBaseAddressFactory().getAddressSpace(space);
                        var ms=trace.getMemoryManager().getMemorySpace(addressSpace,false);
                        var value=ms.getValue(snap,trace.getBaseLanguage().getRegister(nameReg));
                        registers.add(Map.of("space",space,"name",nameReg,"value_hex",value.getUnsignedValue().toString(16)));
                    }
                    result.put("registers",registers);result.put("trace_saved",!trace.isChanged());
                    write(response,result);
                } catch(Throwable e) {write(response,Map.of("error",e.toString()));}
            }
            Thread.sleep(40);
        }
        throw new RuntimeException("observer timeout");
    }
}
