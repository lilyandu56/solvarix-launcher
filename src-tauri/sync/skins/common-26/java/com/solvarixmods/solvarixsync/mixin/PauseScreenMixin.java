package com.solvarixmods.solvarixsync.mixin;

import com.solvarixmods.solvarixsync.Festive;
import com.solvarixmods.solvarixsync.MusicWidget;
import com.solvarixmods.solvarixsync.ProfileCard;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(PauseScreen.class)
public abstract class PauseScreenMixin extends Screen {
	protected PauseScreenMixin(Component title) { super(title); }

	/** Lecteur de musique (pochette, titre, lecture/pause...) en haut a droite du menu Echap, quand Spotify / Deezer est connecte. */
	@Inject(method = "init", at = @At("TAIL"))
	private void solvarixsync$music(CallbackInfo ci) {
		MusicWidget.install(this, this.width, w -> this.addRenderableWidget(w));
	}

	/** Comme Bedrock : ton personnage et le bouton « Vestiaire » a droite du menu Echap, pour changer de skin ou de cape en pleine partie. */
	@Inject(method = "init", at = @At("TAIL"))
	private void solvarixsync$card(CallbackInfo ci) {
		ProfileCard.install(this, true, w -> this.addRenderableWidget(w));
	}

	/** Extras de la Boutique (neige, guirlande, tableau de bord), poses en dernier pour passer par-dessus les boutons. */
	@Inject(method = "init", at = @At("TAIL"))
	private void solvarixsync$fx(CallbackInfo ci) {
		Festive.install(this.width, this.height, true, w -> this.addRenderableWidget(w));
	}
}
