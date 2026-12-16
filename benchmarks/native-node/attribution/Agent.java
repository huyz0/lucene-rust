package attribution;

import java.lang.instrument.*;
import java.security.ProtectionDomain;
import org.objectweb.asm.*;
import org.objectweb.asm.commons.AdviceAdapter;
import static org.objectweb.asm.Opcodes.*;

/** In-memory observation for disposable benchmark JVMs only. */
public final class Agent implements ClassFileTransformer {
    static final String M = "attribution/Meter";
    public static void premain(String arg, Instrumentation inst) {
        Meter.start();
        inst.addTransformer(new Agent());
    }
    static int phase(String c, String m) {
        if (c.startsWith("org/lucenerust/")) {
            if (c.contains("DirectSearch")) return 19;
            if (c.contains("DirectResponse")) return 17;
            if (c.endsWith("/PlainSearch") && m.equals("encodeQuery")) return 8;
            if (c.endsWith("/NativeStoredFieldsReader") && m.equals("binaryPair")) return 25;
            if (c.endsWith("/NativeStoredFieldsReader") && m.equals("deliverBinary")) return 26;
            if (c.endsWith("/NativeStoredFieldsReader") && m.equals("ownedBinary")) return 27;
            if (c.contains("NativeReaders")) return 7;
            if (c.contains("QueryEncoder") || c.contains("BoolRange")) return 8;
            if (c.contains("SortEncoder")) return m.equals("hits") ? 10 : 8;
            if (c.contains("NativeDocumentBatch") || c.contains("NativeStoredFieldsReader"))
                return m.equals("replay") || m.equals("visit") ? 13 : 11;
            if (c.contains("NativeHits") || c.contains("NativeSearcher")) return 9;
            if (c.contains("NativeSearch") || c.contains("NativeCall") || c.contains("NativeMemory")) return 20;
        }
        if (c.startsWith("org/opensearch/security/")) {
            if (c.contains("Dls") || c.contains("Fls") || c.contains("Mask") || c.contains("StoredField")) return 12;
            if (m.equals("apply") || m.equals("authenticate") || m.equals("authorize") ||
                m.equals("evaluate") || m.equals("handleRequest") || m.equals("messageReceived") ||
                m.equals("sendRequest") || m.equals("checkPrivileges")) return 3;
        }
        if (c.endsWith("/SslHandler") && (m.startsWith("wrap") || m.startsWith("unwrap") || m.equals("decode"))) return 16;
        if (c.contains("RestSearchAction") || c.endsWith("/SearchSourceBuilder") && m.contains("XContent")) return 2;
        if (c.endsWith("/RestController") && m.contains("ispatch")) return 1;
        if (c.contains("RestToXContentListener") || c.endsWith("/SearchResponse") && m.contains("XContent")
            || c.endsWith("/SearchHit") && m.contains("XContent")) return 17;
        if (m.equals("sendResponse") || m.equals("sendChunk")) return 18;
        if (c.contains("SearchPhaseController") || c.contains("QueryPhaseResultConsumer")) return 6;
        if (c.contains("/SearchTransportService") || c.contains("TransportService") && m.contains("send")) return 5;
        if (c.contains("SearchAsyncAction") || c.contains("TransportSearchAction") ||
            c.contains("/action/search/FetchSearchPhase")) return 4;
        if (c.endsWith("/SearchService") && m.contains("Fetch")) return 11;
        if (c.contains("/search/fetch/") && (m.equals("execute") || m.equals("process") || m.contains("Hit"))) return 11;
        if (c.contains("/SearchHit") && !m.equals("writeTo")) return 13;
        if (c.endsWith("/SearchService") && m.contains("Query") ||
            c.contains("/search/query/QueryPhase") || c.endsWith("/IndexSearcher") && m.equals("search")) return 9;
        if (c.contains("QueryBuilder") && m.contains("Query")) return 8;
        if (m.equals("writeTo") || m.equals("readFrom") || c.contains("OutboundMessage")
            || c.endsWith("InboundMessage")) return 14;
        if (c.startsWith("org/opensearch/transport/") || c.contains("Netty4") ||
            c.startsWith("io/netty/") && (m.equals("channelRead") || m.equals("doWrite") || m.equals("flush"))) return 15;
        return 0;
    }

    @Override public byte[] transform(ClassLoader loader, String c, Class<?> redef,
            ProtectionDomain domain, byte[] input) {
        if (c == null || !(c.startsWith("org/opensearch/") || c.startsWith("org/lucenerust/") ||
            c.startsWith("org/apache/lucene/") || c.startsWith("io/netty/") || c.startsWith("tools/jackson/"))) return null;
        try {
            ClassReader cr = new ClassReader(input);
            ClassWriter cw = new ClassWriter(cr, ClassWriter.COMPUTE_MAXS);
            cr.accept(new ClassVisitor(ASM9, cw) {
                @Override public MethodVisitor visitMethod(int access, String name, String desc, String sig, String[] ex) {
                    var mv = super.visitMethod(access, name, desc, sig, ex);
                    if ((access & (ACC_NATIVE | ACC_ABSTRACT)) != 0 || name.startsWith("<")) return mv;
                    int kind = phase(c, name);
                    return new AdviceAdapter(ASM9, mv, access, name, desc) {
                        final Label begin = new Label();
                        @Override protected void onMethodEnter() {
                            if (name.equals("run") && (c.endsWith("/AbstractRunnable") ||
                                    c.endsWith("ThreadContext$ContextPreservingRunnable"))) {
                                mv.visitVarInsn(ALOAD, 0);
                                mv.visitMethodInsn(INVOKESTATIC, M, "starting", "(Ljava/lang/Object;)V", false);
                            }
                            if (kind == 0) return;
                            mv.visitLdcInsn(kind);
                            mv.visitMethodInsn(INVOKESTATIC, M, "enter", "(I)V", false);
                            mv.visitLabel(begin);
                        }
                        void leave() { mv.visitMethodInsn(INVOKESTATIC, M, "leave", "()V", false); }
                        @Override protected void onMethodExit(int op) {
                            if (kind != 0 && op != ATHROW) leave();
                        }
                        @Override public void visitMaxs(int stack, int locals) {
                            if (kind != 0) {
                                Label end = new Label();
                                mv.visitLabel(end);
                                mv.visitTryCatchBlock(begin, end, end, null);
                                mv.visitFrame(F_NEW, 0, new Object[0], 1, new Object[]{"java/lang/Throwable"});
                                leave();
                                mv.visitInsn(ATHROW);
                            }
                            super.visitMaxs(stack, locals);
                        }
                        @Override public void visitMethodInsn(int op, String owner, String method, String d, boolean itf) {
                            if (c.endsWith("/OpenSearchThreadPoolExecutor") && method.equals("execute")
                                    && owner.equals("java/util/concurrent/ThreadPoolExecutor")) {
                                mv.visitInsn(DUP);
                                mv.visitMethodInsn(INVOKESTATIC, M, "submitted", "(Ljava/lang/Object;)V", false);
                            }
                            if (owner.equals("java/lang/System") && method.equals("arraycopy")) {
                                super.visitMethodInsn(INVOKESTATIC, M, method, d, false);
                                return;
                            }
                            if (owner.equals("java/lang/foreign/MemorySegment") && method.equals("copy")) {
                                if (d.contains("Ljava/lang/Object;")) {
                                    super.visitMethodInsn(INVOKESTATIC, M, "copy", d, false);
                                    return;
                                }
                                if (!d.contains("ValueLayout")) {
                                    mv.visitInsn(DUP2);
                                    mv.visitLdcInsn(1);
                                    mv.visitMethodInsn(INVOKESTATIC, M, "segment", "(JI)V", false);
                                }
                            }
                            boolean down = kind != 0 && owner.equals("java/lang/invoke/MethodHandle")
                                && c.startsWith("org/lucenerust/") && method.equals("invokeExact");
                            if (down) {
                                mv.visitLdcInsn(21);
                                mv.visitMethodInsn(INVOKESTATIC, M, "enter", "(I)V", false);
                            }
                            super.visitMethodInsn(op, owner, method, d, itf);
                            if (down) mv.visitMethodInsn(INVOKESTATIC, M, "pop", "()V", false);
                        }
                    };
                }
            }, ClassReader.EXPAND_FRAMES);
            return cw.toByteArray();
        } catch (Throwable error) {
            System.err.println("Attribution instrumentation failed " + c + " " + error);
            return null;
        }
    }
}
