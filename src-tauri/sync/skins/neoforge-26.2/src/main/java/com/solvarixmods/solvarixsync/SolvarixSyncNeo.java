package com.solvarixmods.solvarixsync;

import net.neoforged.api.distmarker.Dist;
import net.neoforged.fml.ModList;
import net.neoforged.fml.common.Mod;
import net.neoforged.fml.loading.FMLPaths;

@Mod(value = "solvarixsync", dist = Dist.CLIENT)
public class SolvarixSyncNeo {
	public SolvarixSyncNeo() {
		SyncClient.init(FMLPaths.GAMEDIR.get(), () -> ModList.get().size());
	}
}