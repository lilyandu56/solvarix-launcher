package com.solvarixmods.solvarixsync;

import java.io.*;
import java.lang.reflect.Method;
import java.net.Socket;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.loader.api.FabricLoader;

/** SolvarixSync universel (Java 8, aucune classe Minecraft liee a la compilation).
 *  Les commandes « msg » / « reload » passent par reflexion : elles agissent sur Minecraft 26.x (noms non obfusques)
 *  et sont ignorees sans erreur sur les versions plus anciennes. */
public class SolvarixSyncUniversal implements ClientModInitializer {
	private static volatile PrintWriter out;

	public void onInitializeClient() {
		String p = System.getProperty("solvarix.sync.port");
		if (p == null) return;
		final int port = Integer.parseInt(p);
		Thread t = new Thread(new Runnable() { public void run() { loop(port); } }, "SolvarixSync");
		t.setDaemon(true);
		t.start();
		Thread w = new Thread(new Runnable() { public void run() { waitReady(); } }, "SolvarixSync-ready");
		w.setDaemon(true);
		w.start();
		Runtime.getRuntime().addShutdownHook(new Thread(new Runnable() { public void run() { send("bye"); } }));
	}

	static void send(String s) {
		PrintWriter o = out;
		if (o != null) { o.println(s); o.flush(); }
	}

	static Class<?> cls(String n) throws Exception {
		return Class.forName(n, true, SolvarixSyncUniversal.class.getClassLoader());
	}

	static Object mc() {
		try { return cls("net.minecraft.client.Minecraft").getMethod("getInstance").invoke(null); } catch (Throwable e) { return null; }
	}

	static Method find(Class<?> c, String name, int n) {
		for (Method m : c.getMethods()) if (m.getName().equals(name) && m.getParameterTypes().length == n) return m;
		return null;
	}

	static void waitReady() {
		try {
			for (int i = 0; i < 600; i++) {
				Thread.sleep(500);
				Object m = mc();
				if (m == null) continue;
				Method o = find(m.getClass(), "getOverlay", 0);
				if (o == null) return;
				if (o.invoke(m) == null) { send("ready " + FabricLoader.getInstance().getAllMods().size()); return; }
			}
		} catch (Throwable e) {
		}
	}

	static void loop(int port) {
		try {
			Socket s = new Socket("127.0.0.1", port);
			out = new PrintWriter(new OutputStreamWriter(s.getOutputStream(), "UTF-8"), true);
			BufferedReader r = new BufferedReader(new InputStreamReader(s.getInputStream(), "UTF-8"));
			send("hello " + FabricLoader.getInstance().getAllMods().size());
			String l;
			while ((l = r.readLine()) != null) handle(l);
		} catch (Exception e) {
		} finally {
			out = null;
		}
	}

	static void handle(final String l) {
		final Object m = mc();
		if (m == null) return;
		try {
			Method ex = find(m.getClass(), "execute", 1);
			if (ex == null) return;
			if (l.equals("reload")) {
				ex.invoke(m, new Runnable() { public void run() {
					try { find(m.getClass(), "reloadResourcePacks", 0).invoke(m); } catch (Throwable e) { }
				} });
			} else if (l.startsWith("msg ")) {
				final String txt = "[SolvarixLauncher] " + l.substring(4);
				ex.invoke(m, new Runnable() { public void run() {
					try {
						Object pl = m.getClass().getField("player").get(m);
						if (pl == null) return;
						Object comp = cls("net.minecraft.network.chat.Component").getMethod("literal", String.class).invoke(null, txt);
						find(pl.getClass(), "sendSystemMessage", 1).invoke(pl, comp);
					} catch (Throwable e) { }
				} });
			}
		} catch (Throwable e) {
		}
	}
}