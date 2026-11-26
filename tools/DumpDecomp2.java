import ghidra.app.decompiler.DecompInterface;
import ghidra.app.decompiler.DecompileResults;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.listing.FunctionManager;
import java.io.FileWriter;

public class DumpDecomp2 extends GhidraScript {
    public void run() throws Exception {
        String out = System.getenv("DECOMP_OUT");
        DecompInterface di = new DecompInterface();
        di.toggleCCode(true);
        di.openProgram(currentProgram);
        StringBuilder sb = new StringBuilder();
        FunctionManager fm = currentProgram.getFunctionManager();
        int ok = 0;
        for (Function f : fm.getFunctions(true)) {
            DecompileResults r = di.decompileFunction(f, 120, monitor);
            if (r != null && r.decompileCompleted() && r.getDecompiledFunction() != null) {
                sb.append("/* ==== ").append(f.getName()).append(" @ ").append(f.getEntryPoint().toString());
                sb.append(" ==== */\n");
                sb.append(r.getDecompiledFunction().getC()).append("\n\n");
                ok++;
            }
        }
        println("decompiled ok=" + ok);
        FileWriter w = new FileWriter(out);
        w.write("// functions: " + fm.getFunctionCount() + " decompiled: " + ok + "\n\n");
        w.write(sb.toString());
        w.close();
    }
}
