package com.solvarixmods.solvarixsync;

import com.mojang.blaze3d.platform.NativeImage;
import com.solvarixmods.solvarixsync.core.CapeFiles;
import com.solvarixmods.solvarixsync.core.Png;
import com.solvarixmods.solvarixsync.core.SkinFiles;
import com.solvarixmods.solvarixsync.core.SkinOps;
import com.solvarixmods.solvarixsync.core.SxLink;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import net.minecraft.client.Minecraft;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.client.resources.DefaultPlayerSkin;
import net.minecraft.core.ClientAsset;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.player.PlayerModelType;
import net.minecraft.world.entity.player.PlayerSkin;
import java.util.function.Supplier;

/** Textures des skins et des capes de la bibliothèque + skin/cape équipés (appliqués au joueur local via mixin). Tout se passe sur le thread de rendu. */
public final class SkinRuntime {
	private SkinRuntime() {}

	private record Tex(Identifier id, DynamicTexture texture) {}

	private static final Map<String, Tex> TEX = new HashMap<>();
	private static final Set<String> BAD = new HashSet<>();
	private static final Map<String, Tex> CAPE_TEX = new HashMap<>();
	private static final Set<String> BAD_CAPE = new HashSet<>();
	private static int counter;
	private static volatile String equipped;
	/** null = cape du compte ; "-" = aucune ; sinon fichier de cape. */
	private static volatile String capeSel;
	private static Supplier<PlayerSkin> base;

	private static volatile Map<String, String> variants = new HashMap<>();

	public static String equipped() { return equipped; }

	public static String capeSel() { return capeSel; }

	/** Relit les modèles (classique/mince) depuis _skins.json ; à appeler après toute modification. */
	public static void refresh() {
		Map<String, String> v = SkinFiles.variants();
		for (String f : SkinFiles.list()) { // skin sans modèle connu (ex. copié à la main) : deviné d'après l'image
			if (v.containsKey(f)) continue;
			try { v.put(f, SkinOps.looksSlim(SkinOps.normalize(Png.decode(SkinFiles.read(f)))) ? "slim" : "classic"); } catch (Exception e) { v.put(f, "classic"); }
		}
		variants = v;
	}

	public static String variant(String file) { String v = variants.get(file); return v == null ? "classic" : v; }

	/** Relit le skin et la cape équipés (lancement du jeu, ou choix fait dans le launcher). */
	public static void reloadEquipped() {
		String s = SkinFiles.selected();
		equipped = s != null && SkinFiles.list().contains(s) ? s : null;
		refresh();
		reloadCape();
	}

	public static void reloadCape() { capeSel = CapeFiles.ready() ? CapeFiles.selected() : null; }

	public static void equip(String file) throws java.io.IOException {
		SkinFiles.setSelected(file, variant(file));
		equipped = file;
		refresh();
		SxLink.announceSkin(file, variant(file));
	}

	/** Choisit la cape : null = cape du compte, "-" = aucune, sinon fichier. Prévient le launcher (cape Mojang appliquée au compte, cape perso au prochain lancement). */
	public static void equipCape(String sel) throws java.io.IOException {
		CapeFiles.setSelected(sel);
		capeSel = sel;
		SxLink.announceCape(sel == null ? "+" : sel);
	}

	/** Un fichier a été remplacé / supprimé : libère sa texture. */
	public static void drop(String file) {
		Tex t = TEX.remove(file);
		BAD.remove(file);
		if (t != null) Minecraft.getInstance().getTextureManager().release(t.id());
		if (file.equals(equipped) && !SkinFiles.list().contains(file)) equipped = null;
		refresh();
	}

	private static Tex tex(String file) {
		Tex t = TEX.get(file);
		if (t != null || BAD.contains(file)) return t;
		try {
			Png p = SkinOps.normalize(Png.decode(SkinFiles.read(file)));
			int[] px = SkinOps.opaqueBase(p); // toutes les couches (veste, manches, pantalon, chapeau) sont conservées
			NativeImage img = new NativeImage(p.w, p.h, false);
			for (int y = 0; y < p.h; y++) for (int x = 0; x < p.w; x++) img.setPixel(x, y, px[y * p.w + x]);
			Identifier id = Identifier.fromNamespaceAndPath("solvarixsync", "skin/s" + (counter++));
			DynamicTexture dt = new DynamicTexture(() -> "solvarixsync:" + file, img);
			Minecraft.getInstance().getTextureManager().register(id, dt);
			t = new Tex(id, dt);
			TEX.put(file, t);
			return t;
		} catch (Throwable e) {
			System.err.println("[SolvarixSync] texture du skin " + file + " : " + e);
			e.printStackTrace();
			BAD.add(file);
			return null;
		}
	}

	private static boolean far(int a, int b) {
		return Math.abs((a >>> 24) - (b >>> 24)) > 8 || Math.abs((a >> 16 & 255) - (b >> 16 & 255)) > 8 || Math.abs((a >> 8 & 255) - (b >> 8 & 255)) > 8 || Math.abs((a & 255) - (b & 255)) > 8;
	}

	/** Une cape sans zone d'élytres (zone 22,0 -> 46,22 vide ou unie) : les ailes reprennent le dessin de la face extérieure de la cape, comme les capes officielles. */
	private static void wings(int[] px, int tw, int th, int s) {
		int x0 = 22 * s, w = 24 * s, h = 22 * s;
		if (th < h || tw < x0 + w) return;
		int first = px[x0];
		for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) if (far(px[y * tw + x0 + x], first)) return;
		long r = 0, g = 0, b = 0, n = 0;
		for (int y = 0; y < 16 * s; y++) for (int x = 0; x < 10 * s; x++) {
			int c = px[(s + y) * tw + s + x];
			if ((c >>> 24) == 0) continue;
			r += c >> 16 & 255; g += c >> 8 & 255; b += c & 255; n++;
		}
		if (n == 0) return;
		int avg = 0xFF000000 | (int) (r / n) << 16 | (int) (g / n) << 8 | (int) (b / n);
		for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) px[y * tw + x0 + x] = avg;
		for (int y = 0; y < 20 * s; y++) for (int x = 0; x < 10 * s; x++) {
			int c = px[(s + y * 16 / 20) * tw + s + x];
			px[(2 * s + y) * tw + 24 * s + x] = c;
			px[(2 * s + y) * tw + 36 * s + x] = c;
		}
	}

	/** Texture d'une cape : les formats 46x22 et 22x17 (et leurs versions HD) sont replacés dans une texture 64x32. */
	private static Tex capeTex(String file) {
		Tex t = CAPE_TEX.get(file);
		if (t != null || BAD_CAPE.contains(file)) return t;
		try {
			Png p = Png.decode(CapeFiles.read(file));
			int w = p.w, h = p.h, tw = w, th = h;
			int k = w / 22;
			if (k > 0 && w == 22 * k && h == 17 * k) { tw = 64 * k; th = 32 * k; }
			else {
				k = w / 46;
				if (k > 0 && w == 46 * k && h == 22 * k) { tw = 64 * k; th = 32 * k; }
			}
			NativeImage img = new NativeImage(tw, th, true);
			int[] px = new int[tw * th];
			for (int y = 0; y < th; y++) for (int x = 0; x < tw; x++) px[y * tw + x] = x < w && y < h ? p.argb[y * w + x] : 0;
			wings(px, tw, th, Math.max(1, tw / 64));
			for (int y = 0; y < th; y++) for (int x = 0; x < tw; x++) img.setPixel(x, y, px[y * tw + x]);
			Identifier id = Identifier.fromNamespaceAndPath("solvarixsync", "cape/c" + (counter++));
			DynamicTexture dt = new DynamicTexture(() -> "solvarixsync:cape:" + file, img);
			Minecraft.getInstance().getTextureManager().register(id, dt);
			t = new Tex(id, dt);
			CAPE_TEX.put(file, t);
			return t;
		} catch (Throwable e) {
			System.err.println("[SolvarixSync] texture de la cape " + file + " : " + e);
			BAD_CAPE.add(file);
			return null;
		}
	}

	private static PlayerSkin baseSkin() {
		Minecraft mc = Minecraft.getInstance();
		if (base == null) base = mc.getSkinManager().createLookup(mc.getGameProfile(), false);
		return base.get();
	}

	/** Skin complet pour l'aperçu 3D : `file` = skin de la bibliothèque (null = skin du compte), `cape` = null (cape du compte), "-" (aucune) ou fichier de cape. */
	public static PlayerSkin preview(String file, String cape) { return compose(baseSkin(), file, cape); }

	private static PlayerSkin compose(PlayerSkin from, String file, String cape) {
		ClientAsset.Texture body = from.body();
		PlayerModelType model = from.model();
		if (file != null) {
			Tex t = tex(file);
			if (t == null) return DefaultPlayerSkin.getDefaultSkin();
			body = new ClientAsset.ResourceTexture(t.id(), t.id());
			model = "slim".equals(variant(file)) ? PlayerModelType.SLIM : PlayerModelType.WIDE;
		}
		ClientAsset.Texture capeT = from.cape(), elytraT = from.elytra();
		if ("-".equals(cape)) {
			capeT = null;
			elytraT = null;
		} else if (cape != null) {
			Tex c = capeTex(cape);
			if (c != null) {
				capeT = new ClientAsset.ResourceTexture(c.id(), c.id());
				elytraT = capeT;
			}
		}
		return PlayerSkin.insecure(body, capeT, elytraT, model);
	}

	/** Appelé par le mixin : remplace le skin/la cape du joueur local par ceux choisis dans le menu (null = ne rien changer). */
	public static PlayerSkin overrideLocal(PlayerSkin original) {
		String e = SkinFiles.ready() ? equipped : null;
		if (e != null && tex(e) == null) e = null;
		String c = capeSel;
		if (e == null && c == null) return null;
		return compose(original, e, c);
	}

	// ---- aperçu 3D : corps + cape dans UNE seule texture (une seule passe de rendu => corps et cape visibles ensemble, cape correctement cachée par le corps) ----

	private static final java.util.LinkedHashMap<String, Tex> COMBO = new java.util.LinkedHashMap<>();
	private static final Set<String> BAD_COMBO = new HashSet<>();

	public static Identifier skinTexId(String file) { Tex t = tex(file); return t == null ? null : t.id(); }

	public static Identifier capeTexId(String file) { Tex t = capeTex(file); return t == null ? null : t.id(); }

	/** Texture du compte pour une cape "+" (null si le compte n'a pas de cape). */
	public static Identifier accountCapeId() { PlayerSkin b = baseSkin(); return b.cape() == null ? null : b.cape().texturePath(); }

	public static Identifier faceIdOf(String file) { return file == null ? baseSkin().body().texturePath() : skinTexId(file); }

	private static NativeImage pixelsOf(Identifier id) {
		for (Tex t : TEX.values()) if (t.id().equals(id)) return t.texture().getPixels();
		for (Tex t : CAPE_TEX.values()) if (t.id().equals(id)) return t.texture().getPixels();
		try {
			if (Minecraft.getInstance().getTextureManager().getTexture(id) instanceof DynamicTexture d && d.getPixels() != null) return d.getPixels();
		} catch (Throwable ignored) { }
		return null;
	}

	/** Lit une texture du jeu (skins par défaut Steve/Alex...) dans les ressources ; l'appelant doit fermer l'image. */
	private static NativeImage resourceImage(Identifier id) {
		try (java.io.InputStream in = Minecraft.getInstance().getResourceManager().getResource(id).orElseThrow().open()) { return NativeImage.read(in); }
		catch (Throwable e) { return null; }
	}

	private static void paste(NativeImage src, NativeImage dst, int dx, int dy, int dw, int dh) {
		int sw = src.getWidth(), sh = src.getHeight();
		for (int y = 0; y < dh; y++) for (int x = 0; x < dw; x++) dst.setPixel(dx + x, dy + y, src.getPixel(Math.min(sw - 1, x * sw / dw), Math.min(sh - 1, y * sh / dh)));
	}

	/** Texture « corps + cape » (64 x 96 : corps en haut, cape dessous) ; null si une des deux images est illisible. */
	public static Identifier combo(PlayerSkin s) {
		if (s.cape() == null) return null;
		Identifier bid = s.body().texturePath(), cid = s.cape().texturePath();
		String key = bid + "|" + cid;
		Tex t = COMBO.get(key);
		if (t != null) return t.id();
		if (BAD_COMBO.contains(key)) return null;
		NativeImage b = pixelsOf(bid), c = pixelsOf(cid);
		boolean ownB = false, ownC = false;
		if (b == null) { b = resourceImage(bid); ownB = b != null; }
		if (c == null) { c = resourceImage(cid); ownC = c != null; }
		try {
			if (b == null || c == null) { BAD_COMBO.add(key); return null; }
			int k = Math.max(1, Math.max(b.getWidth() / 64, c.getWidth() / 64));
			NativeImage out = new NativeImage(64 * k, 96 * k, true);
			paste(b, out, 0, 0, 64 * k, 64 * k);
			paste(c, out, 0, 64 * k, 64 * k, 32 * k);
			Identifier id = Identifier.fromNamespaceAndPath("solvarixsync", "combo/m" + (counter++));
			Minecraft.getInstance().getTextureManager().register(id, new DynamicTexture(() -> "solvarixsync:combo", out));
			COMBO.put(key, new Tex(id, null));
			while (COMBO.size() > 24) {
				String first = COMBO.keySet().iterator().next();
				Tex old = COMBO.remove(first);
				Minecraft.getInstance().getTextureManager().release(old.id());
			}
			return id;
		} catch (Throwable e) {
			System.err.println("[SolvarixSync] aperçu corps+cape : " + e);
			BAD_COMBO.add(key);
			return null;
		} finally {
			if (ownB) b.close();
			if (ownC) c.close();
		}
	}
}