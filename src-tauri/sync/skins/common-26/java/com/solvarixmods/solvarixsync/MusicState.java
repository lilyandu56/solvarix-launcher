package com.solvarixmods.solvarixsync;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.solvarixmods.solvarixsync.core.SxLink;
import java.util.ArrayList;
import java.util.List;

/** Etat de la musique (Spotify / Deezer) recu du launcher : ligne « music {json} ». Les commandes partent en « music commande ». */
public final class MusicState {
	private MusicState() {}

	static final class Playlist {
		final String id, name;
		Playlist(String id, String name) { this.id = id; this.name = name; }
	}

	static volatile String src = "spotify", title = "", artist = "", album = "", cover = "", msg = "", device = "", site = "", logo = "";
	static volatile boolean live, smtc, playing, spLinked, dzLinked, spConf, dzConf, linking, received;
	static volatile int pos, dur, vol = 50;
	static volatile List<Playlist> playlists = new ArrayList<Playlist>();
	static volatile long at, lastAsk;

	private static String str(JsonObject o, String k) {
		JsonElement e = o.get(k);
		return e == null || e.isJsonNull() ? "" : e.getAsString();
	}

	private static int num(JsonObject o, String k, int d) {
		JsonElement e = o.get(k);
		try { return e == null || e.isJsonNull() ? d : e.getAsInt(); } catch (Exception x) { return d; }
	}

	private static boolean flag(JsonObject o, String k) {
		JsonElement e = o.get(k);
		try { return e != null && !e.isJsonNull() && e.getAsBoolean(); } catch (Exception x) { return false; }
	}

	/** Appele depuis le fil de liaison : un seul objet JSON par ligne. */
	static void update(String json) {
		try {
			JsonObject o = JsonParser.parseString(json).getAsJsonObject();
			src = "deezer".equals(str(o, "src")) ? "deezer" : "spotify";
			title = str(o, "title");
			artist = str(o, "artist");
			album = str(o, "album");
			cover = str(o, "cover");
			site = str(o, "site");
			logo = str(o, "logo");
			live = flag(o, "live");
			smtc = "smtc".equals(str(o, "mode"));
			msg = str(o, "msg");
			device = str(o, "device");
			playing = flag(o, "playing");
			pos = num(o, "pos", 0);
			dur = num(o, "dur", 0);
			vol = Math.max(0, Math.min(100, num(o, "vol", vol)));
			linking = flag(o, "linking");
			JsonObject sp = o.has("spotify") ? o.getAsJsonObject("spotify") : new JsonObject();
			JsonObject dz = o.has("deezer") ? o.getAsJsonObject("deezer") : new JsonObject();
			spLinked = flag(sp, "linked"); spConf = flag(sp, "configured");
			dzLinked = flag(dz, "linked"); dzConf = flag(dz, "configured");
			List<Playlist> pl = new ArrayList<Playlist>();
			if (o.has("playlists") && o.get("playlists").isJsonArray()) {
				JsonArray a = o.getAsJsonArray("playlists");
				for (JsonElement e : a) {
					JsonObject p = e.getAsJsonObject();
					pl.add(new Playlist(str(p, "id"), str(p, "name")));
				}
			}
			playlists = pl;
			at = System.currentTimeMillis();
			received = true;
		} catch (Exception ignored) { }
	}

	public static void ask() { lastAsk = System.currentTimeMillis(); SxLink.send("music state"); }

	/** Redemande l'etat au plus toutes les `ms` millisecondes. */
	public static void poll(long ms) { if (System.currentTimeMillis() - lastAsk > ms) ask(); }

	static void cmd(String c) {
		boolean tog = "toggle".equals(c);
		if (tog) { pos = livePos(); playing = !playing; at = System.currentTimeMillis(); } // reponse immediate ; le launcher confirme ensuite
		// pendant que le launcher attend le vrai etat du lecteur, on ne redemande pas (sinon un etat perime ecrase l'affichage)
		if (tog || "next".equals(c) || "prev".equals(c)) lastAsk = System.currentTimeMillis() + 1500;
		SxLink.send("music " + c);
	}

	static String srcName() { return !site.isEmpty() ? site : "deezer".equals(src) ? "Deezer" : "Spotify"; }

	static boolean linkedNow() { return "deezer".equals(src) ? dzLinked : spLinked; }

	static boolean configuredNow() { return "deezer".equals(src) ? dzConf : spConf; }

	/** Position courante en secondes (interpolee entre deux mises a jour quand la lecture est en cours). */
	static int livePos() {
		int p = pos + (playing ? (int) ((System.currentTimeMillis() - at) / 1000) : 0);
		return dur > 0 ? Math.min(p, dur) : p;
	}

	static String time(int s) { return (s / 60) + ":" + (s % 60 < 10 ? "0" : "") + (s % 60); }

	/** Version courte pour le menu Echap : titre en cours, sinon vide. */
	public static String miniLine() {
		if (!linkedNow() || title.isEmpty()) return "";
		return (playing ? "" : "(pause) ") + title + (artist.isEmpty() ? "" : " - " + artist);
	}
}
