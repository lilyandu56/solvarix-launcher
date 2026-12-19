package com.solvarixmods.solvarixsync;

import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.loader.api.FabricLoader;

public class SolvarixSyncClient implements ClientModInitializer {
	@Override
	public void onInitializeClient() {
		SyncClient.init(FabricLoader.getInstance().getGameDir(), () -> FabricLoader.getInstance().getAllMods().size());
	}
}