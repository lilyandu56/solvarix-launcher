package com.solvarixmods.solvarixsync;

import java.nio.ByteBuffer;
import java.nio.file.Path;
import java.util.function.Consumer;
import net.minecraft.client.Minecraft;
import org.lwjgl.sdl.SDLDialog;
import org.lwjgl.sdl.SDL_DialogFileCallback;
import org.lwjgl.sdl.SDL_DialogFileFilter;
import org.lwjgl.system.MemoryUtil;

/**
 * Sélecteur de fichier pour Minecraft 26.3 et plus : la fenêtre passe de GLFW à SDL3, tinyfd n'existe plus,
 * on utilise donc la boîte de dialogue native de SDL3. Même API que la variante tinyfd (26.1 / 26.2).
 * Le dialogue SDL est asynchrone : le résultat est rendu sur le thread principal du jeu.
 */
public final class FilePicker {
	private FilePicker() {}

	public static void openPng(String title, Consumer<Path> onPick, Runnable onUnavailable) {
		Minecraft mc = Minecraft.getInstance();
		try {
			ByteBuffer name = MemoryUtil.memUTF8("Image PNG");
			ByteBuffer pattern = MemoryUtil.memUTF8("png");
			SDL_DialogFileFilter.Buffer filters = SDL_DialogFileFilter.calloc(1);
			filters.get(0).name(name).pattern(pattern);
			SDL_DialogFileCallback[] cb = new SDL_DialogFileCallback[1];
			// filters / name / pattern doivent rester valides jusqu'à la réponse de SDL : on les libère dans le callback
			cb[0] = SDL_DialogFileCallback.create((userdata, filelist, filter) -> {
				String picked = null;
				if (filelist != 0L) {
					long first = MemoryUtil.memGetAddress(filelist); // liste terminée par NULL ; NULL tout de suite = annulé
					if (first != 0L) picked = MemoryUtil.memUTF8(first);
				}
				String result = picked;
				mc.execute(() -> {
					filters.free(); MemoryUtil.memFree(name); MemoryUtil.memFree(pattern); cb[0].free();
					if (result != null) onPick.accept(Path.of(result));
				});
			});
			SDLDialog.SDL_ShowOpenFileDialog(cb[0], 0L, mc.getWindow().handle(), filters, (CharSequence) null, false);
		} catch (Throwable e) {
			onUnavailable.run();
		}
	}
}