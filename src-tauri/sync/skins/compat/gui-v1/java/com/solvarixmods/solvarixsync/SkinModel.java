package com.solvarixmods.solvarixsync;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.resources.Identifier;

/** Modèle 3D du joueur pour Minecraft 26.1 : GuiGraphicsExtractor.skin n'accepte qu'un PlayerModel. */
final class SkinModel {
	private final PlayerModel m;

	private SkinModel(PlayerModel m) { this.m = m; }

	static SkinModel of(ModelPart root, boolean slim) { return new SkinModel(new PlayerModel(root, slim)); }

	void draw(GuiGraphicsExtractor g, Identifier tex, float scale, float rotX, float rotY, float yPivot, int x0, int y0, int x1, int y1) {
		g.skin(m, tex, scale, rotX, rotY, yPivot, x0, y0, x1, y1);
	}
}