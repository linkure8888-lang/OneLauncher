package org.remixclient.companion;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;

/**
 * Low-health warning: a pulsing red border around the whole screen while the player is below the
 * configured health threshold. Purely an overlay, so it never moves with the HUD editor.
 */
final class RemixLowHp {

    private static final int BORDER = 3;
    private static final long PULSE_MS = 900L;

    private RemixLowHp() {
    }

    /** Full-screen overlay entry point, guarded by the same checks as the totem flash. */
    static void render(GuiGraphicsExtractor context, Minecraft client) {
        RemixConfig config = RemixCompanionClient.getConfig();
        if (!config.lowHpEnabled || client.player == null) {
            return;
        }
        float ratio = client.player.getHealth() / Math.max(1.0f, client.player.getMaxHealth());
        if (ratio <= 0.0f || ratio > config.lowHpPercent / 100.0f) {
            return;
        }

        int width = client.getWindow().getGuiScaledWidth();
        int height = client.getWindow().getGuiScaledHeight();
        // Pulse between a calm and an urgent alpha, in sync with the heartbeat speed.
        float pulse = (System.currentTimeMillis() % PULSE_MS) / (float) PULSE_MS;
        int alpha = 70 + Math.round(pulse * 90);
        int color = RemixDraw.alpha(RemixDraw.RED, alpha);

        context.fill(0, 0, width, BORDER, color);
        context.fill(0, height - BORDER, width, height, color);
        context.fill(0, 0, BORDER, height, color);
        context.fill(width - BORDER, 0, width, height, color);
    }
}
