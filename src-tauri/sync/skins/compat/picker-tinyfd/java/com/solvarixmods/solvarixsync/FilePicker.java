package com.solvarixmods.solvarixsync;

import java.nio.file.Path;
import java.util.function.Consumer;
import org.lwjgl.PointerBuffer;
import org.lwjgl.system.MemoryStack;
import org.lwjgl.util.tinyfd.TinyFileDialogs;

/** Sélecteur de fichier pour Minecraft 26.1 et 26.2 (fenêtre GLFW, LWJGL tinyfd). Même API que la variante SDL. */
public final class FilePicker {
	private FilePicker() {}

	/** Ouvre le sélecteur de .png ; {@code onPick} reçoit le fichier choisi, {@code onUnavailable} est appelé si le sélecteur ne marche pas. */
	public static void openPng(String title, Consumer<Path> onPick, Runnable onUnavailable) {
		String path;
		try (MemoryStack st = MemoryStack.stackPush()) {
			PointerBuffer f = st.mallocPointer(1);
			f.put(st.UTF8("*.png"));
			f.flip();
			path = TinyFileDialogs.tinyfd_openFileDialog(title, "", f, "Image PNG (*.png)", false);
		} catch (Throwable e) {
			onUnavailable.run();
			return;
		}
		if (path != null) onPick.accept(Path.of(path));
	}
}