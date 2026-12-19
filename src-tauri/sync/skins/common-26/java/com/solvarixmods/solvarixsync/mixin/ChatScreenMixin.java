package com.solvarixmods.solvarixsync.mixin;

import com.solvarixmods.solvarixsync.core.SxLink;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ChatScreen;
import net.minecraft.network.chat.Component;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Commandes /sx du chat : traitees par le launcher, jamais envoyees au serveur. */
@Mixin(ChatScreen.class)
public abstract class ChatScreenMixin {
	@Inject(method = "handleChatInput", at = @At("HEAD"), cancellable = true, require = 0)
	private void solvarixsync$commands(String message, boolean addToRecent, CallbackInfo ci) {
		final String m = message == null ? "" : message.trim();
		final boolean sx = m.equals("/sx") || m.startsWith("/sx ");
		final boolean solvarix = m.equals("/solvarix") || m.startsWith("/solvarix ");
		if (!sx && !solvarix) return;
		ci.cancel();
		final String args = m.substring(sx ? 3 : 9).trim();
		if (SxLink.linked()) SxLink.send("cmd " + args);
		else if (Minecraft.getInstance().player != null)
			Minecraft.getInstance().player.sendSystemMessage(Component.literal("[SolvarixLauncher] Launcher non connecte : lance le jeu depuis Solvarix."));
	}
}