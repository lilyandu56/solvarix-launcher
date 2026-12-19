package com.solvarixmods.solvarixsync.mixin;

import com.solvarixmods.solvarixsync.QuestTracker;
import net.minecraft.client.multiplayer.MultiPlayerGameMode;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(MultiPlayerGameMode.class)
public abstract class GameModeMixin {
	/** Blocs casses (quetes de la boutique). */
	@Inject(method = "destroyBlock", at = @At("RETURN"), require = 0)
	private void solvarixsync$mined(net.minecraft.core.BlockPos pos, CallbackInfoReturnable<Boolean> cir) {
		if (Boolean.TRUE.equals(cir.getReturnValue())) QuestTracker.mined();
	}
}