package com.solvarixmods.solvarixsync;

import com.solvarixmods.solvarixsync.core.SxLink;
import net.minecraft.client.Minecraft;
import net.minecraft.world.level.GameType;

/** Compteurs pour les quetes de la boutique du launcher : envoie « q <metrique> <n> » (marche, blocs casses, minutes en monde, Nether / End). */
public final class QuestTracker {
	private static boolean has;
	private static double lx, lz, walk;
	private static int ticks, worldTicks, minedAcc;
	private static String dim = "";

	/** Les quetes ne comptent qu'en survie ou en aventure : jamais en creatif ni en spectateur. */
	private static boolean eligible(Minecraft mc) {
		if (mc.player == null || mc.level == null || mc.gameMode == null) return false;
		final GameType t = mc.gameMode.getPlayerMode();
		return t == GameType.SURVIVAL || t == GameType.ADVENTURE;
	}

	/** Appele a chaque tick client. */
	public static void tick(Minecraft mc) {
		if (!eligible(mc)) { has = false; walk = 0; dim = mc.level == null ? "" : String.valueOf(mc.level.dimension()); return; } // la dimension est suivie meme hors survie : pas de credit Nether / End apres un passage en creatif
		final double x = mc.player.getX(), z = mc.player.getZ();
		if (has && !mc.player.isPassenger()) {
			final double d = Math.sqrt((x - lx) * (x - lx) + (z - lz) * (z - lz));
			if (d < 6) walk += d;                       // on ignore les teleportations
		}
		lx = x; lz = z; has = true;
		final String d = String.valueOf(mc.level.dimension());
		if (!d.equals(dim)) {
			dim = d;
			if (d.contains("the_nether")) SxLink.send("q nether 1");
			else if (d.contains("the_end")) SxLink.send("q end 1");
		}
		if (++worldTicks >= 1200) { worldTicks = 0; SxLink.send("q world_min 1"); SxLink.send("q play_min 1"); }
		if (++ticks >= 100) {
			ticks = 0;
			final int w = (int) walk;
			if (w > 0) { walk -= w; SxLink.send("q walk " + w); }
			if (minedAcc > 0) { SxLink.send("q mined " + minedAcc); minedAcc = 0; }
		}
	}

	/** Un bloc vient d'etre casse par le joueur. */
	public static void mined() { if (eligible(Minecraft.getInstance())) minedAcc++; }
}