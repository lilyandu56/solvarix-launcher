package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.SxLink;
import java.util.List;
import net.minecraft.ChatFormatting;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Lecteur Spotify / Deezer dans le menu du jeu. Tout est piloté par SolvarixLauncher (connexion, API, audio) :
 * le mod affiche l'état reçu et envoie les commandes. Mise en page à une colonne, adaptée aux petits écrans.
 */
public class MusicScreen extends Screen {
	private final Screen parent;
	private int page, cw, x0, textY, perPage = 1;
	private String sig = "";

	public MusicScreen(Screen parent) {
		super(Component.literal("Musique"));
		this.parent = parent;
	}

	private String signature() {
		return MusicState.src + MusicState.live + MusicState.smtc + MusicState.spLinked + MusicState.dzLinked + MusicState.spConf + MusicState.dzConf + MusicState.linking
			+ MusicState.playlists.size() + "/" + page + "/" + width + "x" + height;
	}

	private BButton btn(String label, int w, boolean green, Runnable r) {
		return new BButton(label, w, green, b -> r.run());
	}

	private void at(AbstractWidget w, int x, int y) { w.setX(x); w.setY(y); addRenderableWidget(w); }

	private void switchTo(String s) {
		if (!s.equals(MusicState.src)) {
			MusicState.src = s; // reponse immediate ; le launcher confirme ensuite
			page = 0;
			SxLink.send("music src " + s);
		}
	}

	@Override
	protected void init() {
		MusicState.ask();
		cw = Math.min(width - 16, 300);
		x0 = width / 2 - cw / 2;
		int tw = (cw - 4) / 2;
		BButton sp = btn("Ouvrir Spotify", tw, false, () -> MusicState.cmd("open spotify")), dz = btn("Ouvrir Deezer", tw, false, () -> MusicState.cmd("open deezer"));


		at(sp, x0, 40);
		at(dz, x0 + tw + 4, 40);
		at(btn("Terminé", Math.min(cw, 140), true, this::onClose), width / 2 - Math.min(cw, 140) / 2, height - 26);

		textY = 70;
		if (!MusicState.live) {
			if (false) {
				at(btn("Se connecter à " + MusicState.srcName(), Math.min(cw, 220), true, () -> MusicState.cmd("link " + MusicState.src)), width / 2 - Math.min(cw, 220) / 2, 104);
			}
			sig = signature();
			return;
		}
		int third = (cw - 8) / 3;
		int cy = 118;
		BButton prev = btn("Précédent", third, false, () -> MusicState.cmd("prev"));
		BButton tog = btn("Lecture", third, true, () -> MusicState.cmd("toggle"));
		tog.dyn = () -> MusicState.playing ? "Pause" : "Lecture";
		BButton next = btn("Suivant", third, false, () -> MusicState.cmd("next"));
		at(prev, x0, cy);
		at(tog, x0 + third + 4, cy);
		at(next, x0 + 2 * (third + 4), cy);
		if (MusicState.smtc) { sig = signature(); return; } // lecteur du navigateur : pas de volume ni de playlists
		int vy = cy + 24, vw = Math.max(40, cw / 4);
		at(btn("Vol -", vw, false, () -> MusicState.cmd("vol " + Math.max(0, MusicState.vol - 10))), x0, vy);
		at(btn("Vol +", vw, false, () -> MusicState.cmd("vol " + Math.min(100, MusicState.vol + 10))), x0 + cw - vw, vy);

		int py = vy + 40, bottom = height - 32;
		List<MusicState.Playlist> pl = MusicState.playlists;
		perPage = Math.max(1, (bottom - py) / 22 - (pl.size() > 1 ? 1 : 0));
		int pages = Math.max(1, (pl.size() + perPage - 1) / perPage);
		if (page >= pages) page = pages - 1;
		for (int i = page * perPage, row = 0; i < pl.size() && row < perPage; i++, row++) {
			final MusicState.Playlist p = pl.get(i);
			at(btn(p.name.isEmpty() ? "Playlist" : p.name, cw, false, () -> MusicState.cmd("playlist " + p.id)), x0, py + row * 22);
		}
		if (pages > 1) {
			int ny = py + perPage * 22;
			at(btn("Page -", vw, false, () -> { page = Math.max(0, page - 1); rebuildWidgets(); }), x0, ny);
			at(btn("Page +", vw, false, () -> { page = Math.min(pages - 1, page + 1); rebuildWidgets(); }), x0 + cw - vw, ny);
		}
		sig = signature();
	}

	@Override
	public void extractBackground(GuiGraphicsExtractor g, int mx, int my, float pt) {
		super.extractBackground(g, mx, my, pt);
		g.fill(0, 0, width, height, 0xFF313233);
		g.fill(0, 0, width, 31, 0xFFC6C6C6);
		g.fill(0, 31, width, 33, 0xFF5B5B5C);
		g.text(font, Component.literal("Musique"), 12, 11, 0xFF48494A, false);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mx, int my, float pt) {
		MusicState.poll(1500);
		if (!signature().equals(sig)) rebuildWidgets(); // liste ou connexion changée : on reconstruit avant de dessiner
		super.extractRenderState(g, mx, my, pt);
		int cx = width / 2;
		if (!MusicState.live) {
			g.centeredText(font, Component.literal("Aucune musique en cours."), cx, 76, 0xFFFFFFFF);
			g.centeredText(font, Component.literal("Ouvre Spotify ou Deezer dans ton navigateur,"), cx, 92, 0xFFAAAAAA);
			g.centeredText(font, Component.literal("lance un titre : il apparaît ici tout seul."), cx, 104, 0xFFAAAAAA);
			status(g, cx);
			if (true) return;
			if (MusicState.linking) g.centeredText(font, Component.literal("Connexion en cours dans ton navigateur..."), cx, 92, 0xFFAAAAAA);
			else if (!MusicState.configuredNow()) {
				g.centeredText(font, Component.literal("Dans Solvarix : Paramètres > Musique,"), cx, 92, 0xFFAAAAAA);
				g.centeredText(font, Component.literal("renseigne l'identifiant " + MusicState.srcName() + " puis reviens ici."), cx, 104, 0xFFAAAAAA);
			}
			status(g, cx);
			return;
		}
		// titre en cours
		String t = MusicState.title.isEmpty() ? "Rien en lecture" : MusicState.title;
		t = font.plainSubstrByWidth(t, cw);
		g.centeredText(font, Component.literal(t).withStyle(ChatFormatting.BOLD), cx, 72, 0xFFFFFFFF);
		String sub = MusicState.artist + (MusicState.album.isEmpty() ? "" : " - " + MusicState.album);
		g.centeredText(font, Component.literal(font.plainSubstrByWidth(sub, cw)), cx, 84, 0xFFAAAAAA);
		// barre de progression
		int by = 98;
		g.fill(x0, by, x0 + cw, by + 4, 0xFF1E1E1F);
		if (MusicState.dur > 0) g.fill(x0, by, x0 + (int) ((long) cw * MusicState.livePos() / MusicState.dur), by + 4, 0xFF4CBF2A);
		String tm = MusicState.time(MusicState.livePos()) + " / " + MusicState.time(MusicState.dur);
		g.text(font, Component.literal(tm), x0, by + 7, 0xFFAAAAAA, false);
		String dev = font.plainSubstrByWidth(MusicState.device, Math.max(20, cw - font.width(tm) - 10));
		g.text(font, Component.literal(dev), x0 + cw - font.width(dev), by + 7, 0xFF8C8D90, false);
		if (MusicState.smtc) { status(g, cx); return; }
		// volume
		String v = "Volume " + MusicState.vol + " %";
		g.centeredText(font, Component.literal(v), cx, 118 + 24 + 6, 0xFFFFFFFF);
		// playlists
		g.text(font, Component.literal(MusicState.playlists.isEmpty() ? "Aucune playlist" : "Playlists"), x0, 118 + 24 + 24, 0xFFFFFFFF, false);
		if ("deezer".equals(MusicState.src)) {
			String n = "Deezer : extraits de 30 s";
			g.text(font, Component.literal(n), x0 + cw - font.width(n), 118 + 24 + 24, 0xFF8C8D90, false);
		}
		status(g, cx);
	}

	private void status(GuiGraphicsExtractor g, int cx) {
		if (MusicState.msg.isEmpty()) return;
		g.centeredText(font, Component.literal(font.plainSubstrByWidth(MusicState.msg, width - 12)), cx, height - 40, 0xFFFFAA55);
	}

	@Override
	public void onClose() { minecraft.setScreenAndShow(parent); }
}
