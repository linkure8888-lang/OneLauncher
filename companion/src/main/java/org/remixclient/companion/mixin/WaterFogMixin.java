package org.remixclient.companion.mixin;

import net.minecraft.client.Camera;
import net.minecraft.client.DeltaTracker;
import net.minecraft.client.multiplayer.ClientLevel;
import net.minecraft.client.renderer.fog.FogData;
import net.minecraft.client.renderer.fog.FogRenderer;
import net.minecraft.world.level.material.FogType;
import org.remixclient.companion.effects.RemixEffects;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/**
 * Clear Water: pulls the underwater fog wall back so the player can see further
 * while submerged.
 *
 * <p>{@code setupFog} is the widest seam available here: it is public, it
 * returns the finished {@code FogData} instead of writing vertices, and it runs
 * once per frame rather than per block. Only the underwater case is touched —
 * lava and powder snow keep their vanilla density, because those are a warning
 * the player relies on, not an annoyance.</p>
 */
@Mixin(FogRenderer.class)
public class WaterFogMixin {

    /**
     * How far past the vanilla wall the water stays visible. Vanilla ends the
     * underwater view at a few blocks; this adds a fixed margin so the effect is
     * noticeable without turning the ocean into glass.
     */
    private static final float CLEAR_WATER_MARGIN = 64.0f;

    @Inject(method = "setupFog", at = @At("RETURN"), cancellable = true)
    private void remix$clearWater(Camera camera, int renderDistance, DeltaTracker delta,
                                  float tickDelta, ClientLevel level,
                                  CallbackInfoReturnable<FogData> callback) {
        if (!RemixEffects.isClearWater() || camera == null) {
            return;
        }
        FogData fog = callback.getReturnValue();
        if (fog == null) {
            return;
        }

        // The camera reports the fluid it sits in; anything but water keeps the
        // vanilla density untouched.
        if (camera.getFluidInCamera() != FogType.WATER) {
            return;
        }

        float envEnd = fog.environmentalEnd;
        float distEnd = fog.renderDistanceEnd;
        fog.environmentalEnd = Math.max(envEnd, envEnd + CLEAR_WATER_MARGIN);
        fog.renderDistanceEnd = Math.max(distEnd, distEnd + CLEAR_WATER_MARGIN);
        callback.setReturnValue(fog);
    }
}
