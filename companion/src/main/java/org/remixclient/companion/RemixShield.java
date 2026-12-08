package org.remixclient.companion;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;
import net.minecraft.world.item.Items;

/**
 * Shield cooldown panel: shows the seconds left before the shield is usable again after an axe
 * disabled it. Vanilla only greys out the shield icon on the hotbar, which is easy to miss.
 */
final class RemixShield implements RemixModule {

    static final RemixShield INSTANCE = new RemixShield();

    /** Vanilla disables a shield for 100 ticks (5 seconds). */
    private static final float COOLDOWN_SECONDS = 5.0f;
    private static final int ROW_HEIGHT = 10;

    /**
     * Built lazily, never in a class initializer: item stacks cannot be created before the
     * registry components are bound, which is still the case during early client ticks.
     */
    private net.minecraft.world.item.ItemStack shieldStack;

    private RemixShield() {
    }

    @Override
    public String id() {
        return "shield";
    }

    @Override
    public Component title() {
        return RemixLang.component("module.shield");
    }

    @Override
    public boolean enabled(RemixConfig config) {
        return config.showShield;
    }

    @Override
    public void setEnabled(RemixConfig config, boolean enabled) {
        config.showShield = enabled;
    }

    @Override
    public int width(Minecraft client, RemixConfig config) {
        Font font = client.font;
        return font.width(text(client)) + 6;
    }

    /** Collapses to zero height while the shield is ready, so nothing is drawn. */
    @Override
    public int height(Minecraft client, RemixConfig config) {
        return cooldownSeconds(client) > 0.0f ? ROW_HEIGHT : 0;
    }

    @Override
    public void render(GuiGraphicsExtractor context, Minecraft client, RemixConfig config) {
        if (cooldownSeconds(client) <= 0.0f) {
            return;
        }
        Font font = client.font;
        String text = text(client);
        RemixDraw.line(context, font, text, 0, 0, RemixDraw.GOLD, config.backgroundAlpha());
    }

    @Override
    public Origin defaultOrigin(Minecraft client, RemixConfig config) {
        // Above the hotbar centre, where the player already looks in a fight. The panel's
        // left edge goes on the centre so it grows to the right instead of sliding as the
        // countdown text changes width every frame.
        int x = client.getWindow().getGuiScaledWidth() / 2;
        int y = client.getWindow().getGuiScaledHeight();
        return new Origin(x, y - 44);
    }

    private String text(Minecraft client) {
        if (client.player == null) {
            return "";
        }
        float remaining = cooldownSeconds(client);
        String label = RemixLang.tr("hud.shield");
        return label + " " + String.format("%.1f", remaining) + "s";
    }

    private float cooldownSeconds(Minecraft client) {
        // The HUD keeps drawing for the whole game session, so player is null in menus,
        // on the title screen and while the world loads: reading through it here threw and
        // the panel silently vanished from the editor's hit test.
        if (client.player == null) {
            return 0.0f;
        }
        net.minecraft.world.item.ItemStack stack = shieldStackOrNull();
        if (stack == null) {
            return 0.0f;
        }
        float percent = client.player.getCooldowns().getCooldownPercent(stack, 0.0f);
        return Math.max(0.0f, percent * COOLDOWN_SECONDS);
    }

    private net.minecraft.world.item.ItemStack shieldStackOrNull() {
        if (shieldStack != null) {
            return shieldStack;
        }
        try {
            shieldStack = new net.minecraft.world.item.ItemStack(Items.SHIELD);
            return shieldStack;
        } catch (Throwable t) {
            // Registries are not ready yet; the next tick retries.
            return null;
        }
    }
}
