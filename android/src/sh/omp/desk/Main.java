package sh.omp.desk;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.webkit.MimeTypeMap;
import android.webkit.PermissionRequest;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import java.security.PublicKey;
import java.security.cert.CertificateFactory;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The same interface as on the computer, kept inside the app. It talks to the computer by itself, sealed. */
public class Main extends Activity {
	private static final String HOME = "http://localhost/";
	private static final Pattern PAIRING = Pattern.compile("(https?)://([\\w.\\-]+(?::\\d+)?)/#k=([\\w-]{43})(?![\\w-])");
	private WebView web;
	private ValueCallback<Uri[]> picking;
	private PermissionRequest filming;
	/** Lives as long as the app, so a download goes on while the window is made anew. */
	private static Update update;
	private final Handler later = new Handler(Looper.getMainLooper());

	@Override
	protected void onCreate(Bundle saved) {
		super.onCreate(saved);
		if (update == null) {
			update = updater();
			update.start();
		}
		web = new WebView(this);
		web.setBackgroundColor(0xFF171717);
		WebSettings s = web.getSettings();
		s.setJavaScriptEnabled(true);
		s.setDomStorageEnabled(true);
		s.setAllowFileAccess(false);
		// Only the app's own page ever stands here: links open outside, and its rules let no other script or frame in.
		web.addJavascriptInterface(new Shelf(this), "ompShelf");
		web.addJavascriptInterface(new Watch.Bridge(this), "ompWatch");
		web.setWebViewClient(new WebViewClient() {
			@Override
			public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
				if (!r.getUrl().toString().startsWith(HOME)) return null;
				String path = r.getUrl().getPath();
				// Only the page's own code can add this; a picture or a link in an answer cannot.
				if (path != null && path.startsWith("/.app/")) return "1".equals(r.getRequestHeaders().get("X-Omp")) ? app(path.substring(6)) : answer(404, "text/plain", new ByteArrayInputStream(new byte[0]));
				return asset(path);
			}

			@Override
			public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
				if (r.getUrl().toString().startsWith(HOME)) return false;
				// Links in answers open in the browser; other apps are not started from here.
				if (String.valueOf(r.getUrl().getScheme()).matches("https?|mailto")) start(new Intent(Intent.ACTION_VIEW, r.getUrl()));
				return true;
			}
		});
		web.setWebChromeClient(new WebChromeClient() {
			/** The camera alone, for the app's own page alone: it reads the pairing code. */
			@Override
			public void onPermissionRequest(PermissionRequest r) {
				String[] asked = r.getResources();
				if (!"localhost".equals(r.getOrigin().getHost()) || asked.length != 1 || !asked[0].equals(PermissionRequest.RESOURCE_VIDEO_CAPTURE)) {
					r.deny();
					return;
				}
				if (filming != null) filming.deny();
				filming = r;
				if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) film(true);
				else requestPermissions(new String[] { Manifest.permission.CAMERA }, 2);
			}

			@Override
			public void onPermissionRequestCanceled(PermissionRequest r) {
				if (filming == r) filming = null;
			}

			@Override
			public boolean onShowFileChooser(WebView v, ValueCallback<Uri[]> done, FileChooserParams p) {
				if (picking != null) picking.onReceiveValue(null);
				picking = done;
				Intent i = p.createIntent();
				i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, p.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE);
				if (!start(i, 1)) picked(null);
				return true;
			}
		});
		setContentView(web);
		if (saved == null || web.restoreState(saved) == null) web.loadUrl(HOME);
		if (saved == null) came(getIntent());
	}

	private void came(Intent i) {
		String open = i.getStringExtra("open");
		if (open == null) pair(i);
		else Watch.opens = open;
	}

	/** Tells the page that something it shows may have changed outside of it. */
	void changed() {
		web.evaluateJavascript("dispatchEvent(new Event('omp-watch'))", null);
	}

	@Override
	protected void onResume() {
		super.onResume();
		Watch.front = true;
		// The person may come from Android's own switches.
		Watch.settle(this);
		changed();
	}

	@Override
	protected void onPause() {
		Watch.front = false;
		super.onPause();
	}

	private WebResourceResponse asset(String path) {
		String file = path == null || path.equals("/") ? "index.html" : path.substring(1);
		String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.substring(file.lastIndexOf('.') + 1));
		if (file.endsWith(".js")) type = "text/javascript";
		try {
			return answer(200, type, open(file));
		} catch (IOException e) {
			return answer(404, "text/plain", new ByteArrayInputStream(new byte[0]));
		}
	}

	private WebResourceResponse answer(int code, String type, InputStream in) {
		String rules = "default-src 'none'";
		try (InputStream csp = open("csp.txt")) {
			byte[] all = new byte[4096];
			int n = 0;
			for (int k; n < all.length && (k = csp.read(all, n, all.length - n)) > 0; ) n += k;
			rules = new String(all, 0, n, "UTF-8").trim();
		} catch (IOException e) {
			// Without its rules the page may load nothing at all.
		}
		return new WebResourceResponse(type, "utf-8", code, code == 200 ? "OK" : "Not found", Map.of("Content-Security-Policy", rules, "Cache-Control", "no-store"), in);
	}

	/** From the newest interface this phone has, or from the one inside the app. */
	private InputStream open(String file) throws IOException {
		File root = update.root();
		if (root == null) return getAssets().open(file);
		File f = new File(root, file);
		if (!f.getCanonicalPath().startsWith(root.getCanonicalPath() + File.separator)) throw new IOException(file);
		return new FileInputStream(f);
	}

	@SuppressWarnings("deprecation")
	private Update updater() {
		try {
			android.content.pm.PackageInfo me = getPackageManager().getPackageInfo(getPackageName(), PackageManager.GET_SIGNATURES);
			// Whoever signed this app signs what it takes from outside.
			PublicKey key = CertificateFactory.getInstance("X.509").generateCertificate(new ByteArrayInputStream(me.signatures[0].toByteArray())).getPublicKey();
			return new Update(new File(getFilesDir(), "web"), me.versionName, key, Update.FROM);
		} catch (PackageManager.NameNotFoundException | java.security.cert.CertificateException e) {
			throw new IllegalStateException(e);
		}
	}

	/** What the page asks of the app itself. It always hears how things stand; long work goes on by itself. */
	private WebResourceResponse app(String what) {
		try {
			switch (what) {
				case "check": if (update.begin("check")) new Thread(update::check).start(); break;
				case "get": if (update.begin("get")) new Thread(update::get).start(); break;
				case "app": if (update.begin("get")) new Thread(() -> { File apk = update.app(); if (apk != null) install(getApplicationContext(), apk); }).start(); break;
				case "fine": update.fine(); break;
				case "use":
					update.use();
					// The new page says that it is fine once it stands. If it never does, the old one comes back.
					later.postDelayed(() -> { if (update.back()) web.loadUrl(HOME); }, 25000);
					break;
				default:
			}
		} catch (IOException e) {
			update.failed(e.getMessage());
		}
		return answer(200, "application/json", new ByteArrayInputStream(update.told().getBytes(java.nio.charset.StandardCharsets.UTF_8)));
	}

	/** Hands the app to Android, which asks the person and checks that the same key signed it. */
	private static void install(Context c, File apk) {
		PackageInstaller all = c.getPackageManager().getPackageInstaller();
		try {
			PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
			p.setAppPackageName(c.getPackageName());
			int id = all.createSession(p);
			try (PackageInstaller.Session s = all.openSession(id)) {
				try (OutputStream out = s.openWrite("app", 0, apk.length())) {
					Files.copy(apk.toPath(), out);
					s.fsync(out);
				}
				int flags = PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0);
				s.commit(PendingIntent.getBroadcast(c, id, new Intent(c, Installed.class), flags).getIntentSender());
			}
		} catch (IOException | RuntimeException e) {
			update.failed("Android did not take the app: " + e.getMessage());
		} finally {
			apk.delete();
		}
	}

	/** Not open to other apps: it starts what Android hands it. */
	public static class Installed extends BroadcastReceiver {
		@Override
		@SuppressWarnings("deprecation")
		public void onReceive(Context c, Intent i) {
			int how = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
			Intent ask = i.getParcelableExtra(Intent.EXTRA_INTENT);
			if (how == PackageInstaller.STATUS_PENDING_USER_ACTION && ask != null) c.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
			else if (how != PackageInstaller.STATUS_SUCCESS && update != null) update.failed(how == PackageInstaller.STATUS_FAILURE_ABORTED ? "You stopped the installation." : "Android did not install it: " + i.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE));
		}
	}

	/** Any app or page can send a link here, so the person says yes before the phone goes to another computer. */
	private void pair(Intent i) {
		String text = Intent.ACTION_SEND.equals(i.getAction()) ? i.getStringExtra(Intent.EXTRA_TEXT) : i.getDataString();
		Matcher m = PAIRING.matcher(text == null ? "" : text);
		if (!m.find()) return;
		String to = "{\"url\":\"" + (m.group(1).equals("https") ? "wss" : "ws") + "://" + m.group(2) + "/ws\",\"key\":\"" + m.group(3) + "\"}";
		new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
			.setTitle("Connect to this computer?")
			.setMessage(m.group(2) + "\n\nOnly say yes if you just got this link from omp desk on your own computer.")
			.setNegativeButton("Cancel", null)
			.setPositiveButton("Connect", (d, w) -> web.evaluateJavascript("localStorage.setItem('omp.pair','" + to + "');location.replace('/')", null))
			.show();
	}

	@Override
	protected void onNewIntent(Intent i) {
		super.onNewIntent(i);
		came(i);
	}

	private boolean start(Intent i, int code) {
		try {
			startActivityForResult(i, code);
			return true;
		} catch (ActivityNotFoundException e) {
			return false;
		}
	}

	void start(Intent i) {
		start(i, -1);
	}

	@Override
	protected void onActivityResult(int code, int result, Intent data) {
		if (code != 1) return;
		ClipData many = result == RESULT_OK && data != null ? data.getClipData() : null;
		if (many == null) {
			picked(WebChromeClient.FileChooserParams.parseResult(result, data));
			return;
		}
		Uri[] all = new Uri[many.getItemCount()];
		for (int k = 0; k < all.length; k++) all[k] = many.getItemAt(k).getUri();
		picked(all);
	}

	private void picked(Uri[] files) {
		if (picking != null) picking.onReceiveValue(files);
		picking = null;
	}

	@Override
	public void onRequestPermissionsResult(int code, String[] names, int[] answers) {
		boolean yes = answers.length > 0 && answers[0] == PackageManager.PERMISSION_GRANTED;
		if (code == 2) film(yes);
		if (code != 3) return;
		// Once refused for good, Android no longer asks.
		if (!yes && !shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS)) Watch.switches(this);
		Watch.settle(this);
		changed();
	}

	private void film(boolean yes) {
		if (filming == null) return;
		if (yes) filming.grant(new String[] { PermissionRequest.RESOURCE_VIDEO_CAPTURE });
		else filming.deny();
		filming = null;
	}

	/** Back closes what is on top, as the page does it; with nothing open it leaves the app running. */
	@Override
	public void onBackPressed() {
		if (web.canGoBack()) web.goBack();
		else moveTaskToBack(true);
	}

	@Override
	protected void onSaveInstanceState(Bundle out) {
		super.onSaveInstanceState(out);
		web.saveState(out);
	}

	@Override
	protected void onDestroy() {
		later.removeCallbacksAndMessages(null);
		web.destroy();
		super.onDestroy();
	}
}
