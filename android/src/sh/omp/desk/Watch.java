package sh.omp.desk;

import android.Manifest;
import android.app.KeyguardManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.graphics.drawable.Icon;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.provider.Settings;
import android.webkit.JavascriptInterface;
import android.widget.Toast;
import java.io.IOException;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Stays connected to the computer while the app is away, and says when omp is done, asks something or failed. The computer
 * sends this connection nothing else, so the phone can sleep in between.
 */
public class Watch extends Service {
	private static final String LINK = "link", ALERTS = "alerts", ANSWER = "answer";
	/** The session on show while the app is in front, by its tab. */
	private static volatile String shown = "";
	static volatile boolean front;
	/** What a pressed notification is about, until the page takes it. */
	static volatile String opens = "";
	private static volatile Watch running;

	private final Handler main = new Handler(Looper.getMainLooper());
	private final Object nap = new Object();
	private volatile boolean alive = true;
	private volatile Wire wire;
	private boolean poked;
	private Network net;
	private PowerManager.WakeLock awake;
	private NotificationManager notes;
	private final ConnectivityManager.NetworkCallback nets = new ConnectivityManager.NetworkCallback() {
		@Override
		public void onAvailable(Network n) {
			// What stood on the last network is dead, even if nobody has noticed yet.
			boolean moved = net != null && !net.equals(n);
			net = n;
			poke(moved);
		}
	};

	static SharedPreferences saved(Context c) {
		return c.getSharedPreferences("watch", MODE_PRIVATE);
	}

	private static boolean allowed(Context c) {
		return c.getSystemService(NotificationManager.class).areNotificationsEnabled();
	}

	/** Starts, stops or wakes it, as things stand. */
	static void settle(Context c) {
		SharedPreferences s = saved(c);
		Intent i = new Intent(c, Watch.class);
		if (!s.getBoolean("on", false) || s.getString("to", "").isEmpty() || !allowed(c)) {
			c.stopService(i);
			return;
		}
		Watch w = running;
		if (w != null) {
			w.poke(false);
			return;
		}
		try {
			c.startForegroundService(i);
		} catch (IllegalStateException e) {
			// Android lets no app do this from the background at times. The app does it when it is next opened.
		}
	}

	@Override
	public IBinder onBind(Intent i) {
		return null;
	}

	@Override
	public void onCreate() {
		running = this;
		notes = getSystemService(NotificationManager.class);
		notes.createNotificationChannel(new NotificationChannel(LINK, "Connection", NotificationManager.IMPORTANCE_MIN));
		notes.createNotificationChannel(new NotificationChannel(ALERTS, "omp needs you", NotificationManager.IMPORTANCE_HIGH));
		awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "omp:alert");
		awake.setReferenceCounted(false);
		startForeground(1, line("Connecting…"));
		getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(nets);
		new Thread(this::stay, "watch").start();
	}

	@Override
	public int onStartCommand(Intent i, int flags, int id) {
		startForeground(1, line(wire == null ? "Connecting…" : "Connected"));
		if (i != null && ANSWER.equals(i.getAction())) answer(i.getStringExtra("tab"), i.getStringExtra("ask"), i.getStringExtra("value"));
		return START_STICKY;
	}

	@Override
	public void onDestroy() {
		alive = false;
		running = null;
		getSystemService(ConnectivityManager.class).unregisterNetworkCallback(nets);
		poke(true);
	}

	private void poke(boolean anew) {
		Wire w = wire;
		// Closing may wait for the network, which Android forbids here.
		if (anew && w != null) new Thread(w::close).start();
		synchronized (nap) {
			poked = true;
			nap.notifyAll();
		}
	}

	private JSONObject to() throws JSONException {
		return new JSONObject(saved(this).getString("to", "{}"));
	}

	private String name() {
		try {
			return to().optString("name", "your computer");
		} catch (JSONException e) {
			return "your computer";
		}
	}

	private Notification line(String how) {
		return new Notification.Builder(this, LINK).setSmallIcon(R.drawable.note).setContentTitle(how).setContentText(name()).setOngoing(true).setShowWhen(false)
			.setVisibility(Notification.VISIBILITY_SECRET)
			.setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, Main.class), PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE)).build();
	}

	private void say(String how) {
		main.post(() -> {
			if (alive) notes.notify(1, line(how));
		});
	}

	private void stay() {
		int tries = 0, refused = 0;
		while (alive) {
			boolean met = false, heard = false;
			try {
				JSONObject to = to();
				try (Wire w = new Wire(to.getString("url"), to.getString("key"), to.getString("me"), to.optString("agent"))) {
					met = true;
					wire = w;
					JSONObject hello = new JSONObject().put("id", 1).put("op", "watch");
					// Only what this computer said counts: another one numbers its alerts by its own clock.
					if (to.getString("me").equals(saved(this).getString("of", "")) && to.optString("name").equals(saved(this).getString("from", ""))) hello.put("after", saved(this).getLong("after", 0));
					w.send(hello.toString());
					while (alive) {
						JSONObject m = new JSONObject(w.read());
						awake.acquire(5000);
						if (!heard) say("Connected");
						heard = true;
						tries = refused = 0;
						hear(m, to);
					}
				}
			} catch (IOException | JSONException | IllegalArgumentException e) {
				// Said below, and tried again.
			}
			wire = null;
			// It hangs up right after the greeting when it no longer knows this phone.
			if (met && !heard && alive && ++refused == 3) {
				saved(this).edit().remove("to").apply();
				stopSelf();
				return;
			}
			if (!alive) return;
			say("Not reachable, trying again");
			synchronized (nap) {
				try {
					if (!poked) nap.wait(Math.min(2000L << Math.min(tries++, 8), 300_000L));
				} catch (InterruptedException e) {
					return;
				}
				poked = false;
			}
		}
	}

	private void hear(JSONObject m, JSONObject to) throws JSONException {
		String kind = m.optString("ev");
		if (kind.equals("alert")) {
			show(m);
			reached(m.getLong("n"), to);
		} else if (kind.equals("hush")) {
			notes.cancel(m.getString("tab"), 2);
		} else if (m.optInt("re") == 1 && m.has("data")) {
			JSONArray missed = m.getJSONObject("data").getJSONArray("missed");
			for (int i = 0; i < missed.length(); i++) show(missed.getJSONObject(i));
			reached(m.getJSONObject("data").getLong("n"), to);
		} else if (m.optInt("re") > 1 && m.has("error")) {
			String why = m.getString("error");
			main.post(() -> Toast.makeText(this, why, Toast.LENGTH_LONG).show());
		}
	}

	private void reached(long n, JSONObject to) {
		saved(this).edit().putLong("after", n).putString("of", to.optString("me")).putString("from", to.optString("name")).apply();
	}

	private void show(JSONObject m) throws JSONException {
		String tab = m.getString("tab"), kind = m.getString("kind"), body = m.getString("body");
		if (front && tab.equals(shown)) return;
		int keep = PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE;
		Uri of = Uri.fromParts("omp", tab, null);
		Intent open = new Intent(this, Main.class).setData(of).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
			.putExtra("open", new JSONObject().put("tab", tab).put("cwd", m.optString("cwd")).put("path", m.isNull("path") ? null : m.optString("path")).toString());
		Notification.Builder b = new Notification.Builder(this, ALERTS).setSmallIcon(R.drawable.note).setAutoCancel(true).setShowWhen(true).setWhen(m.getLong("at"))
			.setContentTitle(m.getString("title")).setContentText(body.replace('\n', ' ')).setSubText(name()).setStyle(new Notification.BigTextStyle().bigText(body))
			.setContentIntent(PendingIntent.getActivity(this, 0, open, keep))
			// A locked phone says that something is there, not what.
			.setVisibility(Notification.VISIBILITY_PRIVATE)
			.setPublicVersion(new Notification.Builder(this, ALERTS).setSmallIcon(R.drawable.note).setContentTitle("omp").setContentText(kind.equals("ask") ? "A session has a question" : kind.equals("error") ? "A session stopped with an error" : "A session is done").build());
		if (!m.isNull("yes") && !m.isNull("no")) {
			for (String way : new String[] { "yes", "no" }) {
				Intent i = new Intent(this, Watch.class).setAction(ANSWER).setData(of.buildUpon().fragment(way).build()).putExtra("tab", tab).putExtra("ask", m.getString("ask")).putExtra("value", m.getString(way));
				Notification.Action.Builder a = new Notification.Action.Builder((Icon) null, way.equals("yes") ? "Approve once" : "Deny", PendingIntent.getForegroundService(this, 0, i, keep));
				if (Build.VERSION.SDK_INT >= 31) a.setAuthenticationRequired(true);
				b.addAction(a.build());
			}
		}
		notes.notify(tab, 2, b.build());
	}

	/** Lets this one call through, or not. The computer takes the notification back once it has the answer. */
	private void answer(String tab, String ask, String value) {
		if (getSystemService(KeyguardManager.class).isDeviceLocked()) {
			Toast.makeText(this, "Unlock your phone first", Toast.LENGTH_LONG).show();
			return;
		}
		new Thread(() -> {
			Wire w = wire;
			try {
				if (w == null) throw new IOException();
				JSONObject frame = new JSONObject().put("type", "extension_ui_response").put("id", ask).put("value", value);
				w.send(new JSONObject().put("id", 2).put("op", "send").put("tab", tab).put("frame", frame).toString());
			} catch (IOException | JSONException e) {
				main.post(() -> Toast.makeText(this, "Not connected to " + name() + ". Nothing was answered.", Toast.LENGTH_LONG).show());
			}
		}).start();
	}

	/** After the phone was started anew, or the app was. */
	public static class Boot extends BroadcastReceiver {
		@Override
		public void onReceive(Context c, Intent i) {
			settle(c);
		}
	}

	/** What the page can ask for. */
	static class Bridge {
		private final Main app;

		Bridge(Main app) {
			this.app = app;
		}

		@JavascriptInterface
		public String state() {
			boolean on = saved(app).getBoolean("on", false) && allowed(app);
			return "{\"on\":" + on + ",\"awake\":" + app.getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(app.getPackageName()) + "}";
		}

		/** The computer to stay connected to, or nothing. */
		@JavascriptInterface
		public void to(String json) {
			boolean other = !json.equals(saved(app).getString("to", ""));
			saved(app).edit().putString("to", json).commit();
			if (other && running != null) running.poke(true);
			settle(app);
		}

		@JavascriptInterface
		public void turn(boolean on) {
			saved(app).edit().putBoolean("on", on).commit();
			app.runOnUiThread(() -> {
				if (on && Build.VERSION.SDK_INT >= 33 && app.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != 0) app.requestPermissions(new String[] { Manifest.permission.POST_NOTIFICATIONS }, 3);
				else if (on && !allowed(app)) switches(app);
				settle(app);
				app.changed();
			});
		}

		/** Android asks whether the app may stay connected while the phone sleeps. */
		@JavascriptInterface
		@SuppressWarnings("BatteryLife")
		public void awake() {
			app.runOnUiThread(() -> app.start(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:" + app.getPackageName()))));
		}

		@JavascriptInterface
		public void shows(String tab) {
			shown = tab;
			if (!tab.isEmpty() && front) app.getSystemService(NotificationManager.class).cancel(tab, 2);
		}

		@JavascriptInterface
		public String opens() {
			String s = opens;
			opens = "";
			return s;
		}
	}

	/** Android's own page with the switches for this app's notifications. */
	static void switches(Main app) {
		app.start(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, app.getPackageName()));
	}
}
