package com.solvarixmods.solvarixsync.core;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.OutputStreamWriter;
import java.io.PrintWriter;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

/**
 * Liaison avec SolvarixLauncher (socket local, propriété JVM solvarix.sync.port), commune à toutes les versions/loaders.
 * Reçoit : reload | msg TEXTE | skinsdir CHEMIN | skin VARIANTE FICHIER. Envoie : hello N | ready N | bye | skin VARIANTE FICHIER.
 */
public final class SxLink {
	private SxLink() {}

	public interface Handler { void onLine(String line); }

	private static volatile PrintWriter out;

	public static boolean linked() { return out != null; }

	/** Fonctions payantes debloquees dans la Boutique du launcher (ligne « perm M S » : lecteur de musique, vestiaire de skins). */
	/** Extras « fun » (ligne « perm M S SNEIGE GUIRLANDE TABLEAU ») : neige, guirlande, tableau de bord. */
	public static volatile boolean permMusic, permSkins, permSnow, permLights, permDash;
	/** Effets de saison (indicateurs 6 a 11 de la ligne « perm ») : feuilles, chauves-souris, toiles, petales, lucioles, coeurs. Le launcher n'envoie « 1 » que pendant la saison. */
	public static volatile boolean permLeaves, permBats, permWebs, permPetals, permFireflies, permHearts, permConfetti;

	public static void send(String s) {
		PrintWriter o = out;
		if (o != null) { o.println(s.replace('\n', ' ')); o.flush(); }
	}

	/** Démarre la liaison si le launcher a fourni un port ; sinon ne fait rien. `mods` = nombre de mods chargés. */
	public static void start(final int mods, final Handler h) {
		String p = System.getProperty("solvarix.sync.port");
		if (p == null) return;
		final int port;
		try { port = Integer.parseInt(p.trim()); } catch (NumberFormatException e) { return; }
		Thread t = new Thread(new Runnable() { public void run() { loop(port, mods, h); } }, "SolvarixSync");
		t.setDaemon(true);
		t.start();
	}

	/** Vrai pendant qu'un telephone Solvarix regarde l'ecran du PC (signal du launcher). */
	public static volatile boolean mobile = false;

	private static void loop(int port, int mods, Handler h) {
		try (Socket s = new Socket("127.0.0.1", port)) {
			out = new PrintWriter(new OutputStreamWriter(s.getOutputStream(), StandardCharsets.UTF_8), true);
			BufferedReader r = new BufferedReader(new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8));
			send("hello " + mods);
			String l;
			while ((l = r.readLine()) != null) {
				if (l.startsWith("skinsdir ")) SkinFiles.setDir(l.substring(9).trim());
				if (l.startsWith("capesdir ")) CapeFiles.setDir(l.substring(9).trim());
					if (l.startsWith("mobile ")) mobile = "1".equals(l.substring(7).trim());
				if (l.startsWith("perm ")) { String[] pp = l.substring(5).trim().split(" "); permMusic = pp.length > 0 && "1".equals(pp[0]); permSkins = pp.length > 1 && "1".equals(pp[1]); permSnow = pp.length > 2 && "1".equals(pp[2]); permLights = pp.length > 3 && "1".equals(pp[3]); permDash = pp.length > 4 && "1".equals(pp[4]); permLeaves = pp.length > 5 && "1".equals(pp[5]); permBats = pp.length > 6 && "1".equals(pp[6]); permWebs = pp.length > 7 && "1".equals(pp[7]); permPetals = pp.length > 8 && "1".equals(pp[8]); permFireflies = pp.length > 9 && "1".equals(pp[9]); permHearts = pp.length > 10 && "1".equals(pp[10]); permConfetti = pp.length > 11 && "1".equals(pp[11]); }
				try { h.onLine(l); } catch (Throwable ignored) { }
			}
		} catch (Exception e) {
		} finally { out = null; permMusic = false; permSkins = false; permSnow = false; permLights = false; permDash = false; permLeaves = false; permBats = false; permWebs = false; permPetals = false; permFireflies = false; permHearts = false; permConfetti = false; }
	}

	/** Annonce au launcher le skin équipé (il le met à jour dans son interface et l'applique au compte Microsoft). */
	public static void announceSkin(String file, String variant) {
		send("skin " + ("slim".equals(variant) ? "slim" : "classic") + " " + file);
	}

	/** Découpe « skin VARIANTE FICHIER » -> {variante, fichier} ou null. */
	public static String[] parseSkin(String line) {
		if (!line.startsWith("skin ")) return null;
		String r = line.substring(5).trim();
		int i = r.indexOf(' ');
		return i < 0 ? null : new String[] {r.substring(0, i), r.substring(i + 1).trim()};
	}
	public static void announceCape(String sel) { send("cape " + sel); }
}
