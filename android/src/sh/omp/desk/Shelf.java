package sh.omp.desk;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Build;
import android.provider.MediaStore;
import android.webkit.JavascriptInterface;
import android.webkit.MimeTypeMap;
import java.io.IOException;
import java.io.OutputStream;
import java.util.Base64;
import java.util.HashMap;
import java.util.Map;

/**
 * Puts files from the computer into the phone's own Downloads, piece by piece as the page gets them. It can only add files,
 * never read or replace one. Every answer that starts with "!" says what went wrong.
 */
class Shelf {
	private static class Item {
		Uri uri;
		String type;
		OutputStream out;
	}

	private final Activity app;
	private final Map<Integer, Item> items = new HashMap<>();
	private int last;

	Shelf(Activity app) {
		this.app = app;
	}

	/** The number of the new file. */
	@JavascriptInterface
	public synchronized String open(String name) {
		if (Build.VERSION.SDK_INT < 29) return "!Saving files needs Android 10 or later.";
		Item i = new Item();
		String end = name.substring(name.lastIndexOf('.') + 1).toLowerCase(java.util.Locale.ROOT);
		String known = MimeTypeMap.getSingleton().getMimeTypeFromExtension(end);
		i.type = known == null ? "application/octet-stream" : known;
		ContentValues v = new ContentValues();
		v.put(MediaStore.MediaColumns.DISPLAY_NAME, name.replaceAll("[\\\\/:*?\"<>|\\x00-\\x1f]", "_"));
		v.put(MediaStore.MediaColumns.MIME_TYPE, i.type);
		// Nobody sees it before it is whole; Android clears away what never gets that far.
		v.put(MediaStore.MediaColumns.IS_PENDING, 1);
		try {
			i.uri = files().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
			if (i.uri == null) return "!The phone did not make the file.";
			i.out = files().openOutputStream(i.uri);
		} catch (IOException | RuntimeException e) {
			return "!The phone did not make the file: " + e.getMessage();
		}
		items.put(++last, i);
		return String.valueOf(last);
	}

	@JavascriptInterface
	public synchronized String write(int of, String piece) {
		try {
			items.get(of).out.write(Base64.getDecoder().decode(piece));
			return "";
		} catch (IOException | RuntimeException e) {
			return "!The phone could not save it: " + e.getMessage();
		}
	}

	/** Ends the file: it appears in Downloads when it is whole and goes otherwise. */
	@JavascriptInterface
	public synchronized String close(int of, boolean whole) {
		Item i = items.get(of);
		if (i == null || i.out == null) return "";
		String wrong = "";
		try {
			i.out.close();
		} catch (IOException e) {
			whole = false;
			wrong = "!The phone could not save it: " + e.getMessage();
		}
		i.out = null;
		try {
			if (whole) {
				ContentValues v = new ContentValues();
				v.put(MediaStore.MediaColumns.IS_PENDING, 0);
				files().update(i.uri, v, null, null);
			} else {
				items.remove(of);
				files().delete(i.uri, null, null);
			}
		} catch (RuntimeException e) {
			return "!The phone could not save it: " + e.getMessage();
		}
		return wrong;
	}

	/** Opens a saved file in the app that the person has for it. */
	@JavascriptInterface
	public synchronized String show(int of) {
		Item i = items.get(of);
		if (i == null) return "!That file is not here any more.";
		try {
			app.startActivity(new Intent(Intent.ACTION_VIEW).setDataAndType(i.uri, i.type).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION));
			return "";
		} catch (RuntimeException e) {
			return "!No app on this phone opens it. It is in Downloads.";
		}
	}

	/** What was copied last, as text. Empty when there is nothing, or only a picture. */
	@JavascriptInterface
	public String paste() {
		try {
			if (Build.VERSION.SDK_INT >= 23) {
				ClipboardManager c = (ClipboardManager) app.getSystemService(Context.CLIPBOARD_SERVICE);
				ClipDescription d = c.getPrimaryClipDescription();
				ClipData clip = c.getPrimaryClip();
				if (d == null || clip == null || clip.getItemCount() == 0 || !d.hasMimeType(ClipDescription.MIMETYPE_TEXT_PLAIN)) return "";
				CharSequence t = clip.getItemAt(0).coerceToText(app);
				return t == null ? "" : t.toString();
			}
			@SuppressWarnings("deprecation")
			android.text.ClipboardManager old = (android.text.ClipboardManager) app.getSystemService(Context.CLIPBOARD_SERVICE);
			CharSequence t = old.getText();
			return t == null ? "" : t.toString();
		} catch (RuntimeException e) {
			return "";
		}
	}

	private ContentResolver files() {
		return app.getContentResolver();
	}
}
