import java.io.IOException;
import java.io.OutputStream;
import java.nio.ByteBuffer;
import java.nio.channels.SocketChannel;

/** A reusable direct send buffer with the same framing as transport.rs. */
final class NetworkFrame extends OutputStream {
    static final int HEADER = Wire.HEAD.length + Wire.CHUNKED.length;
    static final int PREFIX = HEADER + 7;
    static final byte[] LAST = Wire.ascii("\r\n0\r\n\r\n");
    static final byte[] HEX = Wire.ascii("0123456789abcdef");
    final String mode;
    final ByteBuffer bytes;
    final ByteBuffer[] parts;
    final ByteBuffer trailer;
    SocketChannel channel;
    boolean meter;
    long writeNs;
    boolean first;
    int target;

    NetworkFrame(String mode) {
        this.mode = mode;
        int max = mode.equals("adaptive") || mode.equals("large") ? 131072 : 32768;
        boolean gather = mode.equals("vectored");
        bytes = ByteBuffer.allocateDirect(PREFIX + max + (gather ? 0 : LAST.length));
        trailer = gather ? ByteBuffer.allocateDirect(LAST.length).put(LAST) : null;
        parts = gather ? new ByteBuffer[]{bytes.duplicate(), bytes.duplicate(), trailer} : null;
    }

    int capacity() { return bytes.capacity() + (trailer == null ? 0 : trailer.capacity()); }

    void begin() {
        first = true;
        target = switch (mode) {
            case "adaptive", "adaptive32" -> 8192;
            case "large" -> 131072;
            default -> 32768;
        };
        bytes.clear().put(Wire.HEAD).put(Wire.CHUNKED);
        bytes.position(PREFIX - 2).put(Wire.CRLF);
    }

    public void write(int b) throws IOException {
        if (bytes.position() == PREFIX + target) emit(false);
        bytes.put((byte)b);
    }

    public void write(byte[] src, int off, int len) throws IOException {
        while (len > 0) {
            if (bytes.position() == PREFIX + target) emit(false);
            int n = Math.min(len, PREFIX + target - bytes.position());
            bytes.put(src, off, n);
            off += n;
            len -= n;
        }
    }

    private void emit(boolean last) throws IOException {
        int start = first ? 0 : HEADER;
        int end = bytes.position();
        int n = end - PREFIX;
        for (int i = PREFIX - 3; i >= HEADER; --i) {
            bytes.put(i, HEX[n & 15]);
            n >>>= 4;
        }
        if (parts != null) {
            parts[0].clear().position(start).limit(PREFIX);
            parts[1].clear().position(PREFIX).limit(end);
            trailer.clear().limit(last ? LAST.length : 2);
            if (channel == null) Wire.sink = parts;
            else while (trailer.hasRemaining()) {
                if (channel.write(parts) == 0) throw new IOException("no gather progress");
            }
        } else {
            bytes.put(last ? LAST : Wire.CRLF).flip().position(start);
            if (channel == null) Wire.sink = bytes;
            else while (bytes.hasRemaining()) {
                long writeStart = meter ? System.nanoTime() : 0;
                int written = channel.write(bytes);
                if (meter) writeNs += System.nanoTime() - writeStart;
                if (written == 0) throw new IOException("no write progress");
            }
        }
        bytes.clear().position(PREFIX);
        first = false;
        if (mode.equals("adaptive") || mode.equals("adaptive32")) {
            target = Math.min(bytes.capacity() - PREFIX - LAST.length, target * 2);
        }
    }

    void finish() throws IOException {
        // Every search response contains the JSON envelope, including empty pages.
        if (bytes.position() == PREFIX) throw new IOException("empty JSON response");
        emit(true);
    }
}
