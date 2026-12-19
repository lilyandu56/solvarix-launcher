package com.solvarixmods.solvarixsync;

import com.mojang.blaze3d.platform.NativeImage;
import java.awt.image.BufferedImage;
import java.net.URL;
import java.net.URLConnection;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.resources.Identifier;

/** Image distante (pochette ou logo du site) : telechargee hors du fil de rendu, recadree en carre, puis transformee en texture sur le fil de rendu. */
final class MusicCover {
	/** Pochette de l'album en cours (64x64). */
	static final MusicCover COVER = new MusicCover(64, "c");
	/** Logo du site d'ou vient le son (32x32). */
	static final MusicCover LOGO = new MusicCover(32, "l");
	static final int N = COVER.n;

	final int n;
	private final String prefix;
	private volatile String wanted = "";
	private volatile String loaded = "";
	private volatile int[] pixels;
	private String shown = "";
	private Identifier id;
	private int counter;

	private MusicCover(int n, String prefix) { this.n = n; this.prefix = prefix; }

	static void want(String url) { COVER.request(url); }
	static Identifier texture() { return COVER.tex(); }

	/** Demande l'image de cette adresse (rien si c'est deja la bonne). */
	void request(String url) {
		final String u = url == null ? "" : url;
		if (u.equals(wanted)) return;
		wanted = u;
		if (u.isEmpty()) return;
		Thread t = new Thread(() -> {
			try {
				URLConnection c = new URL(u).openConnection();
				c.setConnectTimeout(5000);
				c.setReadTimeout(8000);
				c.setRequestProperty("User-Agent", "SolvarixSync");
				BufferedImage src;
				try (java.io.InputStream in = c.getInputStream()) { src = javax.imageio.ImageIO.read(in); }
				if (src == null) return;
				int sw = src.getWidth(), sh = src.getHeight(), side = Math.min(sw, sh), ox = (sw - side) / 2, oy = (sh - side) / 2;
				int[] px = new int[n * n];
				for (int y = 0; y < n; y++) for (int x = 0; x < n; x++) {
					int argb = src.getRGB(ox + x * side / n, oy + y * side / n);
					int a = argb >>> 24;
					px[y * n + x] = a == 255 ? 0xFF000000 | argb : (a == 0 ? 0 : argb);
				}
				if (u.equals(wanted)) { pixels = px; loaded = u; }
			} catch (Throwable ignored) { }
		}, "SolvarixSync-img");
		t.setDaemon(true);
		t.start();
	}

	/** Texture de l'image (fil de rendu uniquement), ou null si aucune n'est prete. */
	Identifier tex() {
		int[] px = pixels;
		String l = loaded;
		if (px == null || l.isEmpty() || !l.equals(wanted)) return l.equals(shown) ? id : null;
		if (!l.equals(shown)) {
			try {
				NativeImage img = new NativeImage(n, n, false);
				for (int y = 0; y < n; y++) for (int x = 0; x < n; x++) img.setPixel(x, y, px[y * n + x]);
				Identifier nid = Identifier.fromNamespaceAndPath("solvarixsync", "music/" + prefix + (counter++));
				Minecraft.getInstance().getTextureManager().register(nid, new DynamicTexture(() -> "solvarixsync:" + prefix, img));
				if (id != null) Minecraft.getInstance().getTextureManager().release(id);
				id = nid;
				shown = l;
			} catch (Throwable e) { shown = l; id = null; }
		}
		return id;
	}
}