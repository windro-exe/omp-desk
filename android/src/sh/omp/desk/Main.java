package sh.omp.desk;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Bundle;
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
import java.io.IOException;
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

	@Override
	protected void onCreate(Bundle saved) {
		super.onCreate(saved);
		web = new WebView(this);
		web.setBackgroundColor(0xFF171717);
		WebSettings s = web.getSettings();
		s.setJavaScriptEnabled(true);
		s.setDomStorageEnabled(true);
		s.setAllowFileAccess(false);
		web.setWebViewClient(new WebViewClient() {
			@Override
			public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
				return r.getUrl().toString().startsWith(HOME) ? asset(r.getUrl().getPath()) : null;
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
		if (saved == null) pair(getIntent());
	}

	private WebResourceResponse asset(String path) {
		String file = path == null || path.equals("/") ? "index.html" : path.substring(1);
		String type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(file.substring(file.lastIndexOf('.') + 1));
		if (file.endsWith(".js")) type = "text/javascript";
		try {
			return new WebResourceResponse(type, "utf-8", 200, "OK", Map.of("Content-Security-Policy", getString(R.string.csp)), getAssets().open(file));
		} catch (IOException e) {
			return new WebResourceResponse("text/plain", "utf-8", 404, "Not found", Map.of(), new ByteArrayInputStream(new byte[0]));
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
		pair(i);
	}

	private boolean start(Intent i, int code) {
		try {
			startActivityForResult(i, code);
			return true;
		} catch (ActivityNotFoundException e) {
			return false;
		}
	}

	private void start(Intent i) {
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
		if (code == 2) film(answers.length > 0 && answers[0] == PackageManager.PERMISSION_GRANTED);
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
		web.destroy();
		super.onDestroy();
	}
}
