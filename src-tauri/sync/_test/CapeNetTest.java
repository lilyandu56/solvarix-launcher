import com.solvarixmods.solvarixsync.SolvarixCapeNet;
import java.awt.image.BufferedImage;
import java.io.*;
import java.net.*;
import javax.imageio.ImageIO;

public class CapeNetTest {
	static byte[] png(int seed) throws IOException {
		BufferedImage img = new BufferedImage(64, 32, BufferedImage.TYPE_INT_ARGB);
		for (int x = 0; x < 64; x++) for (int y = 0; y < 32; y++) img.setRGB(x, y, 0xFF000000 | ((x * 4 + seed) << 8) | (y * 7));
		ByteArrayOutputStream b = new ByteArrayOutputStream();
		ImageIO.write(img, "png", b);
		return b.toByteArray();
	}
	static void check(boolean ok, String what) { System.out.println((ok ? "OK   " : "FAIL ") + what); if (!ok) failures++; }
	static int failures = 0;

	public static void main(String[] a) throws Exception {
		final byte[] capeA = png(1), capeB = png(2);

		// 1) echange complet : A serveur ephemere, B client
		final ServerSocket ss = new ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"));
		final SolvarixCapeNet.Result[] gotA = new SolvarixCapeNet.Result[1];
		final Exception[] errA = new Exception[1];
		Thread ta = new Thread(new Runnable() { public void run() {
			try { gotA[0] = SolvarixCapeNet.acceptOnce(ss, "uuid-A", capeA, 5000); } catch (Exception e) { errA[0] = e; }
		} });
		ta.start();
		SolvarixCapeNet.Result gotB = SolvarixCapeNet.connect("127.0.0.1", ss.getLocalPort(), "uuid-B", capeB, 5000);
		ta.join();
		check(errA[0] == null, "pas d'erreur cote serveur");
		check(gotA[0] != null && gotA[0].uuid.equals("uuid-B"), "A recoit l'uuid de B");
		check(gotA[0] != null && java.util.Arrays.equals(gotA[0].png, capeB), "A recoit exactement la cape de B");
		check(gotB.uuid.equals("uuid-A"), "B recoit l'uuid de A");
		check(java.util.Arrays.equals(gotB.png, capeA), "B recoit exactement la cape de A");
		ss.close();

		// 2) personne ne se connecte : retour null apres le delai
		ServerSocket s2 = new ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"));
		check(SolvarixCapeNet.acceptOnce(s2, "uuid-A", capeA, 300) == null, "pas de pair -> null (pas de blocage)");
		s2.close();

		// 3) pair qui n'est pas SolvarixSync : doit echouer proprement
		final ServerSocket s3 = new ServerSocket(0, 5, InetAddress.getByName("127.0.0.1"));
		Thread junk = new Thread(new Runnable() { public void run() {
			try { Socket c = s3.accept(); c.getOutputStream().write("HTTP/1.1 200 OK\r\n\r\n".getBytes()); c.getOutputStream().flush(); Thread.sleep(300); c.close(); } catch (Exception e) { }
		} });
		junk.start();
		boolean rejected = false;
		try { SolvarixCapeNet.connect("127.0.0.1", s3.getLocalPort(), "uuid-A", capeA, 2000); } catch (IOException e) { rejected = true; }
		check(rejected, "un pair non SolvarixSync est refuse");
		s3.close();

		// 4) cape trop grande ou non-PNG : refusee avant envoi
		boolean bigRefused = false;
		try { SolvarixCapeNet.connect("127.0.0.1", 9, "uuid-A", new byte[SolvarixCapeNet.MAX_PNG + 1], 200); } catch (IOException e) { bigRefused = true; }
		check(bigRefused, "cape locale trop grande refusee");
		boolean notPng = false;
		try { SolvarixCapeNet.connect("127.0.0.1", 9, "uuid-A", new byte[]{1,2,3,4,5,6,7,8,9,10}, 200); } catch (IOException e) { notPng = true; }
		check(notPng, "cape locale non-PNG refusee");

		System.out.println(failures == 0 ? "TOUT OK" : (failures + " echec(s)"));
		System.exit(failures == 0 ? 0 : 1);
	}
}