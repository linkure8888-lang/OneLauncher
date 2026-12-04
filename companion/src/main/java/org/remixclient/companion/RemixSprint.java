package org.remixclient.companion;

import net.minecraft.client.Minecraft;
import net.minecraft.client.player.LocalPlayer;

/**
 * Toggle sprint: keeps the player sprinting while walking forward, without holding the sprint
 * key. Sneaking, eating, drinking or a near-empty hunger bar all pause it, exactly like the
 * vanilla sprint rules.
 */
final class RemixSprint {

    private RemixSprint() {
    }

    /** Called once per client tick. */
    static void tick(Minecraft client, RemixConfig config) {
        if (!config.toggleSprint) {
            return;
        }
        LocalPlayer player = client.player;
        if (player == null || player.isSprinting() || player.isCrouching() || player.isUsingItem()) {
            return;
        }
        // Only auto-sprint when the player actually walks forward: standing still or
        // strafing must never gain speed by itself.
        if (player.zza > 0.5f) {
            player.setSprinting(true);
        }
    }
}
