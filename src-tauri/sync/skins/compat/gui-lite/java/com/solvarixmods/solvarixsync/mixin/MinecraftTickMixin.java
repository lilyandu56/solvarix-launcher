package com.solvarixmods.solvarixsync.mixin;

import com.solvarixmods.solvarixsync.QuestTracker;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(Minecraft.class)
public abstract class MinecraftTickMixin {
	/** Compteurs des quetes de la boutique (marche, temps en monde, dimensions). */
	@Inject(method = "tick", at = @At("TAIL"), require = 0)
	private void solvarixsync$quests(CallbackInfo ci) {
		QuestTracker.tick((Minecraft) (Object) this);
	}
}