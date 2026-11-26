import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionManager;
import java.io.FileWriter;

public class DumpDecomp extends GhidraScript {
    public void run() throws Exception {
        String out = System.getenv("DECOMP_OUT");
        if (out == null) out = "decomp.c";
        DecompInterface di = new DecompInterface();
        di.toggleCCode(true);
        di.toggleSyntaxTree(true);
        di.openProgram(currentProgram);
        StringBuilder sb = new StringBuilder();
        FunctionManager fm = currentProgram.getFunctionManager();
        int ok = 0, fail = 0;
        for (Function f : fm.getFunctions(true)) {
            sb.append("/* ==== ").append(f.getName()).append(" @ ").append(f.getEntryPoint().toString());
            sb.append(" size=").append(f.getBody().getNumAddresses()).append(" ==== */\n");
            DecompileResults r = di.decompileFunction(f, 90, monitor);
            if (r != null && r.decompileCompleted() && r.getDecompiledFunction() != null) {
                sb.append(r.getDecompiledFunction().getC()).append("\n\n");
                ok++;
            } else {
                sb.append("// DECOMP FAILED\n\n");
                fail++;
            }
            if (sb.length() > 4_000_000) { break; }
        }
        println("decompiled ok=" + ok + " fail=" + fail);
        FileWriter w = new FileWriter(out);
        w.write("// total functions: " + fm.getFunctionCount() + "\n\n");
        w.write(sb.toString());
        w.close();
    }
}
