package com.solvarixmods.solvarixsync.core;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.util.zip.CRC32;
import java.util.zip.DataFormatException;
import java.util.zip.Deflater;
import java.util.zip.Inflater;

/** Décodeur/encodeur PNG minimal sans dépendance (Java 8) : fonctionne sur toutes les versions de Minecraft. */
public final class Png {
	public final int w, h;
	/** Pixels ARGB (0xAARRGGBB), ligne par ligne. */
	public final int[] argb;

	public Png(int w, int h, int[] argb) { this.w = w; this.h = h; this.argb = argb; }

	private static int be32(byte[] d, int p) {
		return ((d[p] & 255) << 24) | ((d[p + 1] & 255) << 16) | ((d[p + 2] & 255) << 8) | (d[p + 3] & 255);
	}

	public static Png decode(byte[] d) throws IOException {
		if (d == null || d.length < 33 || (d[0] & 255) != 0x89 || d[1] != 'P' || d[2] != 'N' || d[3] != 'G') throw new IOException("Fichier PNG invalide.");
		int p = 8, w = 0, h = 0, depth = 0, ct = 0, il = 0;
		byte[] pal = null, trns = null;
		ByteArrayOutputStream idat = new ByteArrayOutputStream();
		while (p + 8 <= d.length) {
			int len = be32(d, p);
			String t = new String(d, p + 4, 4, "ISO-8859-1");
			int s = p + 8;
			if (len < 0 || s + len > d.length) throw new IOException("PNG tronqué.");
			if (t.equals("IHDR")) { w = be32(d, s); h = be32(d, s + 4); depth = d[s + 8] & 255; ct = d[s + 9] & 255; il = d[s + 12] & 255; }
			else if (t.equals("PLTE")) { pal = new byte[len]; System.arraycopy(d, s, pal, 0, len); }
			else if (t.equals("tRNS")) { trns = new byte[len]; System.arraycopy(d, s, trns, 0, len); }
			else if (t.equals("IDAT")) idat.write(d, s, len);
			else if (t.equals("IEND")) break;
			p = s + len + 4;
		}
		if (il != 0) throw new IOException("PNG entrelacé non pris en charge : réexporte-le sans entrelacement.");
		if (w <= 0 || h <= 0 || w > 2048 || h > 2048) throw new IOException("Dimensions de skin invalides (" + w + "x" + h + ").");
		int ch;
		switch (ct) { case 0: ch = 1; break; case 2: ch = 3; break; case 3: ch = 1; break; case 4: ch = 2; break; case 6: ch = 4; break; default: throw new IOException("Type de PNG non pris en charge."); }
		int bpp = ch * depth, row = (w * bpp + 7) / 8, step = Math.max(1, bpp / 8);
		byte[] raw = new byte[(row + 1) * h];
		Inflater inf = new Inflater();
		try {
			inf.setInput(idat.toByteArray());
			int off = 0;
			while (off < raw.length) {
				int n = inf.inflate(raw, off, raw.length - off);
				if (n == 0 && (inf.finished() || inf.needsInput() || inf.needsDictionary())) break;
				off += n;
			}
			if (off < raw.length) throw new IOException("PNG corrompu.");
		} catch (DataFormatException e) {
			throw new IOException("PNG corrompu.");
		} finally { inf.end(); }
		byte[] img = new byte[row * h];
		for (int y = 0; y < h; y++) {
			int f = raw[y * (row + 1)] & 255, so = y * (row + 1) + 1, o = y * row;
			for (int x = 0; x < row; x++) {
				int cur = raw[so + x] & 255;
				int a = x >= step ? img[o + x - step] & 255 : 0;
				int b = y > 0 ? img[o - row + x] & 255 : 0;
				int c = (x >= step && y > 0) ? img[o - row + x - step] & 255 : 0;
				int v;
				switch (f) {
					case 0: v = cur; break;
					case 1: v = cur + a; break;
					case 2: v = cur + b; break;
					case 3: v = cur + ((a + b) >> 1); break;
					case 4: { int pp = a + b - c, pa = Math.abs(pp - a), pb = Math.abs(pp - b), pc = Math.abs(pp - c); v = cur + ((pa <= pb && pa <= pc) ? a : (pb <= pc ? b : c)); break; }
					default: throw new IOException("PNG corrompu (filtre).");
				}
				img[o + x] = (byte) v;
			}
		}
		int[] out = new int[w * h];
		for (int y = 0; y < h; y++) {
			int o = y * row;
			for (int x = 0; x < w; x++) {
				int r, g, b, a = 255;
				switch (ct) {
					case 6: { int i = o + x * 4 * depth / 8; int s2 = depth / 8; r = img[i] & 255; g = img[i + s2] & 255; b = img[i + 2 * s2] & 255; a = img[i + 3 * s2] & 255; break; }
					case 2: { int s2 = depth / 8, i = o + x * 3 * s2; r = img[i] & 255; g = img[i + s2] & 255; b = img[i + 2 * s2] & 255; break; }
					case 4: { int s2 = depth / 8, i = o + x * 2 * s2; r = g = b = img[i] & 255; a = img[i + s2] & 255; break; }
					case 0: { int v = sample(img, o, x, depth); r = g = b = depth < 8 ? v * 255 / ((1 << depth) - 1) : v; break; }
					default: {
						int idx = sample(img, o, x, depth);
						if (pal == null || idx * 3 + 2 >= pal.length) throw new IOException("Palette PNG invalide.");
						r = pal[idx * 3] & 255; g = pal[idx * 3 + 1] & 255; b = pal[idx * 3 + 2] & 255;
						if (trns != null && idx < trns.length) a = trns[idx] & 255;
					}
				}
				out[y * w + x] = (a << 24) | (r << 16) | (g << 8) | b;
			}
		}
		return new Png(w, h, out);
	}

	/** Échantillon d'un canal unique (niveaux de gris / palette), profondeur 1 à 16 bits (16 -> octet de poids fort). */
	private static int sample(byte[] img, int rowOff, int x, int depth) {
		if (depth == 8) return img[rowOff + x] & 255;
		if (depth == 16) return img[rowOff + x * 2] & 255;
		int bit = x * depth, b = img[rowOff + (bit >> 3)] & 255;
		return (b >> (8 - depth - (bit & 7))) & ((1 << depth) - 1);
	}

	public byte[] encode() throws IOException {
		byte[] raw = new byte[(w * 4 + 1) * h];
		for (int y = 0; y < h; y++) {
			int o = y * (w * 4 + 1) + 1;
			for (int x = 0; x < w; x++) {
				int c = argb[y * w + x];
				raw[o++] = (byte) (c >> 16); raw[o++] = (byte) (c >> 8); raw[o++] = (byte) c; raw[o++] = (byte) (c >>> 24);
			}
		}
		Deflater df = new Deflater(9);
		df.setInput(raw); df.finish();
		ByteArrayOutputStream z = new ByteArrayOutputStream();
		byte[] buf = new byte[8192];
		while (!df.finished()) { int n = df.deflate(buf); z.write(buf, 0, n); }
		df.end();
		ByteArrayOutputStream out = new ByteArrayOutputStream();
		out.write(new byte[] {(byte) 0x89, 'P', 'N', 'G', 13, 10, 26, 10});
		byte[] ihdr = new byte[13];
		put32(ihdr, 0, w); put32(ihdr, 4, h); ihdr[8] = 8; ihdr[9] = 6;
		chunk(out, "IHDR", ihdr);
		chunk(out, "IDAT", z.toByteArray());
		chunk(out, "IEND", new byte[0]);
		return out.toByteArray();
	}

	private static void put32(byte[] b, int p, int v) { b[p] = (byte) (v >> 24); b[p + 1] = (byte) (v >> 16); b[p + 2] = (byte) (v >> 8); b[p + 3] = (byte) v; }

	private static void chunk(ByteArrayOutputStream o, String type, byte[] data) throws IOException {
		byte[] l = new byte[4]; put32(l, 0, data.length); o.write(l);
		byte[] t = type.getBytes("ISO-8859-1"); o.write(t); o.write(data);
		CRC32 c = new CRC32(); c.update(t); c.update(data);
		byte[] cr = new byte[4]; put32(cr, 0, (int) c.getValue()); o.write(cr);
	}
}
