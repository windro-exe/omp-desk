package sh.omp.desk;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.security.PublicKey;
import java.security.Signature;
import java.util.Base64;
import java.util.Properties;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/**
 * Keeps the interface up to date from the project's releases. Only what the owner's key signed is taken, only a newer
 * version, and one that does not start gives way to the one before it. Nothing here needs Android, so it is tested on a computer.
 */
class Update {
	/** What this app itself can do. A release that asks for more needs the app installed anew. */
	static final int SHELL = 5;
	static final String FROM = "https://github.com/windro-exe/omp-desk/releases/";
	private static final Pattern NOTE = Pattern.compile("^\\{\"signed\":\"((?:[^\"\\\\]|\\\\.)*+)\",\"sig\":\"([A-Za-z0-9+/=]+)\"\\}\\s*$");

	final String built;
	private final File dir;
	private final PublicKey key;
	private final String from;
	private final Properties state = new Properties();
	/** The checked note about the newest release, as it was signed. */
	private String news = "";
	private String step = "idle";
	private String error = "";
	private volatile long done, total;

	Update(File dir, String built, PublicKey key, String from) {
		this.dir = dir;
		this.built = built;
		this.key = key;
		this.from = from;
		dir.mkdirs();
		try (InputStream in = new FileInputStream(new File(dir, "state"))) {
			state.load(in);
		} catch (IOException | IllegalArgumentException e) {
			state.clear();
		}
	}

	/** Call once as the app starts. One that never said it was fine has had its chance. */
	synchronized void start() {
		String now = state.getProperty("now", "");
		if (now.isEmpty()) return;
		if (!newer(now, built) || !new File(new File(dir, now), "index.html").isFile()) {
			state.clear();
			save();
			tidy();
		} else if (!"yes".equals(state.getProperty("fine"))) {
			if ("yes".equals(state.getProperty("tried"))) back();
			else {
				state.setProperty("tried", "yes");
				save();
			}
		}
	}

	/** The folder the interface comes from, or null for the one inside the app. */
	synchronized File root() {
		String now = state.getProperty("now", "");
		return now.isEmpty() ? null : new File(dir, now);
	}

	synchronized String version() {
		String now = state.getProperty("now", "");
		return now.isEmpty() ? built : now;
	}

	/** The interface is up and answers. */
	synchronized void fine() {
		if (state.getProperty("now", "").isEmpty() || "yes".equals(state.getProperty("fine"))) return;
		state.setProperty("fine", "yes");
		save();
		tidy();
	}

	/** Back to the version before. True when there was something to go back from. */
	synchronized boolean back() {
		String now = state.getProperty("now", "");
		if (now.isEmpty() || "yes".equals(state.getProperty("fine"))) return false;
		String was = state.getProperty("was", "");
		state.clear();
		state.setProperty("bad", now);
		if (!was.isEmpty() && new File(new File(dir, was), "index.html").isFile()) {
			state.setProperty("now", was);
			state.setProperty("fine", "yes");
		}
		step = "idle";
		save();
		tidy();
		return true;
	}

	/** Takes the downloaded interface into use; the page has to be loaded again. */
	synchronized void use() throws IOException {
		if (!step.equals("ready")) throw new IOException("There is no update to use yet");
		String to = field(news, "v");
		state.setProperty("was", state.getProperty("now", ""));
		state.setProperty("now", to);
		state.remove("fine");
		state.remove("tried");
		state.remove("bad");
		save();
		step = "idle";
	}

	synchronized String told() {
		return "{\"version\":" + text(version()) + ",\"built\":" + text(built) + ",\"shell\":" + SHELL + ",\"step\":" + text(step) + ",\"done\":" + done + ",\"total\":" + total
			+ ",\"error\":" + text(error) + ",\"bad\":" + text(state.getProperty("bad", "")) + ",\"news\":" + (news.isEmpty() ? "null" : news) + "}";
	}

	/** Claims the work of `check`, or of `get` and `app`; false while something is still going on. */
	synchronized boolean begin(String to) {
		if (step.equals("check") || step.equals("get")) return false;
		step = to;
		error = "";
		done = total = 0;
		return true;
	}

	private synchronized void end(String to, Exception e) {
		step = to;
		if (e != null) error = e instanceof java.net.UnknownHostException || e instanceof java.net.ConnectException || e instanceof java.net.SocketTimeoutException ? "GitHub cannot be reached right now." : String.valueOf(e.getMessage());
	}

	/** Reads what the newest release is. */
	void check() {
		try {
			ByteArrayOutputStream out = new ByteArrayOutputStream();
			load(from + "latest/download/update.json", out, 1 << 18, false);
			String found = checked(out.toString("UTF-8"));
			synchronized (this) {
				news = found;
			}
			end("idle", null);
		} catch (Exception e) {
			end("failed", e);
		}
	}

	/** Brings the new interface to the phone, checked and unpacked, ready to be used. */
	void get() {
		try {
			String v = field(news, "v");
			if (!newer(v, version())) throw new IOException("You already have the newest version");
			if (Integer.parseInt(number(news, "shell")) > SHELL) throw new IOException("This one needs the app installed anew");
			File zip = file("web.zip");
			File to = new File(dir, v), half = new File(dir, "half");
			wipe(half);
			unpack(zip, half);
			zip.delete();
			if (!new File(half, "index.html").isFile()) throw new IOException("The update is not complete");
			wipe(to);
			if (!half.renameTo(to)) throw new IOException("The update could not be put in place");
			end("ready", null);
		} catch (Exception e) {
			end("failed", e);
		}
	}

	/** Brings the whole app, for Android's own installer. Null when that failed; `told` says why. */
	File app() {
		try {
			if (!newer(field(news, "v"), built)) throw new IOException("You already have the newest version");
			File apk = file("omp-desk.apk");
			end("idle", null);
			return apk;
		} catch (Exception e) {
			end("failed", e);
			return null;
		}
	}

	synchronized void failed(String why) {
		step = "failed";
		error = why;
	}

	/** One file of the release, with the size and the sum that were signed. */
	private File file(String name) throws Exception {
		Matcher m = Pattern.compile("\"" + Pattern.quote(name) + "\":\\[(\\d{1,9}),\"([0-9a-f]{64})\"\\]").matcher(news);
		if (!m.find()) throw new IOException("This release has no " + name);
		total = Long.parseLong(m.group(1));
		File out = new File(dir, name);
		MessageDigest sum = MessageDigest.getInstance("SHA-256");
		try (OutputStream to = new java.security.DigestOutputStream(new FileOutputStream(out), sum)) {
			load(from + "download/v" + field(news, "v") + "/" + name, to, total, true);
		}
		StringBuilder hex = new StringBuilder();
		for (byte b : sum.digest()) hex.append(String.format("%02x", b));
		if (out.length() == total && hex.toString().equals(m.group(2))) return out;
		out.delete();
		throw new IOException("The download is damaged. Try again.");
	}

	private String checked(String note) throws Exception {
		Matcher m = NOTE.matcher(note);
		if (!m.matches()) throw new IOException("The release has no note about updates");
		String text = plain(m.group(1));
		Signature s = Signature.getInstance("SHA256withRSA");
		s.initVerify(key);
		s.update(text.getBytes("UTF-8"));
		if (!s.verify(Base64.getDecoder().decode(m.group(2)))) throw new IOException("This update is not signed by omp desk. It was not used.");
		field(text, "v");
		number(text, "shell");
		return text;
	}

	private void load(String url, OutputStream out, long most, boolean tell) throws IOException {
		HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
		c.setConnectTimeout(15000);
		c.setReadTimeout(30000);
		c.setUseCaches(false);
		// Nothing about this phone is told.
		c.setRequestProperty("User-Agent", "omp-desk");
		try {
			if (c.getResponseCode() != 200) throw new IOException(c.getResponseCode() == 404 ? "There is no release to update to yet." : "GitHub answered " + c.getResponseCode());
			byte[] part = new byte[1 << 15];
			long n = 0;
			try (InputStream in = c.getInputStream()) {
				for (int k; (k = in.read(part)) > 0; ) {
					if ((n += k) > most) throw new IOException("The download is larger than it should be");
					out.write(part, 0, k);
					if (tell) done = n;
				}
			}
		} finally {
			c.disconnect();
		}
	}

	private static void unpack(File zip, File to) throws IOException {
		String home = to.getCanonicalPath() + File.separator;
		try (ZipInputStream in = new ZipInputStream(new FileInputStream(zip))) {
			byte[] part = new byte[1 << 15];
			for (ZipEntry e; (e = in.getNextEntry()) != null; ) {
				File f = new File(to, e.getName());
				if (e.isDirectory()) continue;
				if (!f.getCanonicalPath().startsWith(home)) throw new IOException("The update has a file out of place");
				f.getParentFile().mkdirs();
				try (OutputStream out = new FileOutputStream(f)) {
					for (int k; (k = in.read(part)) > 0; ) out.write(part, 0, k);
				}
			}
		}
	}

	/** Written beside and moved over, so a phone that dies in the middle keeps the old one. */
	private void save() {
		File next = new File(dir, "state.next");
		try (OutputStream out = new FileOutputStream(next)) {
			state.store(out, null);
		} catch (IOException e) {
			return;
		}
		File at = new File(dir, "state");
		if (!next.renameTo(at)) {
			at.delete();
			next.renameTo(at);
		}
	}

	/** Only the version in use and the one before it stay. */
	private void tidy() {
		File[] all = dir.listFiles();
		if (all == null) return;
		for (File f : all) if (!f.getName().equals("state") && !f.getName().equals(state.getProperty("now", "")) && !f.getName().equals(state.getProperty("was", ""))) wipe(f);
	}

	private static void wipe(File f) {
		File[] in = f.listFiles();
		if (in != null) for (File x : in) wipe(x);
		f.delete();
	}

	static boolean newer(String a, String b) {
		String[] x = a.split("\\."), y = b.split("\\.");
		for (int i = 0; i < 3; i++) if (!x[i].equals(y[i])) return Integer.parseInt(x[i]) > Integer.parseInt(y[i]);
		return false;
	}

	/** Versions become names of folders, so nothing but one is let through. */
	private static String field(String json, String name) throws IOException {
		Matcher m = Pattern.compile("^\\{\"" + name + "\":\"(\\d{1,4}\\.\\d{1,4}\\.\\d{1,4})\"").matcher(json);
		if (!m.find()) throw new IOException("Look for updates first");
		return m.group(1);
	}

	private static String number(String json, String name) throws IOException {
		Matcher m = Pattern.compile("^\\{\"v\":\"[\\d.]+\",\"" + name + "\":(\\d{1,4}),").matcher(json);
		if (!m.find()) throw new IOException("The note about updates is not complete");
		return m.group(1);
	}

	private static String plain(String s) {
		StringBuilder out = new StringBuilder();
		for (int i = 0; i < s.length(); i++) {
			char c = s.charAt(i);
			if (c == '\\') {
				c = s.charAt(++i);
				if (c == 'n') c = '\n';
				else if (c == 't') c = '\t';
				else if (c == 'u') {
					c = (char) Integer.parseInt(s.substring(i + 1, i + 5), 16);
					i += 4;
				}
			}
			out.append(c);
		}
		return out.toString();
	}

	private static String text(String s) {
		return "\"" + s.replace("\\", "\\\\").replace("\"", "\\\"").replaceAll("[\\x00-\\x1f]", " ") + "\"";
	}
}
