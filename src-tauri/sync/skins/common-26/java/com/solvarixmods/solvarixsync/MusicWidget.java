package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.SxLink;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.renderer.RenderPipelines;
import net.minecraft.network.chat.Component;

/**
 * Lecteur « en cours de lecture » en haut a droite du menu Echap : pochette, titre, artiste, barre de progression et
 * boutons precedent / lecture-pause / suivant / liste. Affiche seulement quand Spotify ou Deezer est connecte.
 */
public final class MusicWidget {
	private MusicWidget() {}

	private static boolean shown() { return SxLink.linked() && SxLink.permMusic && MusicState.live && !MusicState.title.isEmpty(); }

	/** Fond du lecteur (non cliquable : les vrais boutons sont poses par-dessus). */
	private static final class Panel extends Button {
		Panel(int x, int y, int w, int h) {
			super(x, y, w, h, Component.empty(), b -> { }, DEFAULT_NARRATION);
			this.active = false;
		}

		@Override
		protected void extractContents(GuiGraphicsExtractor g, int mx, int my, float pt) {
			if (SxLink.linked()) MusicState.poll(2000);
			if (SxLink.linked() && !SxLink.permMusic) {
				if (MusicState.live && !MusicState.title.isEmpty()) {
					var f = Minecraft.getInstance().font;
					int lx = getX(), ly = getY(), lw = getWidth(), lh = getHeight();
					g.fill(lx, ly, lx + lw, ly + lh, 0xFF1E1E1F);
					g.fill(lx + 1, ly + 1, lx + lw - 1, ly + lh - 1, 0xFF313233);
					g.text(f, Component.literal("Lecteur de musique"), lx + 6, ly + 8, 0xFFFFFFFF, false);
					g.text(f, Component.literal(f.plainSubstrByWidth("À débloquer dans la Boutique", lw - 12)), lx + 6, ly + 22, 0xFFAAAAAA, false);
					g.text(f, Component.literal(f.plainSubstrByWidth("du launcher Solvarix", lw - 12)), lx + 6, ly + 33, 0xFFAAAAAA, false);
				}
				return;
			}
			if (!shown()) return;
			MusicCover.want(MusicState.cover);
			int x = getX(), y = getY(), w = getWidth(), h = getHeight();
			var font = Minecraft.getInstance().font;
			g.fill(x, y, x + w, y + h, 0xFF1E1E1F);
			g.fill(x + 1, y + 1, x + w - 1, y + h - 1, 0xFF313233);
			g.fill(x + 1, y + 1, x + w - 1, y + 2, 0xFF5B5B5C);
			int cs = h - 8;
			g.fill(x + 3, y + 3, x + 5 + cs, y + 5 + cs, 0xFF1E1E1F);
			var tex = MusicCover.texture();
			if (tex != null) g.blit(RenderPipelines.GUI_TEXTURED, tex, x + 4, y + 4, 0f, 0f, cs, cs, MusicCover.N, MusicCover.N, MusicCover.N, MusicCover.N);
			else g.fill(x + 4, y + 4, x + 4 + cs, y + 4 + cs, 0xFF48494A);
			int tx = x + cs + 10, tw = w - (cs + 10) - 5;
			boolean idle = MusicState.title.isEmpty();
			String t = font.plainSubstrByWidth(idle ? "Rien en lecture" : MusicState.title, tw);
			g.text(font, Component.literal(t), tx, y + 5, idle ? 0xFFAAAAAA : 0xFFFFFFFF, false);
			String a = idle ? MusicState.msg : MusicState.artist;
			if (a != null && !a.isEmpty()) g.text(font, Component.literal(font.plainSubstrByWidth(a, tw)), tx, y + 16, 0xFFAAAAAA, false);
			MusicCover.LOGO.request(MusicState.logo);
			var lt = MusicCover.LOGO.tex();
			int lx = tx;
			if (lt != null && !MusicState.logo.isEmpty()) { g.blit(RenderPipelines.GUI_TEXTURED, lt, tx, y + 26, 0f, 0f, 9, 9, MusicCover.LOGO.n, MusicCover.LOGO.n, MusicCover.LOGO.n, MusicCover.LOGO.n); lx = tx + 12; }
			g.text(font, Component.literal(font.plainSubstrByWidth(MusicState.srcName(), tw - (lx - tx))), lx, y + 27, 0xFF4CBF2A, false);
			int by = y + 38;
			g.fill(tx, by, tx + tw, by + 3, 0xFF1E1E1F);
			if (MusicState.dur > 0) g.fill(tx, by, tx + (int) ((long) tw * MusicState.livePos() / MusicState.dur), by + 3, 0xFF4CBF2A);
		}
	}

	private static BButton ctl(int x, int y, int w, int h, Icon icon, Runnable r) {
		BButton b = new BButton("", w, false, bb -> r.run());
		b.tile = true;
		b.setHeight(h);
		b.setX(x);
		b.setY(y);
		b.icon = icon;
		b.show = MusicWidget::shown;
		return b;
	}

	private interface Icon extends BButton.Icon { }

	private static void tri(GuiGraphicsExtractor g, int cx, int cy, int cols, int hmax, boolean right) {
		for (int c = 0; c < cols; c++) {
			int hh = Math.max(1, hmax - 2 * c);
			int x = right ? cx - cols / 2 + c : cx + cols / 2 - c - 1;
			g.fill(x, cy - hh / 2, x + 1, cy - hh / 2 + hh, 0xFFFFFFFF);
		}
	}

	/** Pose le lecteur en haut a droite de l'ecran donne. `add` ajoute un composant a l'ecran. */
	public static void install(final Screen screen, int screenWidth, Consumer<AbstractWidget> add) {
		if (!SxLink.linked()) return;
		MusicState.ask();
		int w = Math.max(150, Math.min(240, screenWidth / 2 - 110));
		int h = 58, x = screenWidth - w - 6, y = 6;
		int cs = h - 8, tx = x + cs + 10, tw = w - (cs + 10) - 5;
		add.accept(new Panel(x, y, w, h));
		int bw = Math.min(30, (tw - 6) / 3), bh = 13, by = y + 43, gap = 3;
		add.accept(ctl(tx, by, bw, bh, (g, ix, iy, iw, ih) -> { // precedent
			int cx = ix + iw / 2, cy = iy + ih / 2;
			g.fill(cx - 4, cy - 4, cx - 2, cy + 5, 0xFFFFFFFF);
			tri(g, cx + 1, cy, 5, 9, false);
		}, () -> MusicState.cmd("prev")));
		add.accept(ctl(tx + (bw + gap), by, bw, bh, (g, ix, iy, iw, ih) -> { // lecture / pause
			int cx = ix + iw / 2, cy = iy + ih / 2;
			if (MusicState.playing) {
				g.fill(cx - 3, cy - 4, cx - 1, cy + 5, 0xFFFFFFFF);
				g.fill(cx + 1, cy - 4, cx + 3, cy + 5, 0xFFFFFFFF);
			} else tri(g, cx, cy, 5, 9, true);
		}, () -> MusicState.cmd("toggle")));
		add.accept(ctl(tx + 2 * (bw + gap), by, bw, bh, (g, ix, iy, iw, ih) -> { // suivant
			int cx = ix + iw / 2, cy = iy + ih / 2;
			tri(g, cx - 1, cy, 5, 9, true);
			g.fill(cx + 2, cy - 4, cx + 4, cy + 5, 0xFFFFFFFF);
		}, () -> MusicState.cmd("next")));
	}
}
