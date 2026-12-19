package com.solvarixmods.solvarixsync;

import java.util.function.BooleanSupplier;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.Button;
import net.minecraft.network.chat.Component;

/** Bouton au style Bedrock : plat, liseré clair en haut, socle sombre. Variantes : vert (action), à plat (flèche / onglets), vignette. */
public final class BButton extends Button {
	interface Icon { void paint(GuiGraphicsExtractor g, int x, int y, int w, int h); }

	private final boolean green;
	BooleanSupplier selected = () -> false;
	boolean flat, tile;
	int ink = 0xFF313233;
	Icon icon;
	/** Libelle dynamique (sinon le message du bouton) et petite ligne grise sous le bouton (menu Echap : titre en cours). */
	public java.util.function.Supplier<String> dyn, sub;
	/** Si fourni : le bouton n'est dessine (et cliquable) que quand il renvoie vrai. */
	public BooleanSupplier show;

	public BButton(String label, int w, boolean green, OnPress press) {
		super(0, 0, w, 20, Component.literal(label), press, DEFAULT_NARRATION);
		this.green = green;
	}

	@Override
	protected void extractContents(GuiGraphicsExtractor g, int mx, int my, float pt) {
		if (show != null) { visible = show.getAsBoolean(); if (!visible) return; }
		int x = getX(), y = getY(), w = getWidth(), h = getHeight();
		boolean on = green || selected.getAsBoolean(), over = active && isHoveredOrFocused();
		var font = Minecraft.getInstance().font;
		if (flat) {
			if (selected.getAsBoolean()) {
				g.fill(x, y, x + w, y + h, 0xFF48494A);
				g.outline(x, y, w, h, 0xFF8C8D90);
			} else if (over) g.fill(x, y, x + w, y + h, 0x33FFFFFF);
			if (icon != null) icon.paint(g, x, y, w, h);
			else g.text(font, getMessage(), x + (w - font.width(getMessage())) / 2, y + (h - 8) / 2, ink, false);
			return;
		}
		if (tile) {
			g.fill(x, y, x + w, y + h, 0xFF1E1E1F);
			g.fill(x + 1, y + 1, x + w - 1, y + h - 1, over ? 0xFF5A5B5D : 0xFF48494A);
			if (icon != null) icon.paint(g, x, y, w, h);
			return;
		}
		int face = !active ? 0xFF8C8D90 : on ? (over ? 0xFF2A641C : 0xFF3C8527) : (over ? 0xFFB1B2B5 : 0xFFC6C6C6);
		int top = !active ? 0xFFA0A1A4 : on ? 0xFF639D52 : 0xFFECEDEE;
		int base = !active ? 0xFF6A6B6E : on ? 0xFF1D4D13 : 0xFF58585A;
		g.fill(x, y, x + w, y + h, 0xFF1E1E1F);
		g.fill(x + 1, y + 1, x + w - 1, y + h - 1, base);
		g.fill(x + 1, y + 1, x + w - 1, y + h - 3, top);
		g.fill(x + 2, y + 2, x + w - 1, y + h - 3, face);
		String s = dyn != null ? dyn.get() : getMessage().getString();
		if (font.width(s) > w - 4) s = font.plainSubstrByWidth(s, w - 4);
		g.text(font, Component.literal(s), x + (w - font.width(s)) / 2, y + (h - 10) / 2, !active ? 0xFF48494A : on ? 0xFFFFFFFF : 0xFF1E1E1F, false);
		if (sub != null) {
			String t = sub.get();
			if (t != null && !t.isEmpty()) {
				t = font.plainSubstrByWidth(t, 190);
				g.text(font, Component.literal(t), x + w - font.width(t), y + h + 3, 0xFFAAAAAA, true);
			}
		}
	}
}
