package com.solvarixmods.solvarixsync.core;

import java.io.IOException;

/** Traitement des skins : ancien format 64x32 -> 64x64, base opaque, détection du modèle fin (slim). Toutes les couches sont conservées. */
public final class SkinOps {
	private SkinOps() {}

	/** Retourne une image carrée (64x64, 128x128...) ; convertit l'ancien format 64x32 en recopiant/miroitant les membres. */
	public static Png normalize(Png in) throws IOException {
		if (in.w < 64 || in.w % 64 != 0) throw new IOException("Skin invalide : " + in.w + "x" + in.h + " (64x64 ou 64x32 attendu).");
		if (in.w == in.h) return in;
		if (in.w != in.h * 2) throw new IOException("Skin invalide : " + in.w + "x" + in.h + " (64x64 ou 64x32 attendu).");
		int k = in.w / 64, n = in.w;
		int[] o = new int[n * n];
		System.arraycopy(in.argb, 0, o, 0, in.argb.length);
		int[][] r = {
			{4, 16, 16, 32, 4, 4}, {8, 16, 16, 32, 4, 4}, {0, 20, 24, 32, 4, 12}, {4, 20, 16, 32, 4, 12},
			{8, 20, 8, 32, 4, 12}, {12, 20, 16, 32, 4, 12}, {44, 16, -8, 32, 4, 4}, {48, 16, -8, 32, 4, 4},
			{40, 20, 0, 32, 4, 12}, {44, 20, -8, 32, 4, 12}, {48, 20, -16, 32, 4, 12}, {52, 20, -8, 32, 4, 12}};
		for (int[] c : r) {
			int sx = c[0] * k, sy = c[1] * k, dx = sx + c[2] * k, dy = sy + c[3] * k, w = c[4] * k, h = c[5] * k;
			for (int y = 0; y < h; y++)
				for (int x = 0; x < w; x++) o[(dy + y) * n + dx + (w - 1 - x)] = in.argb[(sy + y) * in.w + sx + x];
		}
		return new Png(n, n, o);
	}

	/** Rend opaques les zones de base du corps (comme Minecraft) ; les couches externes (veste, manches, pantalon, chapeau) restent intactes. */
	public static int[] opaqueBase(Png p) {
		int[] o = p.argb.clone();
		int k = p.w / 64;
		int[][] z = {{0, 0, 32, 16}, {0, 16, 64, 32}, {16, 48, 48, 64}};
		for (int[] a : z)
			for (int y = a[1] * k; y < a[3] * k && y < p.h; y++)
				for (int x = a[0] * k; x < a[2] * k; x++) o[y * p.w + x] |= 0xFF000000;
		return o;
	}

	/** Heuristique : un skin Alex (bras fins) a les colonnes 54-55 du bras droit transparentes. */
	public static boolean looksSlim(Png p) {
		if (p.w != p.h) return false;
		int k = p.w / 64;
		for (int y = 20 * k; y < 32 * k; y++)
			for (int x = 54 * k; x < 56 * k; x++)
				if ((p.argb[y * p.w + x] >>> 24) != 0) return false;
		return true;
	}
}
