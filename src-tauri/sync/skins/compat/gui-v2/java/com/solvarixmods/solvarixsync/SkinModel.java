package com.solvarixmods.solvarixsync;

import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.model.Model;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.renderer.rendertype.RenderTypes;
import net.minecraft.resources.Identifier;

/** Modèle 3D du joueur pour Minecraft 26.2 et plus : GuiGraphicsExtractor.skin accepte un Model.Simple (cape et élytres compris). */
final class SkinModel {
	private final Model.Simple m;

	private SkinModel(Model.Simple m) { this.m = m; }

	static SkinModel of(ModelPart root, boolean slim) { return new SkinModel(new Model.Simple(root, RenderTypes::entityTranslucent)); }

	void draw(GuiGraphicsExtractor g, Identifier tex, float scale, float rotX, float rotY, float yPivot, int x0, int y0, int x1, int y1) {
		g.skin(m, tex, scale, rotX, rotY, yPivot, x0, y0, x1, y1);
	}
}