package com.solvarixmods.solvarixsync;

import java.io.*;
import java.net.*;

/** Echange de capes entre deux clients SolvarixSync, en TCP direct, sans serveur central.
 *  Protocole : magic int | uuid (1 octet de longueur + UTF-8) | longueur int | PNG.
 *  Les deux pairs envoient d'abord leur cape puis lisent celle de l'autre (symetrique). Java 8. */
public final class SolvarixCapeNet {
	static final int MAGIC = 0x53584331; // "SXC1"
	public static final int MAX_PNG = 64 * 1024;

	public static final class Result {
		public final String uuid;
		public final byte[] png;
		Result(String uuid, byte[] png) { this.uuid = uuid; this.png = png; }
	}

	static boolean isPng(byte[] b) {
		return b.length > 8 && (b[0] & 0xFF) == 0x89 && b[1] == 'P' && b[2] == 'N' && b[3] == 'G';
	}

	/** Echange sur une socket deja connectee. Lance une IOException si le pair n'est pas SolvarixSync. */
	public static Result exchange(Socket s, String myUuid, byte[] myPng, int timeoutMs) throws IOException {
		if (myPng.length > MAX_PNG || !isPng(myPng)) throw new IOException("cape locale invalide");
		byte[] id = myUuid.getBytes("UTF-8");
		if (id.length > 64) throw new IOException("uuid trop long");
		s.setSoTimeout(timeoutMs);
		DataOutputStream out = new DataOutputStream(new BufferedOutputStream(s.getOutputStream()));
		out.writeInt(MAGIC);
		out.writeByte(id.length);
		out.write(id);
		out.writeInt(myPng.length);
		out.write(myPng);
		out.flush();

		DataInputStream in = new DataInputStream(new BufferedInputStream(s.getInputStream()));
		if (in.readInt() != MAGIC) throw new IOException("pair non SolvarixSync");
		byte[] rid = new byte[in.readUnsignedByte()];
		in.readFully(rid);
		int len = in.readInt();
		if (len <= 0 || len > MAX_PNG) throw new IOException("cape distante trop grande ou vide");
		byte[] png = new byte[len];
		in.readFully(png);
		if (!isPng(png)) throw new IOException("cape distante invalide");
		return new Result(new String(rid, "UTF-8"), png);
	}

	/** Client : se connecte a un pair (host:port) et echange. */
	public static Result connect(String host, int port, String myUuid, byte[] myPng, int timeoutMs) throws IOException {
		Socket s = new Socket();
		try {
			s.connect(new InetSocketAddress(host, port), timeoutMs);
			return exchange(s, myUuid, myPng, timeoutMs);
		} finally {
			try { s.close(); } catch (IOException e) { }
		}
	}

	/** Serveur ephemere : attend un pair pendant timeoutMs, echange, puis ferme. Renvoie null si personne ne vient.
	 *  Le port est choisi par le systeme (passer 0) ; on le connait via ServerSocket. */
	public static Result acceptOnce(ServerSocket ss, String myUuid, byte[] myPng, int timeoutMs) throws IOException {
		ss.setSoTimeout(timeoutMs);
		Socket s;
		try { s = ss.accept(); } catch (SocketTimeoutException e) { return null; }
		try { return exchange(s, myUuid, myPng, timeoutMs); }
		finally { try { s.close(); } catch (IOException e) { } }
	}
}