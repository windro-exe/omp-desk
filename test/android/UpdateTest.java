package sh.omp.desk;

import com.sun.net.httpserver.HttpServer;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.net.InetSocketAddress;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.Signature;
import java.util.Base64;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.Map;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/** The phone's updater against a server of its own: good releases, and every kind of bad one. */
class UpdateTest {
	static final Map<String, byte[]> SERVED = new HashMap<>();
	static KeyPair ours, theirs;
	static String from;
	static File dir;

	public static void main(String[] a) throws Exception {
		KeyPairGenerator g = KeyPairGenerator.getInstance("RSA");
		g.initialize(2048);
		ours = g.generateKeyPair();
		theirs = g.generateKeyPair();
		HttpServer s = HttpServer.create(new InetSocketAddress("127.0.0.1", 0), 0);
		s.createContext("/", x -> {
			byte[] b = SERVED.get(x.getRequestURI().getPath());
			x.sendResponseHeaders(b == null ? 404 : 200, b == null ? -1 : b.length);
			if (b != null) x.getResponseBody().write(b);
			x.close();
		});
		s.start();
		from = "http://127.0.0.1:" + s.getAddress().getPort() + "/";
		dir = Files.createTempDirectory("update").toFile();
		try {
			all();
		} finally {
			s.stop(0);
		}
		System.out.println("ok");
	}

	static void all() throws Exception {
		Update u = fresh("0.2.0");
		says(u, "check", "failed", "no release");
		release("0.2.0", 2, ours, zip("index.html", "same"));
		says(u, "check", "idle", "");
		says(u, "get", "failed", "newest");
		release("0.1.0", 2, ours, zip("index.html", "older"));
		says(u, "check", "idle", "");
		says(u, "get", "failed", "newest");
		release("0.3.0", 2, theirs, zip("index.html", "evil"));
		says(u, "check", "failed", "not signed");
		release("../../x", 2, ours, zip("index.html", "x"));
		says(u, "check", "failed", "");
		release("0.3.0", Update.SHELL + 1, ours, zip("index.html", "shell"));
		says(u, "check", "idle", "");
		says(u, "get", "failed", "installed anew");
		release("0.3.0", 2, ours, zip("../../out.html", "x"));
		says(u, "check", "idle", "");
		says(u, "get", "failed", "out of place");
		release("0.3.0", 2, ours, zip("other.html", "x"));
		says(u, "check", "idle", "");
		says(u, "get", "failed", "not complete");
		release("0.3.0", 2, ours, zip("index.html", "three"));
		byte[] whole = SERVED.get("/download/v0.3.0/web.zip"), bent = whole.clone();
		bent[40] ^= 1;
		SERVED.put("/download/v0.3.0/web.zip", bent);
		says(u, "check", "idle", "");
		says(u, "get", "failed", "damaged");
		is(u.version(), "0.2.0");
		is(u.root(), null);

		// a good one
		SERVED.put("/download/v0.3.0/web.zip", whole);
		says(u, "get", "ready", "");
		is(u.version(), "0.2.0");
		u.use();
		is(u.version(), "0.3.0");
		is(Files.readString(new File(u.root(), "index.html").toPath()), "three");
		is(Files.readString(new File(u.root(), "a/b.js").toPath()), "deep");
		u = again("0.2.0"); // the app was closed before the page could answer: one more try
		is(u.version(), "0.3.0");
		u.fine();
		is(u.back(), false);
		u = again("0.2.0");
		u = again("0.2.0");
		is(u.version(), "0.3.0");

		// one that never says it is fine: back to the last good one, and the note says which was bad
		release("0.4.0", 2, ours, zip("index.html", "four"));
		says(u, "check", "idle", "");
		says(u, "get", "ready", "");
		u.use();
		u = again("0.2.0");
		is(u.version(), "0.4.0");
		u = again("0.2.0");
		is(u.version(), "0.3.0");
		is(u.told().contains("\"bad\":\"0.4.0\""), true);
		is(Files.readString(new File(u.root(), "index.html").toPath()), "three");
		says(u, "check", "idle", "");
		says(u, "get", "ready", "");
		u.use();
		is(u.back(), true);
		is(u.version(), "0.3.0");

		// an app installed anew that is newer than what was fetched wins
		u = again("0.5.0");
		is(u.version(), "0.5.0");
		is(u.root(), null);
		says(u, "check", "idle", "");
		u.begin("get");
		is(u.app(), null);
		release("0.6.0", 9, ours, zip("index.html", "six"));
		says(u, "check", "idle", "");
		u.begin("get");
		is(Files.readString(u.app().toPath()), "app");
		is(u.told().contains("\"notes\":[\"A “note” \\\"so\\\"\"]"), true);
		// a state file that was cut off
		Files.writeString(new File(dir, "state").toPath(), "now=\\u00");
		is(again("0.5.0").version(), "0.5.0");
	}

	static Update fresh(String built) {
		return again(built);
	}

	static Update again(String built) {
		Update u = new Update(dir, built, ours.getPublic(), from);
		u.start();
		return u;
	}

	static void says(Update u, String what, String step, String error) {
		if (!u.begin(what)) throw new AssertionError("busy");
		if (what.equals("check")) u.check();
		else u.get();
		String t = u.told();
		if (!t.contains("\"step\":\"" + step + "\"") || !t.replaceAll(".*\"error\":\"(.*?)\",\"bad.*", "$1").contains(error)) throw new AssertionError(what + " → " + t);
	}

	static void is(Object a, Object b) {
		if (!java.util.Objects.equals(a, b)) throw new AssertionError(a + " is not " + b);
	}

	static byte[] zip(String name, String text) throws Exception {
		ByteArrayOutputStream out = new ByteArrayOutputStream();
		try (ZipOutputStream z = new ZipOutputStream(out)) {
			for (String[] f : new String[][] {{name, text}, {"a/b.js", "deep"}}) {
				z.putNextEntry(new ZipEntry(f[0]));
				z.write(f[1].getBytes());
			}
		}
		return out.toByteArray();
	}

	static void release(String v, int shell, KeyPair by, byte[] web) throws Exception {
		byte[] apk = "app".getBytes();
		String text = "{\"v\":\"" + v + "\",\"shell\":" + shell + ",\"date\":\"today\",\"notes\":[\"A “note” \\\"so\\\"\"],\"files\":{\"web.zip\":" + sum(web) + ",\"omp-desk.apk\":" + sum(apk) + "}}";
		Signature s = Signature.getInstance("SHA256withRSA");
		s.initSign(by.getPrivate());
		s.update(text.getBytes("UTF-8"));
		SERVED.put("/latest/download/update.json", ("{\"signed\":\"" + text.replace("\\", "\\\\").replace("\"", "\\\"") + "\",\"sig\":\"" + Base64.getEncoder().encodeToString(s.sign()) + "\"}").getBytes("UTF-8"));
		SERVED.put("/download/v" + v + "/web.zip", web);
		SERVED.put("/download/v" + v + "/omp-desk.apk", apk);
	}

	static String sum(byte[] b) throws Exception {
		return "[" + b.length + ",\"" + HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(b)) + "\"]";
	}
}
