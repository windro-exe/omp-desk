package sh.omp.desk;

import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.math.BigInteger;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.URI;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Base64;
import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

/** The sealed connection of src/link.ts without a page, so it can go on while the app is away. Nothing here needs Android. */
class Wire implements AutoCloseable {
	private static final SecureRandom CHANCE = new SecureRandom();
	private static final int MOST = 8 << 20;
	/** The computer speaks up every 90 seconds; after two misses it is gone. */
	private static final int QUIET = 200_000;
	private final Socket socket;
	private final DataInputStream in;
	private final OutputStream out;
	private final byte[] key;
	private long sent, received;

	/** @param who the name this phone was given its key under */
	Wire(String url, String pairing, String who, String agent) throws IOException {
		URI to = URI.create(url);
		boolean safe = "wss".equals(to.getScheme());
		int port = to.getPort() > 0 ? to.getPort() : safe ? 443 : 80;
		Socket s = new Socket();
		try {
			s.connect(new InetSocketAddress(to.getHost(), port), 15000);
			if (safe) {
				SSLSocket t = (SSLSocket) ((SSLSocketFactory) SSLSocketFactory.getDefault()).createSocket(s, to.getHost(), port, true);
				// Java does not compare the name on the certificate unless told to.
				SSLParameters p = t.getSSLParameters();
				p.setEndpointIdentificationAlgorithm("HTTPS");
				t.setSSLParameters(p);
				s = t;
			}
			s.setSoTimeout(20000);
			in = new DataInputStream(new java.io.BufferedInputStream(s.getInputStream()));
			out = s.getOutputStream();
			String head = "GET " + to.getRawPath() + " HTTP/1.1\r\nHost: " + to.getRawAuthority() + "\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: "
				+ Base64.getEncoder().encodeToString(random(16)) + "\r\nUser-Agent: " + agent.replaceAll("[^ -~]", "") + "\r\n\r\n";
			out.write(head.getBytes(StandardCharsets.US_ASCII));
			String first = line();
			if (!first.startsWith("HTTP/1.1 101")) throw new IOException(first);
			while (!line().isEmpty()) continue;
			byte[] mine = random(16);
			frame(1, (Base64.getEncoder().encodeToString(mine) + " " + who).getBytes(StandardCharsets.US_ASCII));
			byte[] theirs = Base64.getDecoder().decode(new String(next(), StandardCharsets.US_ASCII));
			MessageDigest d = MessageDigest.getInstance("SHA-512");
			d.update(Base64.getUrlDecoder().decode(pairing));
			d.update(mine);
			d.update(theirs);
			key = Arrays.copyOf(d.digest(), 32);
			s.setSoTimeout(QUIET);
			socket = s;
		} catch (IOException | GeneralSecurityException | RuntimeException e) {
			s.close();
			throw e instanceof IOException ? (IOException) e : new IOException(e);
		}
	}

	synchronized void send(String text) throws IOException {
		frame(2, seal(text.getBytes(StandardCharsets.UTF_8), nonce(2, sent++), key));
	}

	/** Waits for the next message. */
	String read() throws IOException {
		byte[] plain = open(next(), nonce(1, received++), key);
		if (plain == null) throw new IOException("Not from this computer");
		return new String(plain, StandardCharsets.UTF_8);
	}

	@Override
	public void close() {
		try {
			socket.close();
		} catch (IOException e) {
			// It is closed either way.
		}
	}

	private String line() throws IOException {
		StringBuilder b = new StringBuilder();
		for (int c; (c = in.readByte()) != '\n'; ) {
			if (b.length() > 8192) throw new IOException("Not a WebSocket");
			if (c != '\r') b.append((char) c);
		}
		return b.toString();
	}

	private synchronized void frame(int kind, byte[] data) throws IOException {
		ByteBuffer b = ByteBuffer.allocate(data.length + 14);
		b.put((byte) (0x80 | kind));
		if (data.length < 126) b.put((byte) (0x80 | data.length));
		else if (data.length < 65536) b.put((byte) 0xFE).putShort((short) data.length);
		else b.put((byte) 0xFF).putLong(data.length);
		byte[] mask = random(4);
		b.put(mask);
		for (int i = 0; i < data.length; i++) b.put((byte) (data[i] ^ mask[i & 3]));
		out.write(b.array(), 0, b.position());
		out.flush();
	}

	private byte[] next() throws IOException {
		ByteArrayOutputStream whole = new ByteArrayOutputStream();
		while (true) {
			int a = in.readUnsignedByte(), b = in.readUnsignedByte();
			long n = b & 0x7F;
			if (n == 126) n = in.readUnsignedShort();
			else if (n == 127) n = in.readLong();
			if (b > 127 || n < 0 || whole.size() + n > MOST) throw new IOException("Not a frame");
			byte[] data = new byte[(int) n];
			in.readFully(data);
			int kind = a & 15;
			if (kind == 8) throw new IOException("Closed");
			if (kind == 9) frame(10, data);
			if (kind > 2) continue;
			whole.write(data);
			if (a > 127) return whole.toByteArray();
		}
	}

	private static byte[] random(int n) {
		byte[] b = new byte[n];
		CHANCE.nextBytes(b);
		return b;
	}

	private static byte[] nonce(int direction, long count) {
		return ByteBuffer.allocate(24).put(0, (byte) direction).putLong(16, count).array();
	}

	// ---- XSalsa20-Poly1305, as in NaCl's secretbox ----

	static byte[] seal(byte[] plain, byte[] nonce, byte[] key) {
		byte[] all = new byte[32 + plain.length];
		System.arraycopy(plain, 0, all, 32, plain.length);
		stream(all, nonce, key);
		byte[] sealed = Arrays.copyOfRange(all, 16, all.length);
		System.arraycopy(tag(all, 32, Arrays.copyOf(all, 32)), 0, sealed, 0, 16);
		return sealed;
	}

	/** Null when it was not sealed with this key. */
	static byte[] open(byte[] sealed, byte[] nonce, byte[] key) {
		if (sealed.length < 16) return null;
		byte[] all = new byte[16 + sealed.length];
		System.arraycopy(sealed, 16, all, 32, sealed.length - 16);
		byte[] once = new byte[32];
		stream(once, nonce, key);
		if (!MessageDigest.isEqual(tag(all, 32, once), Arrays.copyOf(sealed, 16))) return null;
		stream(all, nonce, key);
		return Arrays.copyOfRange(all, 32, all.length);
	}

	private static void stream(byte[] data, byte[] nonce, byte[] key) {
		ByteBuffer n = ByteBuffer.wrap(nonce).order(ByteOrder.LITTLE_ENDIAN);
		int[] k = new int[8];
		ByteBuffer.wrap(key).order(ByteOrder.LITTLE_ENDIAN).asIntBuffer().get(k);
		int[] z = salsa(k, n.getInt(0), n.getInt(4), n.getInt(8), n.getInt(12), false);
		int[] sub = { z[0], z[5], z[10], z[15], z[6], z[7], z[8], z[9] };
		ByteBuffer block = ByteBuffer.allocate(64).order(ByteOrder.LITTLE_ENDIAN);
		for (int at = 0; at < data.length; at += 64) {
			block.asIntBuffer().put(salsa(sub, n.getInt(16), n.getInt(20), at >>> 6, 0, true));
			for (int i = 0; i < 64 && at + i < data.length; i++) data[at + i] ^= block.get(i);
		}
	}

	private static int[] salsa(int[] k, int a, int b, int c, int d, boolean add) {
		int[] s = { 0x61707865, k[0], k[1], k[2], k[3], 0x3320646e, a, b, c, d, 0x79622d32, k[4], k[5], k[6], k[7], 0x6b206574 };
		int[] x = s.clone();
		for (int i = 0; i < 10; i++) {
			quarter(x, 0, 4, 8, 12);
			quarter(x, 5, 9, 13, 1);
			quarter(x, 10, 14, 2, 6);
			quarter(x, 15, 3, 7, 11);
			quarter(x, 0, 1, 2, 3);
			quarter(x, 5, 6, 7, 4);
			quarter(x, 10, 11, 8, 9);
			quarter(x, 15, 12, 13, 14);
		}
		if (add) for (int i = 0; i < 16; i++) x[i] += s[i];
		return x;
	}

	private static void quarter(int[] x, int a, int b, int c, int d) {
		x[b] ^= Integer.rotateLeft(x[a] + x[d], 7);
		x[c] ^= Integer.rotateLeft(x[b] + x[a], 9);
		x[d] ^= Integer.rotateLeft(x[c] + x[b], 13);
		x[a] ^= Integer.rotateLeft(x[d] + x[c], 18);
	}

	private static final BigInteger PRIME = BigInteger.ONE.shiftLeft(130).subtract(BigInteger.valueOf(5));

	private static BigInteger number(byte[] b, int from, int to, boolean mark) {
		byte[] r = new byte[to - from + 1];
		r[0] = (byte) (mark ? 1 : 0);
		for (int i = from; i < to; i++) r[to - i] = b[i];
		return new BigInteger(1, r);
	}

	private static byte[] tag(byte[] data, int from, byte[] once) {
		for (int i : new int[] { 3, 7, 11, 15 }) once[i] &= 15;
		for (int i : new int[] { 4, 8, 12 }) once[i] &= (byte) 252;
		BigInteger r = number(once, 0, 16, false), h = BigInteger.ZERO;
		for (int at = from; at < data.length; at += 16) h = h.add(number(data, at, Math.min(at + 16, data.length), true)).multiply(r).mod(PRIME);
		byte[] big = h.add(number(once, 16, 32, false)).toByteArray();
		byte[] tag = new byte[16];
		for (int i = 0; i < 16 && i < big.length; i++) tag[i] = big[big.length - 1 - i];
		return tag;
	}
}
