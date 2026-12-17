package org.remixclient.companion.effects;

/**
 * Client-side render effects the player can switch on in the launcher.
 *
 * <p>These are not HUD panels: they change how the world is drawn, so they live
 * outside {@code RemixModule} and are driven by mixins. Every effect reads its
 * switch through this class, which keeps the mixins free of config details and
 * lets one place report what is actually active.</p>
 *
 * <p>All switches default to off. The launcher writes them into the shared
 * {@code config/remix-companion.json} only after the player turns one on.</p>
 */
public final class RemixEffects {

    private static volatile boolean clearWater;

    private RemixEffects() {
    }

    public static boolean isClearWater() {
        return clearWater;
    }

    /**
     * Applies the switch coming from the config. Called once the config is
     * loaded, never from a render thread on its own.
     */
    public static void setClearWater(boolean enabled) {
        clearWater = enabled;
    }
}
