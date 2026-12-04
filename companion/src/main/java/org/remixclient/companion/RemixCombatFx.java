package org.remixclient.companion;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.particles.ParticleTypes;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.phys.Vec3;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.List;
import java.util.concurrent.ThreadLocalRandom;

/**
 * Combat feedback that is not tied to a movable panel: the kill burst, the golden fountain when
 * a totem pops and the floating damage numbers near the crosshair.
 *
 * <p>Everything here is client-side only: particles are local, numbers come from reading the
 * attacked entity's health, so nothing extra is ever sent to the server.</p>
 */
final class RemixCombatFx {

    static final RemixCombatFx INSTANCE = new RemixCombatFx();

    private static final long KILL_GRACE_MS = 3000L;
    private static final long FLOATER_TTL_MS = 800L;
    private static final int MAX_FLOATERS = 4;
    private static final int TOTEM_PARTICLES = 24;

    /** The entity the player last swung at, with the health seen at that moment. */
    private LivingEntity attacked;
    private long attackedAt = -1L;
    private float lastSeenHealth = -1.0f;

    private final List<Floater> floaters = new ArrayList<>();

    private RemixCombatFx() {
    }

    private static final class Floater {
        final String text;
        final int color;
        final long bornAt;

        Floater(String text, int color, long bornAt) {
            this.text = text;
            this.color = color;
            this.bornAt = bornAt;
        }
    }

    /** Called from the pre-attack callback: arms kill/damage tracking for the swing target. */
    void recordAttack(Minecraft client, LivingEntity target) {
        float health = target.getHealth();
        if (attacked != target || attackedAt < 0L || lastSeenHealth < 0.0f) {
            lastSeenHealth = health;
        }
        // An instant kill between two frames must not go unnoticed: if the health we just
        // read is already zero, treat it as the death we caused.
        lastSeenHealth = health;
        attacked = target;
        attackedAt = System.currentTimeMillis();
    }

    /** Called once per client tick. */
    void tick(Minecraft client, RemixConfig config) {
        LocalPlayer player = client.player;
        if (player == null || client.level == null) {
            floaters.clear();
            attacked = null;
            return;
        }

        long now = System.currentTimeMillis();
        if (attacked != null && now - attackedAt <= KILL_GRACE_MS) {
            float health = attacked.isRemoved() ? 0.0f : attacked.getHealth();
            if (lastSeenHealth >= 0.0f && health < lastSeenHealth) {
                if (config.damageNumbers) {
                    float amount = lastSeenHealth - health;
                    addFloater(String.format("%.1f", amount), config.damageNumbersColor, now);
                }
                lastSeenHealth = health;
            }
            if (health <= 0.0f && config.killEffect) {
                burst(client, attacked.position(), config.killEffectColor, 16, true);
                attacked = null;
            }
        } else if (attacked != null) {
            attacked = null;
        }

        Iterator<Floater> it = floaters.iterator();
        while (it.hasNext()) {
            if (now - it.next().bornAt > FLOATER_TTL_MS) {
                it.remove();
            }
        }
    }

    /** Golden fountain under the player when one of their totems pops. */
    void totemBurst(Minecraft client, RemixConfig config) {
        if (!config.totemBurst || client.level == null || client.player == null) {
            return;
        }
        Vec3 feet = client.player.position();
        ThreadLocalRandom random = ThreadLocalRandom.current();
        for (int i = 0; i < TOTEM_PARTICLES; i++) {
            double angle = Math.PI * 2.0 * i / TOTEM_PARTICLES;
            double vx = Math.cos(angle) * 0.12 + random.nextDouble(-0.04, 0.04);
            double vy = 0.30 + random.nextDouble(0.0, 0.20);
            double vz = Math.sin(angle) * 0.12 + random.nextDouble(-0.04, 0.04);
            client.level.addParticle(ParticleTypes.TOTEM_OF_UNDYING,
                    feet.x, feet.y + 0.1, feet.z, vx, vy, vz);
        }
        burst(client, feet.add(0.0, 1.0, 0.0), RemixDraw.GOLD, 10, false);
    }

    /** Floating damage numbers, drawn rising from the crosshair centre. */
    void renderFloaters(GuiGraphicsExtractor context, Minecraft client) {
        if (floaters.isEmpty()) {
            return;
        }
        Font font = client.font;
        long now = System.currentTimeMillis();
        int centerX = client.getWindow().getGuiScaledWidth() / 2;
        int centerY = client.getWindow().getGuiScaledHeight() / 2;

        int slot = 0;
        for (Floater floater : floaters) {
            float age = (now - floater.bornAt) / (float) FLOATER_TTL_MS;
            int alpha = Math.max(0, Math.min(255, (int) ((1.0f - age) * 255)));
            int rise = Math.round(age * 18.0f);
            int x = centerX + 14 + slot * 16;
            int y = centerY - 12 - rise;
            String label = "-" + floater.text;
            context.text(font, label, x, y, RemixDraw.alpha(floater.color, alpha), true);
            slot++;
        }
    }

    private void addFloater(String text, int color, long now) {
        // Newest at the end; the render slots follow that order so old numbers drift away.
        floaters.add(new Floater(text, color, now));
        while (floaters.size() > MAX_FLOATERS) {
            floaters.remove(0);
        }
    }

    private static void burst(Minecraft client, Vec3 point, int rgb, int count, boolean strong) {
        // Same ring burst RemixHitEffects uses, so the two effects share one language.
        var dust = new net.minecraft.core.particles.DustParticleOptions(
                rgb, strong ? 1.2f : 0.9f);
        ThreadLocalRandom random = ThreadLocalRandom.current();
        for (int i = 0; i < count; i++) {
            double angle = Math.PI * 2.0 * i / count;
            double vx = Math.cos(angle) * 0.20 + random.nextDouble(-0.03, 0.03);
            double vy = 0.14 + random.nextDouble(0.0, 0.12);
            double vz = Math.sin(angle) * 0.20 + random.nextDouble(-0.03, 0.03);
            client.level.addParticle(dust, point.x, point.y, point.z, vx, vy, vz);
        }
    }
}
