package com.solvarixmods.solvarixsync;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;

/** Ecran affiche quand une fonction payante du mod n'est pas encore debloquee dans la Boutique de SolvarixLauncher. */
public class LockedScreen extends Screen {
	private final Screen parent;
	private final String[] lines;

	public LockedScreen(Screen parent, String title, String... lines) {
		super(Component.literal(title));
		this.parent = parent;
		this.lines = lines;
	}

	@Override
	protected void init() {
		BButton back = new BButton("Retour", 120, false, b -> minecraft.setScreenAndShow(parent));
		back.setX(width / 2 - 60);
		back.setY(height / 2 + 36);
		addRenderableWidget(back);
	}

	@Override
	public void extractBackground(GuiGraphicsExtractor g, int mx, int my, float pt) {
		super.extractBackground(g, mx, my, pt);
		g.fill(0, 0, width, height, 0xFF313233);
		g.fill(0, 0, width, 31, 0xFFC6C6C6);
		g.fill(0, 31, width, 33, 0xFF5B5B5C);
		g.text(font, getTitle(), 12, 11, 0xFF48494A, false);
	}

	@Override
	public void extractRenderState(GuiGraphicsExtractor g, int mx, int my, float pt) {
		super.extractRenderState(g, mx, my, pt);
		int y = height / 2 - 20;
		for (String l : lines) {
			g.centeredText(font, Component.literal(font.plainSubstrByWidth(l, width - 20)), width / 2, y, 0xFFFFFFFF);
			y += 12;
		}
	}

	@Override
	public void onClose() { minecraft.setScreenAndShow(parent); }
}