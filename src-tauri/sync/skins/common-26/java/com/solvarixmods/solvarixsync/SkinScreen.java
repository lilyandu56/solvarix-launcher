package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.CapeFiles;
import com.solvarixmods.solvarixsync.core.SkinFiles;
import com.solvarixmods.solvarixsync.core.SkinLookup;
import com.solvarixmods.solvarixsync.core.SxLink;
import java.io.IOException;
import net.minecraft.ChatFormatting;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.options.SkinCustomizationScreen;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.Identifier;

/**
 * Vestiaire dans le menu du jeu, sur le modèle du « Dressing Room » de Minecraft Bedrock :
 * onglets Skins / Capes à gauche, grande vue 3D déplaçable au centre (skin + cape ensemble), grille de vignettes à droite.
 * Sur un écran étroit : onglets en haut, vue 3D, bande de vignettes en dessous. Recherche par pseudo et import PNG pour les skins.
 */
public class SkinScreen extends Screen {
	private static final int CS = 28, CH = 44, GAP = 4, SB = 38;

	private final Screen parent;
	private List<String> files = new ArrayList<>();
	private List<String> capes = new ArrayList<>(); // "+" = cape du compte, "-" = aucune, sinon fichier
	private int index, capeIndex, tab, gridPage, gridPages, by;
	private boolean indexInit, capeInit, followSel = true, elytraView;
	private String search = "";
	private String status = "";
	private int statusColor = 0xFFFFFFFF;
	private volatile boolean busy;
	private int bh = 150, bw = 100, pcx, gx, gy, gw, gh, tabX, tabY, tabW, labelY;
	private boolean wide;
	/** Vestiaire « Bedrock » (rang de personnages) par defaut ; « Modifier le personnage » ouvre la gestion (import, recherche, modele, couches). */
	private boolean manage;
	private int xc, cyTop, csz;
	private boolean carousel() { return wide && tab == 0 && !manage && !files.isEmpty(); }
	private SkinView main;
	private final List<int[]> cards = new ArrayList<>(); // x, y, index

	public SkinScreen(Screen parent) {
		super(Component.literal("Vestiaire"));
		this.parent = parent;
	}

	private static List<String> unique(List<String> all) { return unique(all, SkinRuntime.equipped()); }

	/** Un seul exemplaire par image identique ; `keep` (skin équipé ou ajouté) est celui qui reste. Aucun fichier supprimé. */
	private static List<String> unique(List<String> all, String keep) {
		java.util.Map<String, String> seen = new java.util.HashMap<>();
		for (String f : all) {
			String key;
			try { var p = com.solvarixmods.solvarixsync.core.SkinOps.normalize(com.solvarixmods.solvarixsync.core.Png.decode(SkinFiles.read(f))); key = SkinRuntime.variant(f) + java.util.Arrays.hashCode(java.util.Arrays.stream(p.argb).map(c -> (c >>> 24) == 0 ? 0 : c).toArray()); } catch (Exception e) { key = f; }
			if (f.equals(keep) || !seen.containsKey(key)) seen.put(key, f);
		}
		List<String> out = new ArrayList<>(all);
		out.retainAll(new java.util.HashSet<>(seen.values()));
		return out;
	}

	private int count() { return tab == 0 ? files.size() : capes.size(); }

	private int cur() { return tab == 0 ? index : capeIndex; }

	private void select(int i) {
		if (tab == 0) index = i; else capeIndex = i;
		rebuildWidgets();
	}

	private void move(int d) {
		int n = count();
		if (n < 2) return;
		select((cur() + n + d) % n);
	}

	private String capeLabel(String c) {
		if ("+".equals(c)) return "Cape du compte";
		if ("-".equals(c)) return "Aucune cape";
		return CapeFiles.label(c);
	}

	private String curCape() { String s = SkinRuntime.capeSel(); return s == null ? "+" : s; }

	private SkinView view(int w, int h, String file, String cape, float rotY) {
		SkinView v = new SkinView(w, h, minecraft.getEntityModels(), () -> SkinRuntime.preview(file, cape), rotY, false);
		v.wings = elytraView;
		return v;
	}

	/** Répartit des widgets sur une ligne centrée ; ils se resserrent si l'écran est étroit. */
	private void row(int y, AbstractWidget... ws) { rowIn(width / 2, Math.min(width - 12, 380), y, ws); }

	private void rowIn(int center, int avail, int y, AbstractWidget... ws) {
		int gap = 4, g = gap * (ws.length - 1), total = g;
		for (AbstractWidget w : ws) total += w.getWidth();
		float k = total > avail ? (float) (avail - g) / (total - g) : 1f;
		int sum = g;
		for (AbstractWidget w : ws) { w.setWidth(Math.max(24, Math.round(w.getWidth() * k))); sum += w.getWidth(); }
		int x = center - sum / 2;
		for (AbstractWidget w : ws) { w.setX(x); w.setY(y); x += w.getWidth() + gap; addRenderableWidget(w); }
	}

	/** Bascule d'aperçu Cape / Élytres (comme sur NameMC). */
	private BButton[] wingToggle() {
		BButton c = (BButton) btn("Cape", 60, b -> { elytraView = false; rebuildWidgets(); }), e = (BButton) btn("Élytres", 70, b -> { elytraView = true; rebuildWidgets(); });
		c.selected = () -> !elytraView;
		e.selected = () -> elytraView;
		return new BButton[] {c, e};
	}

	private Button btn(String label, int w, Button.OnPress p) {
		return new BButton(label, w, label.startsWith("Équiper") || label.startsWith("Cape équipée"), p);
	}

	private Button at(Button b, int x, int y) { b.setX(x); b.setY(y); addRenderableWidget(b); return b; }

	@Override
	protected void init() {
		files = unique(SkinFiles.list());
		if (!indexInit) {
			indexInit = true;
			String e = SkinRuntime.equipped();
			index = e != null && files.contains(e) ? files.indexOf(e) : 0;
		}
		if (index >= files.size()) index = files.size() - 1;
		if (index < 0) index = 0;
		capes = new ArrayList<>();
		capes.add("+");
		capes.add("-");
		if (CapeFiles.ready()) capes.addAll(CapeFiles.list());
		if (!capeInit) {
			capeInit = true;
			capeIndex = Math.max(0, capes.indexOf(curCape()));
		}
		if (capeIndex >= capes.size()) capeIndex = 0;
		SkinRuntime.refresh();
		cards.clear();

		boolean skins = tab == 0;
		int n = count();
		wide = width >= 420 && height >= 190;
		BButton back = (BButton) at(btn("<", 20, b -> { if (manage && wide && tab == 0) { manage = false; rebuildWidgets(); } else onClose(); }), 4, 5);
		back.flat = true;
		String mainFile = skins ? (files.isEmpty() ? null : files.get(index)) : SkinRuntime.equipped();
		String mainCape = skins ? SkinRuntime.capeSel() : capes.get(capeIndex);
		if (carousel()) initCarousel(n);
		else if (wide) initWide(skins, n, mainFile, mainCape);
		else initNarrow(skins, n, mainFile, mainCape);
	}

	/** Dressing Room de Bedrock : cinq personnages en rang (celui du milieu un peu plus grand), fleches de chaque cote, barre noire « personnage actuel » et boutons en bas. */
	private void initCarousel(int n) {
		tabBtn(0, 5, 40);
		tabBtn(1, 5, 74);
		int x0 = SB + 2, cw = width - x0;
		xc = x0 + cw / 2;
		pcx = xc;
		by = height - 64;
		int top = 40, room = by - 10 - top;
		csz = Math.max(56, Math.min(room, (int) (height * 0.46f)));
		cyTop = top + (room - csz) / 2;
		int small = Math.round(csz * 0.9f);
		List<int[]> sel = new ArrayList<>();                         // {decalage, indice}
		java.util.Set<Integer> seen = new java.util.HashSet<>();
		for (int o : new int[] {0, 1, -1, 2, -2}) { int i = ((index + o) % n + n) % n; if (seen.add(i)) sel.add(new int[] {o, i}); }
		sel.sort((a, b) -> Integer.compare(Math.abs(b[0]), Math.abs(a[0])));   // les plus loin d'abord, celui du milieu par-dessus
		for (int[] s : sel) {
			final int o = s[0], i = s[1], size = o == 0 ? csz : small;
			final String file = files.get(i);
			int off = Math.round((Math.abs(o) == 1 ? 0.2f : Math.abs(o) == 2 ? 0.295f : 0f) * cw) * Integer.signum(o);
			SkinView v = o == 0 ? view(size, size, file, SkinRuntime.capeSel(), 12f)
				: new SkinView(size, size, minecraft.getEntityModels(), () -> SkinRuntime.preview(file, SkinRuntime.capeSel()), 12f, true);
			v.setX(xc + off - size / 2);
			v.setY(cyTop + csz - size);
			addRenderableWidget(v);
			if (o == 0) main = v;
			else addRenderableWidget(new Hit(v.getX(), v.getY(), size, size, b -> select(i)));
		}
		if (n > 1) {
			int ay = cyTop + csz / 2 - 11, ao = Math.round(0.102f * cw);
			at(btn("<", 22, b -> move(-1)), xc - ao - 11, ay).setHeight(22);
			at(btn(">", 22, b -> move(1)), xc + ao - 11, ay).setHeight(22);
		}
		boolean eq = files.get(index).equals(SkinRuntime.equipped());
		int lw = Math.max(190, Math.min(340, cw * 40 / 100)), lx = xc - lw / 2, mw = lw - 2 * 26;
		Button mainBtn = eq ? btn("Modifier le personnage", mw, b -> { manage = true; rebuildWidgets(); }) : btn("Équiper ce personnage", mw, b -> doEquip());
		mainBtn.setHeight(22);
		at(mainBtn, lx, by + 20);
		at(btn("×", 22, b -> doDelete()), lx + mw + 4, by + 20).setHeight(22);
		at(btn("+", 22, b -> doImport()), lx + mw + 30, by + 20).setHeight(22);
	}

	/** Zone cliquable invisible posee sur un personnage du rang. */
	private static final class Hit extends Button {
		Hit(int x, int y, int w, int h, OnPress p) { super(x, y, w, h, Component.empty(), p, DEFAULT_NARRATION); }

		@Override
		protected void extractContents(GuiGraphicsExtractor g, int mx, int my, float pt) { }
	}

	/** Titre, barre noire « personnage actuel » et compteur du vestiaire. */
	private void renderCarousel(GuiGraphicsExtractor g) {
		g.text(font, Component.literal("Vestiaire"), 30, 11, 0xFF303030, false);
		int cw = width - SB - 2, lw = Math.max(190, Math.min(340, cw * 40 / 100)), lx = xc - lw / 2;
		String f = files.get(index);
		boolean eq = f.equals(SkinRuntime.equipped());
		g.fill(lx, by, lx + lw, by + 18, 0xFF000000);
		Identifier id = SkinRuntime.skinTexId(f);
		if (id != null) {
			g.blit(RenderPipelines.GUI_TEXTURED, id, lx + 3, by + 3, 8f, 8f, 12, 12, 8, 8, 64, 64);
			g.blit(RenderPipelines.GUI_TEXTURED, id, lx + 3, by + 3, 40f, 8f, 12, 12, 8, 8, 64, 64);
		}
		String name = f.startsWith("Microsoft-") ? "Skin Microsoft" : f.endsWith(".png") ? f.substring(0, f.length() - 4) : f;
		g.centeredText(font, Component.literal(eq ? "C'est ton personnage actuel" : name), xc + 6, by + 5, 0xFFFFFFFF);
		String pos = (index + 1) + "/" + files.size();
		g.text(font, Component.literal(pos), lx + lw - 4 - font.width(pos), by + 5, 0xFFAAAAAA, false);
	}

	/** Disposition « Bedrock » : barre d'onglets à gauche, liste au centre, grand personnage à droite, panneau d'infos + bouton vert en bas à droite. */
	private void initWide(boolean skins, int n, String mainFile, String mainCape) {
		by = height - 66;
		tabBtn(0, 5, 40);
		tabBtn(1, 5, 74);
		gx = SB + 10;
		gw = Math.max(120, Math.min(260, width * 46 / 100 - gx));
		gy = skins ? 108 : 58;
		gh = height - 10 - gy;
		int x0 = gx + gw + 14, x1 = width - 8;
		pcx = (x0 + x1) / 2;
		bh = Math.max(70, Math.min(by - 72, 250));
		bw = Math.max(60, Math.min(bh, x1 - x0 - 16));
		main = view(bw, bh, mainFile, mainCape, skins ? 25f : 205f);
		main.setX(pcx - bw / 2);
		main.setY(40);
		addRenderableWidget(main);
		at(btn("R", 20, b -> main.face(main.angle() > 90f ? 25f : 205f)), x1 - 20, by - 26);
		if (gh >= CH) grid(n);

		int pc = (x0 - 6 + width) / 2, pa = width - x0 - 2;
		if (skins) {
			Button imp = btn("Choisir un nouveau skin", gw, b -> doImport());
			imp.setHeight(22);
			at(imp, gx, 40);
			EditBox box = new EditBox(font, gx, 68, gw - 70, 20, Component.literal("Recherche"));
			box.setMaxLength(200);
			box.setHint(Component.literal("Pseudo, UUID ou lien .png"));
			box.setValue(search);
			box.setResponder(s -> search = s);
			addRenderableWidget(box);
			at(btn("Chercher", 66, b -> doSearch()), gx + gw - 66, 68);
			String variant = files.isEmpty() ? "classic" : SkinRuntime.variant(files.get(index));
			BButton steve = (BButton) btn("Steve", 48, b -> setModel("classic")), alex = (BButton) btn("Alex", 48, b -> setModel("slim"));
			steve.selected = () -> "classic".equals(variant);
			alex.selected = () -> "slim".equals(variant);
			Button layers = btn("Couches...", 76, b -> minecraft.setScreenAndShow(new SkinCustomizationScreen(this, minecraft.options)));
			Button del = btn("Supprimer", 76, b -> doDelete());
			Button equip = btn("Équiper", pa, b -> doEquip());
			steve.active = alex.active = del.active = equip.active = !files.isEmpty();
			rowIn(pc, pa, by + 18, steve, alex, layers, del);
			at(equip, pc - pa / 2, by + 42);
		} else {
			boolean eq = capes.get(capeIndex).equals(curCape());
			Button equip = btn(eq ? "Cape équipée" : "Équiper la cape", pa, b -> doEquipCape());
			equip.active = !eq;
			rowIn(pc, pa, by + 18, wingToggle());
			at(equip, pc - pa / 2, by + 42);
		}
	}

	/** Écran étroit : onglets en haut, personnage, bande de vignettes, boutons en bas. */
	private void initNarrow(boolean skins, int n, String mainFile, String mainCape) {
		int y1 = height - 72, y2 = height - 48;
		tabW = Math.max(44, Math.min(72, (width - 80) / 2));
		at(btn("Skins", tabW, b -> { tab = 0; followSel = true; rebuildWidgets(); }), width / 2 - tabW - 2, 6);
		at(btn("Capes", tabW, b -> { tab = 1; followSel = true; rebuildWidgets(); }), width / 2 + 2, 6);
		pcx = width / 2;
		boolean strip = height >= 235;
		bh = Math.max(70, Math.min(165, height - (strip ? 195 : 150)));
		bw = bh;
		gx = 8;
		gw = width - 16;
		gy = 40 + bh + 28;
		gh = strip ? y1 - 4 - gy : 0;
		labelY = 40 + bh + 6;
		main = view(bw, bh, mainFile, mainCape, skins ? 25f : 205f);
		main.setX(pcx - bw / 2);
		main.setY(40);
		addRenderableWidget(main);
		if (n > 1) {
			int off = Math.max(bw / 2 + 8, 40);
			at(btn("<", 20, b -> move(-1)), pcx - off - 20, 40 + bh / 2 - 10);
			at(btn(">", 20, b -> move(1)), pcx + off, 40 + bh / 2 - 10);
		}
		at(btn("R", 20, b -> main.face(main.angle() > 90f ? 25f : 205f)), pcx + bw / 2 + 4, 40 + bh - 20);
		if (gh >= CH) grid(n);
		if (skins) {
			EditBox box = new EditBox(font, 0, 0, 120, 20, Component.literal("Recherche"));
			box.setMaxLength(200);
			box.setHint(Component.literal("Pseudo, UUID ou lien .png"));
			box.setValue(search);
			box.setResponder(s -> search = s);
			rowIn(width / 2, Math.min(width - 12, 380), y1, box, btn("Chercher", 66, b -> doSearch()), btn("Importer", 70, b -> doImport()));
			String variant = files.isEmpty() ? "classic" : SkinRuntime.variant(files.get(index));
			BButton steve = (BButton) btn("Steve", 48, b -> setModel("classic")), alex = (BButton) btn("Alex", 48, b -> setModel("slim"));
			steve.selected = () -> "classic".equals(variant);
			alex.selected = () -> "slim".equals(variant);
			Button layers = btn("Couches...", 76, b -> minecraft.setScreenAndShow(new SkinCustomizationScreen(this, minecraft.options)));
			Button del = btn("Supprimer", 76, b -> doDelete());
			Button equip = btn("Équiper", 72, b -> doEquip());
			steve.active = alex.active = del.active = equip.active = !files.isEmpty();
			row(y2, steve, alex, layers, del, equip);
		} else {
			boolean eq = capes.get(capeIndex).equals(curCape());
			Button equip = btn(eq ? "Cape équipée" : "Équiper la cape", 130, b -> doEquipCape());
			equip.active = !eq;
			row(y1, wingToggle());
			row(y2, equip);
		}
	}

	private void tabBtn(int t, int x, int y) {
		BButton b = new BButton("", 28, false, bb -> { tab = t; followSel = true; rebuildWidgets(); });
		b.flat = true;
		b.setHeight(28);
		b.selected = () -> tab == t;
		b.icon = t == 0 ? this::skinIcon : this::capeIcon;
		at(b, x, y);
	}

	private void skinIcon(GuiGraphicsExtractor g, int x, int y, int w, int h) {
		String e = SkinRuntime.equipped();
		Identifier id = e == null ? null : SkinRuntime.skinTexId(e);
		if (id == null) { g.fill(x + 6, y + 6, x + 22, y + 22, 0xFF8C8D90); return; }
		g.blit(RenderPipelines.GUI_TEXTURED, id, x + 6, y + 6, 8f, 8f, 16, 16, 8, 8, 64, 64);
		g.blit(RenderPipelines.GUI_TEXTURED, id, x + 6, y + 6, 40f, 8f, 16, 16, 8, 8, 64, 64);
	}

	private void capeIcon(GuiGraphicsExtractor g, int x, int y, int w, int h) {
		Identifier id = SkinRuntime.accountCapeId();
		if (id == null) { g.fill(x + 9, y + 6, x + 19, y + 22, 0xFFB02E26); return; }
		g.blit(RenderPipelines.GUI_TEXTURED, id, x + 9, y + 6, 1f, 1f, 10, 16, 10, 16, 64, 32);
	}

	/** Grille de vignettes (corps du skin / dos de la cape), paginée ; la molette change de page. */
	private void grid(int n) {
		int cols = Math.max(1, (gw + GAP) / (CS + GAP));
		int rowsAll = Math.max(1, (gh + GAP) / (CH + GAP));
		boolean pager = n > cols * rowsAll;
		int rows = pager ? Math.max(1, (gh - 24 + GAP) / (CH + GAP)) : rowsAll, per = cols * rows;
		if (followSel) gridPage = cur() / per;
		followSel = true;
		int pages = Math.max(1, (n + per - 1) / per);
		gridPages = pages;
		gridPage = Math.max(0, Math.min(gridPage, pages - 1));
		int usedW = cols * (CS + GAP) - GAP, x0 = wide ? gx : gx + (gw - usedW) / 2;
		for (int k = 0; k < per; k++) {
			int i = gridPage * per + k;
			if (i >= n) break;
			int x = x0 + (k % cols) * (CS + GAP), y = gy + (k / cols) * (CH + GAP);
			final int idx = i;
			BButton c = new BButton("", CS, false, b -> select(idx));
			c.tile = true;
			c.setX(x);
			c.setY(y);
			c.setHeight(CH);
			addRenderableWidget(c);
			cards.add(new int[] {x, y, i});
		}
		if (pager) {
			int py = gy + rows * (CH + GAP);
			at(btn("<", 20, b -> { followSel = false; gridPage--; rebuildWidgets(); }), x0, py).active = gridPage > 0;
			at(btn(">", 20, b -> { followSel = false; gridPage++; rebuildWidgets(); }), x0 + 24, py).active = gridPage < pages - 1;
		}
	}

	@Override
	public boolean mouseScrolled(double mx, double my, double sx, double sy) {
		if (carousel() && count() > 1) { move(sy < 0 ? 1 : -1); return true; }
		if (gridPages > 1 && mx < gx + gw + 8 && my > gy) {
			int p = Math.max(0, Math.min(gridPages - 1, gridPage + (sy < 0 ? 1 : -1)));
			if (p != gridPage) { gridPage = p; followSel = false; rebuildWidgets(); }
			return true;
		}
		return super.mouseScrolled(mx, my, sx, sy);
	}

	private void say(String s, int color) { status = s; statusColor = color; }

	private void doEquip() {
		if (files.isEmpty()) return;
		try {
			SkinRuntime.equip(files.get(index));
			say("Skin équipé : " + files.get(index) + " (synchronisé avec le launcher)", 0xFF55FF55);
		} catch (IOException e) { say("Erreur : " + e.getMessage(), 0xFFFF5555); }
	}

	private void doEquipCape() {
		String sel = capes.get(capeIndex);
		try {
			SkinRuntime.equipCape("+".equals(sel) ? null : sel);
			say("Cape équipée : " + capeLabel(sel) + (SxLink.linked() ? " (synchronisée avec le launcher)" : ""), 0xFF55FF55);
			rebuildWidgets();
		} catch (IOException e) { say("Erreur : " + e.getMessage(), 0xFFFF5555); }
	}

	private void setModel(String model) {
		if (files.isEmpty()) return;
		String f = files.get(index);
		try {
			if (model.equals(SkinRuntime.variant(f))) return;
			SkinFiles.setVariant(f, model);
			SkinRuntime.refresh();
			if (f.equals(SkinRuntime.equipped())) SkinRuntime.equip(f);
			rebuildWidgets();
		} catch (IOException e) { say("Erreur : " + e.getMessage(), 0xFFFF5555); }
	}

	private void doDelete() {
		if (files.isEmpty()) return;
		String f = files.get(index);
		try {
			boolean wasEquipped = f.equals(SkinRuntime.equipped());
			SkinFiles.delete(f);
			SkinRuntime.drop(f);
			if (wasEquipped) SkinFiles.setSelected(null, null);
			say("Skin supprimé.", 0xFFFFFFFF);
			rebuildWidgets();
		} catch (IOException e) { say("Erreur : " + e.getMessage(), 0xFFFF5555); }
	}

	private void doSearch() {
		final String q = search.trim();
		if (busy) return;
		if (q.isEmpty()) { say("Entre un pseudo, un UUID ou un lien .png.", 0xFFFFAA00); return; }
		busy = true;
		say("Recherche de « " + q + " »...", 0xFFFFFFFF);
		Thread t = new Thread(() -> {
			try {
				SkinLookup.Result r = SkinLookup.fetch(q);
				String f = SkinFiles.save(r.name, r.png, r.variant);
				minecraft.execute(() -> added(f, "Skin « " + r.name + " » ajouté."));
			} catch (Throwable e) {
				minecraft.execute(() -> { busy = false; say("Échec : " + e.getMessage(), 0xFFFF5555); });
			}
		}, "SolvarixSkinSearch");
		t.setDaemon(true);
		t.start();
	}

	private void added(String file, String msg) {
		busy = false;
		SkinRuntime.drop(file);
		SkinRuntime.refresh();
		files = unique(SkinFiles.list(), file);
		index = Math.max(0, files.indexOf(file));
		tab = 0;
		say(msg, 0xFF55FF55);
		rebuildWidgets();
	}

	private void doImport() {
		// le selecteur de fichier depend de la version de Minecraft (tinyfd en 26.1/26.2, SDL3 des la 26.3) : voir compat/picker-*
		FilePicker.openPng("Importer un skin", this::importFile, () -> say("Sélecteur de fichier indisponible : glisse un .png dans la fenêtre.", 0xFFFFAA00));
	}

	private void importFile(Path p) {
		try {
			if (Files.size(p) > 2_000_000) throw new IOException("Fichier trop gros.");
			String name = p.getFileName().toString();
			String f = SkinFiles.save(name, Files.readAllBytes(p), null);
			added(f, "Skin importé : " + f);
		} catch (IOException e) { say("Import impossible : " + e.getMessage(), 0xFFFF5555); }
	}

	@Override
	public void onFilesDrop(List<Path> paths) {
		for (Path p : paths) if (p.toString().toLowerCase().endsWith(".png")) importFile(p);
	}

	@Override
	public void extractBackground(GuiGraphicsExtractor g, int mx, int my, float pt) {
		super.extractBackground(g, mx, my, pt);
		g.fill(0, 0, width, height, carousel() ? 0xC4101214 : wide ? 0xFF1C1D1E : 0xFF313233);
		g.fill(0, 0, width, 31, 0xFFC6C6C6);
		g.fill(0, 31, width, 33, 0xFF5B5B5C);
		if (carousel()) {
			g.fill(0, 33, SB, height, 0xFF313233);
			g.fill(SB, 33, SB + 2, height, 0xFF1E1E1F);
			return;
		}
		if (wide) {
			g.fill(0, 33, SB, height, 0xFF313233);
			g.fill(SB, 33, SB + 2, height, 0xFF1E1E1F);
			g.fill(SB + 4, 37, gx + gw + 6, height - 4, 0xFF313233);
			g.outline(SB + 4, 37, gx + gw + 2 - SB, height - 41, 0xFF1E1E1F);
			g.fill(gx + gw + 8, by, width, height, 0xFF313233);
			g.fill(gx + gw + 8, by, width, by + 2, 0xFF5B5B5C);
			return;
		}
		g.fill(pcx - bw / 2 - 10, 36, pcx + bw / 2 + 10, 40 + bh + 6, 0x66000000);
		if (gh >= CH) {
			g.fill(gx - 6, gy - 6, gx + gw + 6, gy + gh + 6, 0xFF48494A);
			g.outline(gx - 6, gy - 6, gw + 12, gh + 12, 0xFF1E1E1F);
		}
	}

	private void part(GuiGraphicsExtractor g, Identifier id, int x, int y, int u, int v, int w, int h) {
		g.blit(RenderPipelines.GUI_TEXTURED, id, x, y, (float) u, (float) v, w, h, w, h, 64, 64);
	}

	private void thumb(GuiGraphicsExtractor g, int x, int y, int i) {
		if (tab == 0) {
			Identifier id = SkinRuntime.skinTexId(files.get(i));
			if (id == null) return;
			int a = "slim".equals(SkinRuntime.variant(files.get(i))) ? 3 : 4, ox = x + CS / 2 - 8, oy = y + 5;
			part(g, id, ox + 4, oy, 8, 8, 8, 8);
			part(g, id, ox + 4, oy, 40, 8, 8, 8);
			part(g, id, ox + 4, oy + 8, 20, 20, 8, 12);
			part(g, id, ox + 4 - a, oy + 8, 44, 20, a, 12);
			part(g, id, ox + 12, oy + 8, 36, 52, a, 12);
			part(g, id, ox + 4, oy + 20, 4, 20, 4, 12);
			part(g, id, ox + 8, oy + 20, 20, 52, 4, 12);
			return;
		}
		String c = capes.get(i);
		Identifier id = "+".equals(c) ? SkinRuntime.accountCapeId() : "-".equals(c) ? null : SkinRuntime.capeTexId(c);
		if (id == null) {
			g.centeredText(font, Component.literal("-".equals(c) ? "X" : "Cpt"), x + CS / 2, y + CH / 2 - 4, "-".equals(c) ? 0xFFFF5555 : 0xFFAAAAAA);
			return;
		}
		int w = 20, h = 32;
		g.blit(RenderPipelines.GUI_TEXTURED, id, x + (CS - w) / 2, y + 5, 1f, 1f, w, h, 10, 16, 64, 32);
	}

	private static Component bold(String s) { return Component.literal(s).withStyle(ChatFormatting.BOLD); }

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mx, int my, float pt) {
		super.extractRenderState(g, mx, my, pt);
		boolean skins = tab == 0;
		if (carousel()) {
			renderCarousel(g);
			if (!status.isEmpty()) g.centeredText(font, Component.literal(status), xc, by - 12, statusColor);
			return;
		}
		if (!wide) g.fill(skins ? width / 2 - tabW - 2 : width / 2 + 2, 29, (skins ? width / 2 - tabW - 2 : width / 2 + 2) + tabW, 32, 0xFF55FF55);
		for (int[] c : cards) {
			thumb(g, c[0], c[1], c[2]);
			boolean eq = skins ? files.get(c[2]).equals(SkinRuntime.equipped()) : capes.get(c[2]).equals(curCape());
			if (c[2] == cur()) {
				g.outline(c[0] - 1, c[1] - 1, CS + 2, CH + 2, 0xFF4CBF2A);
				g.outline(c[0] - 2, c[1] - 2, CS + 4, CH + 4, 0xFF4CBF2A);
			}
			if (eq) g.fill(c[0] + CS - 8, c[1] + CH - 10, c[0] + CS - 3, c[1] + CH - 5, 0xFF4CBF2A);
		}
		if (wide) renderWide(g, skins); else renderNarrow(g, skins);
		if (!status.isEmpty()) g.centeredText(font, Component.literal(status), wide ? pcx : width / 2, wide ? by - 12 : height - 20, statusColor);
	}

	private void renderWide(GuiGraphicsExtractor g, boolean skins) {
		g.text(font, Component.literal(skins ? "Skins classiques" : "Capes"), 30, 11, 0xFF48494A, false);
		g.text(font, bold(skins ? "MES SKINS" : "CAPES POSSÉDÉES"), gx, gy - 14, 0xFFFFFFFF, false);
		int px = gx + gw + 14;
		if (skins && files.isEmpty()) {
			g.centeredText(font, Component.literal("Aucun skin : importe un .png ou cherche un pseudo"), pcx, 40 + bh / 2, 0xFFFFFFFF);
			return;
		}
		if (!skins && capes.size() <= 2) g.text(font, Component.literal("Les capes du launcher apparaissent ici"), gx, gy + (CH + GAP) * 1 + 4, 0xFFAAAAAA, false);
		boolean eq = skins ? files.get(index).equals(SkinRuntime.equipped()) : capes.get(capeIndex).equals(curCape());
		String name;
		if (skins) {
			String f = files.get(index);
			name = f.startsWith("Microsoft-") ? "Skin Microsoft" : f.endsWith(".png") ? f.substring(0, f.length() - 4) : f;
		} else name = capeLabel(capes.get(capeIndex));
		String r = (eq ? "Équipé  " : "") + (cur() + 1) + "/" + count();
		g.text(font, Component.literal(r), width - 6 - font.width(r), by + 6, eq ? 0xFF55FF55 : 0xFFAAAAAA, false);
		name = font.plainSubstrByWidth(name.toUpperCase(), Math.max(30, width - px - 24 - font.width(r)));
		g.text(font, bold(name), px, by + 6, 0xFFFFFFFF, false);
	}

	private void renderNarrow(GuiGraphicsExtractor g, boolean skins) {
		int cx = pcx;
		if (skins) {
			if (files.isEmpty()) {
				g.centeredText(font, Component.literal("Aucun skin : cherche un pseudo ou importe un .png"), cx, labelY + 20, 0xFFFFFFFF);
				return;
			}
			String f = files.get(index);
			boolean eq = f.equals(SkinRuntime.equipped());
			String slim = "slim".equals(SkinRuntime.variant(f)) ? " (mince)" : "";
			String name = f.startsWith("Microsoft-") ? "Skin Microsoft" : f.endsWith(".png") ? f.substring(0, f.length() - 4) : f;
			g.centeredText(font, Component.literal(name + slim), cx, labelY, 0xFFFFFFFF);
			g.centeredText(font, Component.literal((eq ? "[Équipé]  " : "") + (index + 1) + "/" + files.size()), cx, labelY + 11, eq ? 0xFF55FF55 : 0xFFAAAAAA);
		} else {
			String c = capes.get(capeIndex);
			boolean eq = c.equals(curCape());
			g.centeredText(font, Component.literal(capeLabel(c)), cx, labelY, 0xFFFFFFFF);
			g.centeredText(font, Component.literal((eq ? "[Équipée]  " : "") + (capeIndex + 1) + "/" + capes.size()), cx, labelY + 11, eq ? 0xFF55FF55 : 0xFFAAAAAA);
			if (capes.size() <= 2) g.centeredText(font, Component.literal("Les capes du launcher apparaissent ici"), width / 2, height - 72 + 5, 0xFFAAAAAA);
		}
	}

	@Override
	public void onClose() { minecraft.setScreenAndShow(parent); }
}
