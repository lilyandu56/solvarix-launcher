package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.SxLink;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/**
 * Comme Bedrock (ecran titre et menu Echap) : le personnage debout a droite des boutons, son pseudo au-dessus dans une plaque sombre,
 * et le bouton « Vestiaire » juste dessous. Sur un ecran etroit : simple petit bouton en bas a droite.
 */
public final class ProfileCard {
	private ProfileCard() {}

	public static void install(Screen parent, boolean pause, Consumer<AbstractWidget> add) {
		final Minecraft mc = Minecraft.getInstance();
		final int w = parent.width, h = parent.height;
		Button.OnPress open = b -> mc.setScreenAndShow(SxLink.permSkins ? new SkinScreen(parent)
			: new LockedScreen(parent, "Skins", "Le vestiaire de skins en jeu est a debloquer", "dans la Boutique de Solvarix (onglet Boutique, Toujours disponible)."));
		final int menuRight = w / 2 + (pause ? 108 : 128);          // bord droit des boutons (et du logo sur l'ecran titre)
		final int space = w - menuRight - 6;                        // place libre a droite
		final int nameY = (int) (h * 0.40f);
		int ph = Math.max(0, Math.min((int) (h * 0.27f), h - 8 - 20 - 8 - (nameY + 16)));
		if (space < 56 || ph < 44) {
			int bw = Math.min(64, w - 12);
			add.accept(Button.builder(Component.literal("Vestiaire"), open).bounds(w - bw - 6, h - 34, bw, 20).build());
			return;
		}
		final int bw = Math.min(112, space), cx = menuRight + space / 2;
		final int pw = Math.min(ph * 2 / 3 + 6, space);
		String name = "";
		try { name = mc.getUser().getName(); } catch (Throwable ignored) { }
		if (!name.isEmpty()) add.accept(new Plate(cx, nameY, name, Math.max(24, Math.min(space, mc.font.width(name) + 12))));
		SkinView v = new SkinView(pw, ph, mc.getEntityModels(), () -> SkinRuntime.preview(SkinRuntime.equipped(), SkinRuntime.capeSel()), 12f, false);
		v.setX(cx - pw / 2);
		v.setY(nameY + 16);
		add.accept(v);
		add.accept(Button.builder(Component.literal("Vestiaire"), open).bounds(cx - bw / 2, nameY + 16 + ph + 8, bw, 20).build());
	}

	/** Plaque sombre avec le pseudo du joueur, comme au-dessus du personnage de Bedrock. */
	private static final class Plate extends Button {
		private final String name;

		Plate(int cx, int y, String name, int w) {
			super(cx - w / 2, y, w, 13, Component.empty(), b -> { }, DEFAULT_NARRATION);
			this.active = false;
			this.name = name;
		}

		@Override
		protected void extractContents(GuiGraphicsExtractor g, int mx, int my, float pt) {
			final var f = Minecraft.getInstance().font;
			g.fill(getX(), getY(), getX() + getWidth(), getY() + getHeight(), 0x99000000);
			String s = f.width(name) > getWidth() - 6 ? f.plainSubstrByWidth(name, getWidth() - 6) : name;
			g.text(f, Component.literal(s), getX() + (getWidth() - f.width(s)) / 2, getY() + 3, 0xFFFFFFFF, true);
		}
	}
}