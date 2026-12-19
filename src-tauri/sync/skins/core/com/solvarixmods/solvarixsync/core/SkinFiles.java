package com.solvarixmods.solvarixsync.core;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.DirectoryStream;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.Paths;
import java.util.ArrayList;
import java.util.Collections;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** Bibliothèque de skins partagée avec SolvarixLauncher (dossier skins + _skins.json : skin équipé et modèle de chaque skin). */
public final class SkinFiles {
	private SkinFiles() {}

	private static volatile Path dir;

	public static void setDir(String path) { dir = Paths.get(path); }
	public static void setDir(Path p) { dir = p; }
	public static Path dir() { return dir; }
	public static boolean ready() { return dir != null; }

	public static String sanitize(String name) {
		String n = name == null ? "" : name.trim();
		if (n.toLowerCase().endsWith(".png")) n = n.substring(0, n.length() - 4);
		StringBuilder b = new StringBuilder();
		for (char c : n.toCharArray()) b.append((c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z') || (c >= '0' && c <= '9') || c == '_' || c == '-' || c == '.' ? c : '_');
		String s = b.length() > 40 ? b.substring(0, 40) : b.toString();
		while (s.startsWith(".")) s = s.substring(1);
		return (s.isEmpty() ? "skin" : s) + ".png";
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

	/** Fichier existant : nom pris tel quel (les noms longs du launcher ne doivent pas être tronqués), sans sortir du dossier. */
	private static String safe(String f) throws IOException {
		if (f == null || f.isEmpty() || f.contains("/") || f.contains("\\") || f.contains("..")) throw new IOException("Nom de skin invalide.");
		return f;
	}

	/** Normalise (64x64) puis enregistre ; retourne le nom de fichier. Le modèle est deviné si inconnu. */
	public static String save(String name, byte[] png, String variant) throws IOException {
		if (dir == null) throw new IOException("Dossier de skins inconnu.");
		Png p = SkinOps.normalize(Png.decode(png));
		Files.createDirectories(dir);
		String f = sanitize(name);
		Files.write(dir.resolve(f), p.encode());
		setVariant(f, variant != null ? variant : (SkinOps.looksSlim(p) ? "slim" : "classic"));
		return f;
	}

	public static void delete(String file) throws IOException {
		Files.deleteIfExists(dir.resolve(safe(file)));
		Map<String, String> v = variants();
		v.remove(file);
		writeMeta(selected(), v);
	}

	// ---- méta (_skins.json) ----
	private static final Pattern SEL = Pattern.compile("\"selected\"\\s*:\\s*\"([^\"]*)\"");
	private static final Pattern VAR = Pattern.compile("\"([^\"]+\\.png)\"\\s*:\\s*\"(slim|classic)\"");

	private static String meta() {
		try { return dir == null ? "" : new String(Files.readAllBytes(dir.resolve("_skins.json")), StandardCharsets.UTF_8); }
		catch (IOException e) { return ""; }
	}

	public static String selected() {
		Matcher m = SEL.matcher(meta());
		return m.find() && !m.group(1).isEmpty() ? m.group(1) : null;
	}

	public static Map<String, String> variants() {
		Map<String, String> r = new LinkedHashMap<String, String>();
		String s = meta();
		int i = s.indexOf("\"variants\"");
		Matcher m = VAR.matcher(i >= 0 ? s.substring(i) : "");
		while (m.find()) r.put(m.group(1), m.group(2));
		return r;
	}

	public static String variantOf(String file) { String v = variants().get(file); return v == null ? "classic" : v; }

	public static synchronized void setVariant(String file, String variant) throws IOException {
		Map<String, String> v = variants();
		v.put(file, "slim".equals(variant) ? "slim" : "classic");
		writeMeta(selected(), v);
	}

	public static synchronized void setSelected(String file, String variant) throws IOException {
		Map<String, String> v = variants();
		if (variant != null) v.put(file, "slim".equals(variant) ? "slim" : "classic");
		writeMeta(file, v);
	}

	private static String esc(String s) { return s.replace("\\", "\\\\").replace("\"", "\\\""); }

	private static void writeMeta(String selected, Map<String, String> v) throws IOException {
		if (dir == null) throw new IOException("Dossier de skins inconnu.");
		StringBuilder b = new StringBuilder("{\"selected\":");
		b.append(selected == null ? "null" : "\"" + esc(selected) + "\"").append(",\"variants\":{");
		boolean first = true;
		for (Map.Entry<String, String> e : v.entrySet()) { if (!first) b.append(','); first = false; b.append('"').append(esc(e.getKey())).append("\":\"").append(e.getValue()).append('"'); }
		b.append("}}");
		Files.createDirectories(dir);
		Files.write(dir.resolve("_skins.json"), b.toString().getBytes(StandardCharsets.UTF_8));
	}
}
