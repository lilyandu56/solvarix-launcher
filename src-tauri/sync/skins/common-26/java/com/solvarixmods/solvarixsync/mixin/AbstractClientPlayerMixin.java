package com.solvarixmods.solvarixsync.mixin;

import com.solvarixmods.solvarixsync.SkinRuntime;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.entity.player.PlayerSkin;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(AbstractClientPlayer.class)
public abstract class AbstractClientPlayerMixin {
	/** Le joueur local porte le skin choisi dans le menu (visible tout de suite, même hors ligne). */
	@Inject(method = "getSkin", at = @At("RETURN"), cancellable = true)
	private void solvarixsync$skin(CallbackInfoReturnable<PlayerSkin> cir) {
		if ((Object) this instanceof LocalPlayer) {
			PlayerSkin s = SkinRuntime.overrideLocal(cir.getReturnValue());
			if (s != null) cir.setReturnValue(s);
		}
	}
}