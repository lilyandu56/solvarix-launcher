package com.solvarixmods.solvarixsync.core;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/** Bibliothèque de capes partagée avec SolvarixLauncher (dossier capes ; _cape.txt = cape choisie : absent = cape du compte, "-" = aucune, sinon nom du fichier). */
public final class CapeFiles {
	private CapeFiles() {}

	private static volatile Path dir;

	public static void setDir(String path) { dir = Paths.get(path); }
	public static void setDir(Path p) { dir = p; }
	public static boolean ready() { return dir != null; }

	private static String safe(String f) throws IOException {
		if (f == null || f.isEmpty() || f.contains("/") || f.contains("\\") || f.contains("..")) throw new IOException("Nom de cape invalide.");
		return f;
	}

	public static List<String> list() {
		List<String> r = new ArrayList<String>();
		if (dir == null) return r;
		try (DirectoryStream<Path> ds = Files.newDirectoryStream(dir, "*.png")) {
			for (Path p : ds) { String n = p.getFileName().toString(); if (!n.startsWith("_") && Files.isRegularFile(p)) r.add(n); }
		} catch (IOException e) { /* dossier absent */ }
		Collections.sort(r, String.CASE_INSENSITIVE_ORDER);
		return r;
	}

	public static byte[] read(String file) throws IOException { return Files.readAllBytes(dir.resolve(safe(file))); }

	/** Nom lisible : alias écrit par le launcher (capes Microsoft), sinon nom du fichier. */
	public static String label(String f) {
		try {
			Path a = dir.resolve(safe(f) + ".alias");
			if (Files.isRegularFile(a)) {
				String s = new String(Files.readAllBytes(a), StandardCharsets.UTF_8).trim();
				if (!s.isEmpty()) return s;
			}
		} catch (Exception e) { /* nom de fichier */ }
		if ("solvarix_cape.png".equals(f)) return "Cape Solvarix";
		return f.toLowerCase().endsWith(".png") ? f.substring(0, f.length() - 4) : f;
	}

	/** null = cape du compte ; "-" = aucune cape ; sinon fichier de cape. */
	public static String selected() {
		if (dir == null) return null;
		try {
			String s = new String(Files.readAllBytes(dir.resolve("_cape.txt")), StandardCharsets.UTF_8).trim();
			return s.isEmpty() ? null : s;
		} catch (IOException e) { return null; }
	}

	public static synchronized void setSelected(String sel) throws IOException {
		if (dir == null) throw new IOException("Dossier de capes inconnu.");
		Files.createDirectories(dir);
		if (sel == null) Files.deleteIfExists(dir.resolve("_cape.txt"));
		else Files.write(dir.resolve("_cape.txt"), sel.getBytes(StandardCharsets.UTF_8));
	}
}
