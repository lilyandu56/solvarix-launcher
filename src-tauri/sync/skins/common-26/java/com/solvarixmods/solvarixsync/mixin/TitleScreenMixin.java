package com.solvarixmods.solvarixsync.mixin;

import com.solvarixmods.solvarixsync.Festive;
import com.solvarixmods.solvarixsync.ProfileCard;
import com.solvarixmods.solvarixsync.LockedScreen;
import com.solvarixmods.solvarixsync.SkinRuntime;
import com.solvarixmods.solvarixsync.core.SxLink;
import com.solvarixmods.solvarixsync.SkinScreen;
import com.solvarixmods.solvarixsync.SkinView;
import com.solvarixmods.solvarixsync.SyncClient;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(TitleScreen.class)
public abstract class TitleScreenMixin extends Screen {
	protected TitleScreenMixin(Component title) { super(title); }

	/** Comme Bedrock : le personnage debout a droite, son pseudo au-dessus et le bouton « Vestiaire » dessous (voir ProfileCard). */
	@Inject(method = "init", at = @At("TAIL"))
	private void solvarixsync$init(CallbackInfo ci) {
		SyncClient.titleScreenShown();
		ProfileCard.install(this, false, w -> this.addRenderableWidget(w));
	}
	/** Extras de la Boutique (neige, guirlande), poses en dernier pour passer par-dessus les boutons. */
	@Inject(method = "init", at = @At("TAIL"))
	private void solvarixsync$fx(CallbackInfo ci) {
		Festive.install(this.width, this.height, false, w -> this.addRenderableWidget(w));
	}
}
