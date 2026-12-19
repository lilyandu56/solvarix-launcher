package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.SxLink;
import java.nio.file.Path;
import java.util.function.IntSupplier;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;

/** Version allegee : liaison launcher, messages, commandes /sx et quetes (sans vestiaire ni lecteur de musique). */
public final class SyncClient {
	public static void init(Path gameDir, IntSupplier modCount) {
		SxLink.start(modCount.getAsInt(), SyncClient::handle);
		SxLink.send("ready " + modCount.getAsInt());
		Runtime.getRuntime().addShutdownHook(new Thread(() -> SxLink.send("bye")));
	}

	static void handle(String l) {
		if (!l.startsWith("msg ")) return;
		final Minecraft mc = Minecraft.getInstance();
		final String m = l.substring(4);
		mc.execute(() -> {
			if (mc.player != null) mc.player.sendSystemMessage(Component.literal("[SolvarixLauncher] " + m));
		});
	}
}