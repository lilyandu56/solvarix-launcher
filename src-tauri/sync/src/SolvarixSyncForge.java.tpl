package com.solvarixmods.solvarixsync;

import java.io.*;
import java.net.Socket;
import @PK@.Mod;

@USE@
public class SolvarixSyncForge {
	public SolvarixSyncForge() {
		String p = System.getProperty("solvarix.sync.port");
		if (p == null) return;
		final int port = Integer.parseInt(p);
		Thread t = new Thread(new Runnable() { public void run() { loop(port); } }, "SolvarixSync");
		t.setDaemon(true);
		t.start();
	}

	static void loop(int port) {
		try {
			Socket s = new Socket("127.0.0.1", port);
			PrintWriter o = new PrintWriter(new OutputStreamWriter(s.getOutputStream(), "UTF-8"), true);
			BufferedReader r = new BufferedReader(new InputStreamReader(s.getInputStream(), "UTF-8"));
			o.println("hello");
			while (r.readLine() != null) { }
		} catch (Exception e) {
		}
	}
}