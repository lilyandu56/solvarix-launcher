package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.SxLink;
import java.time.LocalDate;
import java.time.temporal.ChronoUnit;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.network.chat.Component;

/**
 * Extras « fun » debloques dans la Boutique de SolvarixLauncher (rares en boutique ou cadeaux du calendrier de l'Avent) :
 * neige dans les menus, guirlande lumineuse, tableau de bord du menu Echap. Purement visuel : tout est dessine avec de simples
 * rectangles et du texte, sans toucher au jeu ni aux autres fonctions du mod. Sans liaison avec le launcher, rien ne s'affiche.
 */
public final class Festive {
	private Festive() {}

	private static final long START = System.currentTimeMillis();
	private static final int[] BULBS = {0xE5342F, 0xFFD93B, 0x4FCB3C, 0x3F8CFF};

	/** Pose le calque (neige / guirlande / tableau de bord) par-dessus l'ecran. `pause` : menu Echap (en monde), sinon ecran titre. */
	public static void install(int width, int height, boolean pause, Consumer<AbstractWidget> add) {
		add.accept(new Overlay(width, height, pause));
	}

	/** Calque plein ecran, non cliquable : les clics passent aux vrais boutons. */
	private static final class Overlay extends Button {
		private final boolean pause;

		Overlay(int w, int h, boolean pause) {
			super(0, 0, w, h, Component.empty(), b -> { }, DEFAULT_NARRATION);
			this.active = false;
			this.pause = pause;
		}

		@Override
		protected void extractContents(GuiGraphicsExtractor g, int mx, int my, float pt) {
			if (!SxLink.linked()) return;
			final double t = System.nanoTime() / 1.0e9;
			final int w = getWidth(), h = getHeight();
			if (SxLink.permWebs) webs(g, w);
			if (SxLink.permLights) lights(g, w, t);
			if (SxLink.permSnow) snow(g, w, h, t);
			if (SxLink.permLeaves) leaves(g, w, h, t);
			if (SxLink.permPetals) petals(g, w, h, t);
			if (SxLink.permHearts) hearts(g, w, h, t);
			if (SxLink.permFireflies) fireflies(g, w, h, t);
			if (SxLink.permBats) bats(g, w, h, t);
			if (SxLink.permConfetti) confetti(g, w, h, t);
			if (SxLink.permDash && pause) dash(g, h);
		}
	}

	/** Une guirlande qui pend en haut de l'ecran : fil en festons, ampoules de 4 couleurs qui scintillent. */
	private static void lights(GuiGraphicsExtractor g, int w, double t) {
		final int step = 16;
		for (int x = 0, i = 0; x < w; x += step, i++) {
			final int sag = (int) Math.round(4 * Math.sin((x % 64) / 64.0 * Math.PI));
			final int wy = 2 + sag;
			g.fill(x, wy, x + step, wy + 1, 0xFF1E1E1F);                      // fil
			final boolean on = ((int) Math.floor(t * 2.2) + i) % 3 != 0;        // scintillement
			final int rgb = BULBS[i % BULBS.length], bx = x + step / 2 - 1, by = wy + 1;
			if (on) g.fill(bx - 1, by, bx + 3, by + 6, (0x48 << 24) | rgb);    // halo
			g.fill(bx, by, bx + 2, by + 4, (on ? 0xFF000000 : 0x90000000) | rgb);
			g.fill(bx, by - 1, bx + 2, by, 0xFF313233);                         // culot
		}
	}

	/** Neige : une cinquantaine de flocons qui tombent en se balancant. Sans etat : tout depend de l'heure. */
	private static void snow(GuiGraphicsExtractor g, int w, int h, double t) {
		final int n = 56;
		for (int i = 0; i < n; i++) {
			final double speed = 14 + (i * 37 % 26);
			final double x0 = ((i * 7919) % 1000) / 1000.0 * w;
			final double x = x0 + Math.sin(t * 0.7 + i) * 9;
			final double y = ((t * speed + i * 131.0) % (h + 12)) - 6;
			final int s = (i % 4 == 0) ? 2 : 1;
			final int a = (i % 3 == 0) ? 0xE6 : 0x99;
			final int xi = (int) x, yi = (int) y;
			g.fill(xi, yi, xi + s, yi + s, (a << 24) | 0xF4FAFF);
		}
	}

	/** Feuilles d'automne : tombent en tournoyant, en diagonale. */
	private static void leaves(GuiGraphicsExtractor g, int w, int h, double t) {
		final int[] cols = {0xC8661A, 0xE29A2B, 0x8B4A1C, 0xB8341E};
		for (int i = 0; i < 34; i++) {
			final double speed = 18 + (i * 29 % 22);
			final double x = (((i * 6151) % 1000) / 1000.0 * (w + 60) + t * 9 + Math.sin(t * 1.3 + i) * 16) % (w + 60) - 30;
			final double y = ((t * speed + i * 97.0) % (h + 16)) - 8;
			final int c = 0xFF000000 | cols[i % cols.length], xi = (int) x, yi = (int) y;
			g.fill(xi, yi, xi + 3, yi + 2, c);
			g.fill(xi + 1, yi + 2, xi + 2, yi + 3, c);
		}
	}

	/** Petales de cerisier : roses, legers, ils derivent doucement. */
	private static void petals(GuiGraphicsExtractor g, int w, int h, double t) {
		final int[] cols = {0xF8B4C8, 0xFFD1DC, 0xF48FB1};
		for (int i = 0; i < 40; i++) {
			final double speed = 12 + (i * 31 % 16);
			final double x = (((i * 4337) % 1000) / 1000.0 * (w + 40) + t * 7 + Math.sin(t * 0.9 + i * 1.7) * 14) % (w + 40) - 20;
			final double y = ((t * speed + i * 113.0) % (h + 12)) - 6;
			final int c = (0xDD << 24) | cols[i % cols.length], xi = (int) x, yi = (int) y;
			g.fill(xi, yi, xi + 2, yi + 2, c);
			if (i % 3 == 0) g.fill(xi + 2, yi + 1, xi + 3, yi + 2, c);
		}
	}

	/** Coeurs : montent doucement depuis le bas de l'ecran. */
	private static void hearts(GuiGraphicsExtractor g, int w, int h, double t) {
		final int[] cols = {0xE8456B, 0xF48FB1, 0xC62850};
		for (int i = 0; i < 16; i++) {
			final double speed = 14 + (i * 23 % 14);
			final double x = ((i * 7127) % 1000) / 1000.0 * w + Math.sin(t * 0.8 + i * 2.1) * 10;
			final double y = h - (((t * speed + i * 151.0) % (h + 20)) - 10);
			final int c = (0xCC << 24) | cols[i % cols.length], xi = (int) x, yi = (int) y;
			g.fill(xi + 1, yi, xi + 2, yi + 1, c); g.fill(xi + 3, yi, xi + 4, yi + 1, c);
			g.fill(xi, yi + 1, xi + 5, yi + 2, c);
			g.fill(xi + 1, yi + 2, xi + 4, yi + 3, c);
			g.fill(xi + 2, yi + 3, xi + 3, yi + 4, c);
		}
	}

	/** Lucioles d'ete : points dores qui errent et pulsent. */
	private static void fireflies(GuiGraphicsExtractor g, int w, int h, double t) {
		for (int i = 0; i < 26; i++) {
			final double bx = ((i * 5233) % 1000) / 1000.0 * w, by = h * 0.25 + ((i * 3119) % 1000) / 1000.0 * h * 0.7;
			final double x = bx + Math.sin(t * 0.5 + i * 1.3) * 22 + Math.cos(t * 0.31 + i) * 12;
			final double y = by + Math.cos(t * 0.42 + i * 0.9) * 16;
			final double p = 0.5 + 0.5 * Math.sin(t * 2.0 + i * 1.9);
			final int a = (int) (40 + 190 * p), xi = (int) x, yi = (int) y;
			g.fill(xi - 1, yi - 1, xi + 2, yi + 2, ((a / 4) << 24) | 0xFFF59D);
			g.fill(xi, yi, xi + 1, yi + 1, (a << 24) | 0xFFFDE7);
		}
	}

	/** Chauves-souris : traversent l'ecran en battant des ailes. */
	private static void bats(GuiGraphicsExtractor g, int w, int h, double t) {
		for (int i = 0; i < 5; i++) {
			final double speed = 38 + i * 11, span = w + 80;
			final double dir = (i % 2 == 0) ? 1 : -1;
			final double px = (t * speed + i * 211.0) % span;
			final int x = (int) (dir > 0 ? px - 40 : w + 40 - px);
			final int y = (int) (h * (0.12 + 0.13 * i) + Math.sin(t * 1.6 + i * 2.0) * 10);
			final boolean up = ((int) Math.floor(t * 7 + i)) % 2 == 0;
			final int c = 0xFF14091F;
			g.fill(x, y, x + 2, y + 2, c);                                    // corps
			g.fill(x - 1, y - 1, x, y, c); g.fill(x + 2, y - 1, x + 3, y, c);   // oreilles
			if (up) { g.fill(x - 5, y - 2, x, y, c); g.fill(x + 2, y - 2, x + 7, y, c); }
			else { g.fill(x - 5, y + 1, x, y + 3, c); g.fill(x + 2, y + 1, x + 7, y + 3, c); }
			g.fill(x, y, x + 1, y + 1, 0xFFE8456B);                            // un oeil
		}
	}

	/** Confettis de fete : des petits rectangles multicolores qui tombent vite en tournoyant (semaines d'anniversaire). */
	private static void confetti(GuiGraphicsExtractor g, int w, int h, double t) {
		final int[] cols = {0xE8456B, 0xFFD93B, 0x4FCB3C, 0x3F8CFF, 0xB05CF2, 0xFF8A3D, 0x5CE1E6};
		for (int i = 0; i < 70; i++) {
			final double speed = 34 + (i * 41 % 40);
			final double x = ((i * 9173) % 1000) / 1000.0 * w + Math.sin(t * 2.2 + i * 1.3) * 12;
			final double y = ((t * speed + i * 83.0) % (h + 14)) - 7;
			final boolean flip = ((int) Math.floor(t * 5 + i)) % 2 == 0;
			final int c = 0xFF000000 | cols[i % cols.length], xi = (int) x, yi = (int) y;
			if (flip) g.fill(xi, yi, xi + 3, yi + 2, c); else g.fill(xi, yi, xi + 2, yi + 3, c);
		}
	}

	/** Toiles d'araignee dans les deux coins du haut. */
	private static void webs(GuiGraphicsExtractor g, int w) {
		final int c = 0x99DADADA;
		for (int side = 0; side < 2; side++) {
			final boolean left = side == 0;
			for (int r = 12; r <= 48; r += 12) {                                 // arcs entre les rayons
				for (int s = 0; s <= r; s++) {
					final int x = left ? s : w - 1 - s, y = r - s;
					g.fill(x, y, x + 1, y + 1, c);
				}
			}
			for (int s = 0; s < 52; s++) {                                       // rayons : bord haut, bord lateral, diagonale
				final int xh = left ? s : w - 1 - s, xv = left ? 0 : w - 1, xd = left ? s * 3 / 4 : w - 1 - s * 3 / 4;
				g.fill(xh, 0, xh + 1, 1, c);
				g.fill(xv, s, xv + 1, s + 1, c);
				if (s < 36) g.fill(xd, s, xd + 1, s + 1, c);
			}
		}
	}

	/** Petit tableau en bas a gauche du menu Echap : duree de session, position, dimension, jours avant Noel. */
	private static void dash(GuiGraphicsExtractor g, int h) {
		final Minecraft mc = Minecraft.getInstance();
		if (mc.player == null || mc.level == null) return;
		final var f = mc.font;
		final long sec = (System.currentTimeMillis() - START) / 1000;
		final String dim = String.valueOf(mc.level.dimension());
		final String where = dim.contains("the_nether") ? "Nether" : dim.contains("the_end") ? "End" : "Surface";
		final LocalDate today = LocalDate.now();
		LocalDate xmas = LocalDate.of(today.getYear(), 12, 25);
		if (today.isAfter(xmas)) xmas = xmas.plusYears(1);
		final long days = ChronoUnit.DAYS.between(today, xmas);
		final String[] all = {
			"Session : " + String.format("%d:%02d:%02d", sec / 3600, (sec / 60) % 60, sec % 60),
			"XYZ : " + (int) Math.floor(mc.player.getX()) + " " + (int) Math.floor(mc.player.getY()) + " " + (int) Math.floor(mc.player.getZ()),
			"Dimension : " + where,
			days == 0 ? "Joyeux Noel !" : days <= 55 ? "Noel dans " + days + " j" : ""
		};
		final String[] lines = java.util.Arrays.stream(all).filter(s -> !s.isEmpty()).toArray(String[]::new);
		int pw = 0;
		for (String s : lines) pw = Math.max(pw, f.width(s));
		pw += 12;
		final int ph = lines.length * 11 + 8, x = 6, y = h - ph - 6;
		g.fill(x, y, x + pw, y + ph, 0xFF1E1E1F);
		g.fill(x + 1, y + 1, x + pw - 1, y + ph - 1, 0xFF313233);
		g.fill(x + 1, y + 1, x + pw - 1, y + 2, 0xFF5B5B5C);
		int ty = y + 5;
		for (int i = 0; i < lines.length; i++) {
			g.text(f, Component.literal(lines[i]), x + 6, ty, (lines[i].startsWith("Noel") || lines[i].startsWith("Joyeux")) ? 0xFFFFD93B : 0xFFFFFFFF, false);
			ty += 11;
		}
	}
}