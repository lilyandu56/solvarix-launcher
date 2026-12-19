package com.solvarixmods.solvarixsync;

import java.util.function.Supplier;
import net.minecraft.client.gui.ComponentPath;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.narration.NarrationElementOutput;
import net.minecraft.client.gui.navigation.FocusNavigationEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.client.model.geom.EntityModelSet;
import net.minecraft.client.model.geom.ModelLayers;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.model.geom.PartPose;
import net.minecraft.client.model.geom.builders.CubeDeformation;
import net.minecraft.client.model.geom.builders.CubeListBuilder;
import net.minecraft.client.model.geom.builders.LayerDefinition;
import net.minecraft.client.model.geom.builders.MeshDefinition;
import net.minecraft.client.model.player.PlayerModel;
import net.minecraft.client.sounds.SoundManager;
import net.minecraft.network.chat.CommonComponents;
import net.minecraft.resources.Identifier;
import net.minecraft.util.Mth;
import net.minecraft.world.entity.player.PlayerModelType;
import net.minecraft.world.entity.player.PlayerSkin;

/**
 * Aperçu 3D du joueur AVEC sa cape (le widget du jeu n'affiche pas la cape). Le corps et la cape sont rendus ensemble :
 * un modèle « joueur + cape » sur une texture 64x96 (corps en haut, cape dessous). Se déplace à la souris/au doigt ; reste à l'angle choisi.
 */
public class SkinView extends AbstractWidget {
	private final SkinModel wide, slim, wideCape, slimCape, wideWings, slimWings;
	/** true = montre des élytres (texture de la cape) à la place de la cape, comme sur NameMC. */
	public boolean wings;
	private final Supplier<PlayerSkin> skin;
	private final boolean still;
	private float rotX = -5f, rotY;
	
	

	/** still = vignette fixe (non déplaçable). */
	public SkinView(int w, int h, EntityModelSet models, Supplier<PlayerSkin> skin, float startRotY, boolean still) {
		super(0, 0, w, h, CommonComponents.EMPTY);
		this.skin = skin;
		this.still = still;
		this.rotY = startRotY;
		
		this.active = !still;
		this.wide = SkinModel.of(models.bakeLayer(ModelLayers.PLAYER), false);
		this.slim = SkinModel.of(models.bakeLayer(ModelLayers.PLAYER_SLIM), true);
		this.wideCape = SkinModel.of(withCape(false), false);
		this.slimCape = SkinModel.of(withCape(true), true);
		this.wideWings = SkinModel.of(withWings(false), false);
		this.slimWings = SkinModel.of(withWings(true), true);
	}

	/** Angle actuel ramené à 0..180 (au-delà de 90 : on voit le dos). */
	public float angle() { float r = ((rotY % 360f) + 360f) % 360f; return r > 180f ? 360f - r : r; }
	/** Modèle joueur + cape accrochée au dos, UV de la cape dans la zone du bas (v = 64) de la texture 64x96. */
	private static ModelPart withCape(boolean slim) {
		MeshDefinition mesh = PlayerModel.createMesh(CubeDeformation.NONE, slim);
		mesh.getRoot().getChild("body").addOrReplaceChild("cape",
			CubeListBuilder.create().texOffs(0, 64).addBox(-5f, 0f, -1f, 10f, 16f, 1f, CubeDeformation.NONE, 1f, 1f),
			PartPose.offsetAndRotation(0f, 0f, 2f, 0f, (float) Math.PI, 0f));
		return LayerDefinition.create(mesh, 64, 96).bakeRoot();
	}

	/** Modèle joueur + élytres (ailes de 10x20x2 inclinées de 15°, comme dans le jeu), UV dans la zone du bas de la texture 64x96. */
	private static ModelPart withWings(boolean slim) {
		MeshDefinition mesh = PlayerModel.createMesh(CubeDeformation.NONE, slim);
		var body = mesh.getRoot().getChild("body");
		CubeDeformation d = new CubeDeformation(1f);
		body.addOrReplaceChild("left_wing", CubeListBuilder.create().texOffs(22, 64).addBox(-10f, 0f, 0f, 10f, 20f, 2f, d),
			PartPose.offsetAndRotation(5f, 0f, 2f, 0.2617994f, 0f, -0.2617994f));
		body.addOrReplaceChild("right_wing", CubeListBuilder.create().texOffs(22, 64).mirror().addBox(0f, 0f, 0f, 10f, 20f, 2f, d),
			PartPose.offsetAndRotation(-5f, 0f, 2f, 0.2617994f, 0f, 0.2617994f));
		return LayerDefinition.create(mesh, 64, 96).bakeRoot();
	}

	/** Tourne le personnage (0 = de face, 180 = de dos). */
	public void face(float rotY) { this.rotY = rotY; this.rotX = -5f; }

	@Override
	protected void extractWidgetRenderState(GuiGraphicsExtractor g, int mx, int my, float pt) {
		PlayerSkin s = skin.get();
		float scale = Math.min(0.97f * getHeight() / 2.125f, getWidth() * 16f / 20f);
		boolean isSlim = s.model() == PlayerModelType.SLIM;
		Identifier both = SkinRuntime.combo(s);
		SkinModel m = both != null ? (wings ? (isSlim ? slimWings : wideWings) : (isSlim ? slimCape : wideCape)) : (isSlim ? slim : wide);
		m.draw(g, both != null ? both : s.body().texturePath(), scale, rotX, rotY, -1.0625f, getX(), getY(), getRight(), getBottom());
	}
	@Override
	protected void onDrag(MouseButtonEvent e, double dx, double dy) {
		rotX = Mth.clamp(rotX - (float) dy * 2.5f, -50f, 50f);
		rotY += (float) dx * 2.5f;
	}

	@Override
	public void playDownSound(SoundManager m) { }

	@Override
	protected void updateWidgetNarration(NarrationElementOutput out) { }

	@Override
	public ComponentPath nextFocusPath(FocusNavigationEvent e) { return null; }
}
