package com.solvarixmods.solvarixsync.core;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.net.URLEncoder;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Récupère un skin par pseudo, UUID ou lien .png. API publiques gratuites : Mojang (officiel) puis minotar.net en secours. */
public final class SkinLookup {
	private SkinLookup() {}

	public static final class Result {
		public final String name; public final byte[] png; public final String variant;
		Result(String name, byte[] png, String variant) { this.name = name; this.png = png; this.variant = variant; }
	}

	private static final Pattern NAME = Pattern.compile("^[A-Za-z0-9_]{1,16}$");
	private static final Pattern UUID_RE = Pattern.compile("^[0-9a-fA-F]{32}$|^[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}$");

	public static Result fetch(String query) throws IOException {
		String q = query == null ? "" : query.trim();
		if (q.isEmpty()) throw new IOException("Entre un pseudo, un UUID ou un lien .png.");
		if (q.regionMatches(true, 0, "http://", 0, 7) || q.regionMatches(true, 0, "https://", 0, 8)) {
			String u = q.startsWith("http://") ? "https://" + q.substring(7) : q;
			String n = u.substring(u.lastIndexOf('/') + 1);
			int c = n.indexOf('?'); if (c >= 0) n = n.substring(0, c);
			return new Result(n.isEmpty() ? "skin" : n, get(u, 2_000_000), null);
		}
		if (UUID_RE.matcher(q).matches()) return byId(q.replace("-", ""), null);
		if (!NAME.matcher(q).matches()) throw new IOException("Pseudo invalide (3-16 caractères : lettres, chiffres, _).");
		String id = null;
		try {
			String j = new String(get("https://api.mojang.com/users/profiles/minecraft/" + URLEncoder.encode(q, "UTF-8"), 20000), StandardCharsets.UTF_8);
			Matcher m = Pattern.compile("\"id\"\\s*:\\s*\"([0-9a-fA-F]{32})\"").matcher(j);
			if (m.find()) id = m.group(1);
		} catch (NotFound e) {
			throw new IOException("Joueur introuvable : " + q);
		} catch (IOException e) { /* Mojang indisponible / limité : secours ci-dessous */ }
		if (id != null) {
			try { return byId(id, q); } catch (IOException e) { /* secours */ }
		}
		try {
			return new Result(q, get("https://minotar.net/skin/" + q, 2_000_000), null);
		} catch (NotFound e) { throw new IOException("Joueur introuvable : " + q); }
	}

	private static Result byId(String id, String fallbackName) throws IOException {
		String j = new String(get("https://sessionserver.mojang.com/session/minecraft/profile/" + id, 200000), StandardCharsets.UTF_8);
		Matcher m = Pattern.compile("\"value\"\\s*:\\s*\"([A-Za-z0-9+/=]+)\"").matcher(j);
		if (!m.find()) throw new IOException("Profil sans skin.");
		String tex = new String(Base64.getDecoder().decode(m.group(1)), StandardCharsets.UTF_8);
		Matcher s = Pattern.compile("\"SKIN\"\\s*:\\s*\\{([^}]*(\\{[^}]*\\})?[^}]*)\\}").matcher(tex);
		if (!s.find()) throw new IOException("Ce joueur utilise un skin par défaut.");
		String body = s.group(1);
		Matcher u = Pattern.compile("\"url\"\\s*:\\s*\"([^\"]+)\"").matcher(body);
		if (!u.find()) throw new IOException("Skin introuvable.");
		String url = u.group(1).replace("http://", "https://");
		String host = new URL(url).getHost();
		if (!host.equals("textures.minecraft.net") && !host.endsWith(".minecraft.net")) throw new IOException("Source de skin non fiable.");
		String variant = Pattern.compile("\"model\"\\s*:\\s*\"slim\"").matcher(body).find() ? "slim" : "classic";
		Matcher nm = Pattern.compile("\"name\"\\s*:\\s*\"([^\"]+)\"").matcher(j);
		String name = fallbackName != null ? fallbackName : (nm.find() ? nm.group(1) : id.substring(0, 8));
		return new Result(name, get(url, 2_000_000), variant);
	}

	private static final class NotFound extends IOException { NotFound() { super("404"); } }

	private static byte[] get(String url, int max) throws IOException {
		HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
		c.setConnectTimeout(8000); c.setReadTimeout(10000);
		c.setRequestProperty("User-Agent", "SolvarixSync/1.0");
		int code = c.getResponseCode();
		if (code == 404 || code == 204) throw new NotFound();
		if (code == 429) throw new IOException("Trop de requêtes, réessaie dans une minute.");
		if (code / 100 != 2) throw new IOException("Erreur serveur (" + code + ").");
		try (InputStream in = c.getInputStream()) {
			ByteArrayOutputStream o = new ByteArrayOutputStream();
			byte[] b = new byte[8192]; int n;
			while ((n = in.read(b)) > 0) { o.write(b, 0, n); if (o.size() > max) throw new IOException("Fichier trop gros."); }
			return o.toByteArray();
		}
	}
}
