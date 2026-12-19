package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.CapeFiles;
import com.solvarixmods.solvarixsync.core.SkinFiles;
import com.solvarixmods.solvarixsync.core.SxLink;
import java.nio.file.Path;
import java.util.function.IntSupplier;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;

public final class SyncClient {
	private static boolean ready;
	private static IntSupplier mods;

	/** Appelé par chaque loader : dossier du jeu + nombre de mods chargés. */
	public static void init(Path gameDir, IntSupplier modCount) {
		mods = modCount;
		// Hors SolvarixLauncher, le dossier de skins est un dossier du jeu (le mod reste utilisable seul).
		SkinFiles.setDir(gameDir.resolve("solvarix-skins"));
		CapeFiles.setDir(gameDir.resolve("solvarix-capes"));
		SxLink.start(modCount.getAsInt(), SyncClient::handle);
		Runtime.getRuntime().addShutdownHook(new Thread(() -> SxLink.send("bye")));
	}
	/** Appelé une fois le menu principal affiché (équivalent de « client démarré »). */
	public static void titleScreenShown() {
		if (ready) return;
		ready = true;
		SkinRuntime.reloadEquipped();
		SxLink.send("ready " + mods.getAsInt());
	}

	static void handle(String l) {
		final Minecraft mc = Minecraft.getInstance();
		if (l.startsWith("music ")) {
			MusicState.update(l.substring(6));
		} else if (l.equals("reload")) {
			mc.execute(() -> mc.reloadResourcePacks());
		} else if (l.startsWith("msg ")) {
			final String m = l.substring(4);
			mc.execute(() -> {
				if (mc.player != null) mc.player.sendSystemMessage(Component.literal("[SolvarixLauncher] " + m));
			});
		} else if (l.startsWith("capesdir ")) {
			mc.execute(SkinRuntime::reloadCape);
		} else if (l.startsWith("cape ")) {
			final String v = l.substring(5).trim();
			try { CapeFiles.setSelected("+".equals(v) || v.isEmpty() ? null : v); } catch (java.io.IOException ignored) { }
			mc.execute(SkinRuntime::reloadCape);
		} else if (l.startsWith("skinsdir ") || l.startsWith("skin ")) {
			mc.execute(SkinRuntime::reloadEquipped);
		}
	}
}
