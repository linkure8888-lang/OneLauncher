package org.remixclient.companion;

import com.mojang.blaze3d.platform.InputConstants;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.input.KeyEvent;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

import java.util.ArrayList;
import java.util.List;

/**
 * The companion settings screen, drawn entirely by us in the Remix look — the OneConfig window
 * is no longer reachable for players.
 *
 * <p>A single scrollable column of rows: a switch row toggles a field, a slider row drags a
 * number. Every row reads and writes the live {@link RemixConfig} fields and saves the config
 * on the way out, exactly like the HUD editor does.</p>
 */
public class RemixSettingsScreen extends Screen {

    private static final int ACCENT = 0xFF7C5CFF;
    private static final int COLOR_TEXT = 0xFFF2F2F7;
    private static final int COLOR_TEXT_DIM = 0xFF8B8B9A;
    private static final int COLOR_PANEL = 0x50101018;
    private static final int COLOR_BACKDROP = 0x66000000;
    private static final int COLOR_TRACK = 0xFF2A2A36;
    private static final int COLOR_KNOB = 0xFFF2F2F7;

    private static final int ROW_HEIGHT = 26;
    private static final int SIDE = 24;
    private static final int TOGGLE_W = 30;
    private static final int TOGGLE_H = 14;
    private static final int SLIDER_W = 70;

    private final RemixConfig config;
    private final List<Row> rows = new ArrayList<>();
    private float scroll = 0.0f;
    private Slider dragging;

    /** One line of the settings column; each variant reads and writes its own field. */
    private interface Row {
        int height();

        void draw(GuiGraphicsExtractor context, Font font, int x, int y, int w, int mouseX, int mouseY);

        /** Clicked with the left button; returns true when the click was handled. */
        boolean click(int x, int y, int w, int mouseX, int mouseY);

        default void drag(int mouseX) {
        }

        default void release() {
        }

        default boolean dragging() {
            return false;
        }
    }

    private record Section(String title) implements Row {
        @Override
        public int height() {
            return 22;
        }

        @Override
        public void draw(GuiGraphicsExtractor context, Font font, int x, int y, int w, int mx, int my) {
            context.text(font, title, x, y + 6, ACCENT, true);
        }

        @Override
        public boolean click(int x, int y, int w, int mouseX, int mouseY) {
            return false;
        }
    }

    private final class Toggle implements Row {
        private final String field;
        private final java.util.function.Function<RemixConfig, Boolean> get;
        private final java.util.function.BiConsumer<RemixConfig, Boolean> set;

        Toggle(String field, java.util.function.Function<RemixConfig, Boolean> get,
               java.util.function.BiConsumer<RemixConfig, Boolean> set) {
            this.field = field;
            this.get = get;
            this.set = set;
        }

        @Override
        public int height() {
            return ROW_HEIGHT + 6;
        }

        @Override
        public void draw(GuiGraphicsExtractor context, Font font, int x, int y, int w, int mx, int my) {
            context.fill(x, y, x + w, y + ROW_HEIGHT, COLOR_PANEL);
            context.text(font, RemixDescriptions.label(field), x + 8, y + 2, COLOR_TEXT, true);
            context.text(font, RemixDescriptions.description(field), x + 8, y + 13, COLOR_TEXT_DIM, false);

            boolean on = get.apply(config);
            int kx = x + w - TOGGLE_W - 8;
            int ky = y + (ROW_HEIGHT - TOGGLE_H) / 2;
            context.fill(kx, ky, kx + TOGGLE_W, ky + TOGGLE_H, on ? ACCENT : COLOR_TRACK);
            int knobX = on ? kx + TOGGLE_W - TOGGLE_H : kx;
            context.fill(knobX + 1, ky + 1, knobX + TOGGLE_H - 1, ky + TOGGLE_H - 1, COLOR_KNOB);
        }

        @Override
        public boolean click(int x, int y, int w, int mouseX, int mouseY) {
            set.accept(config, !get.apply(config));
            return true;
        }
    }

    private final class Slider implements Row {
        private final String field;
        private final int min;
        private final int max;
        private final java.util.function.Function<RemixConfig, Integer> get;
        private final java.util.function.BiConsumer<RemixConfig, Integer> set;

        Slider(String field, int min, int max,
               java.util.function.Function<RemixConfig, Integer> get,
               java.util.function.BiConsumer<RemixConfig, Integer> set) {
            this.field = field;
            this.min = min;
            this.max = max;
            this.get = get;
            this.set = set;
        }

        private float value() {
            return (get.apply(config) - min) / (float) (max - min);
        }

        @Override
        public int height() {
            return ROW_HEIGHT + 6;
        }

        @Override
        public void draw(GuiGraphicsExtractor context, Font font, int x, int y, int w, int mx, int my) {
            context.fill(x, y, x + w, y + ROW_HEIGHT, COLOR_PANEL);
            String label = RemixDescriptions.label(field) + " · " + get.apply(config);
            context.text(font, label, x + 8, y + 2, COLOR_TEXT, true);
            context.text(font, RemixDescriptions.description(field), x + 8, y + 13, COLOR_TEXT_DIM, false);

            int tx = x + w - SLIDER_W - 8;
            int ty = y + (ROW_HEIGHT - TOGGLE_H) / 2;
            context.fill(tx, ty, tx + SLIDER_W, ty + TOGGLE_H, COLOR_TRACK);
            int filled = Math.round(SLIDER_W * value());
            context.fill(tx, ty, tx + filled, ty + TOGGLE_H, ACCENT);
            int knobX = tx + Math.round((SLIDER_W - TOGGLE_H) * value());
            context.fill(knobX + 1, ty + 1, knobX + TOGGLE_H - 1, ty + TOGGLE_H - 1, COLOR_KNOB);
        }

        @Override
        public boolean click(int x, int y, int w, int mouseX, int mouseY) {
            applyFromMouse(x, w, mouseX);
            dragging = this;
            return true;
        }

        @Override
        public void drag(int mouseX) {
            applyFromMouse(0, 0, mouseX);
        }

        @Override
        public boolean dragging() {
            return dragging == this;
        }

        /** The slider track sits at a fixed offset from the right edge of the row. */
        private void applyFromMouse(int rowX, int rowW, int mouseX) {
            Minecraft client = Minecraft.getInstance();
            int w = client.getWindow().getGuiScaledWidth();
            int trackX = w / 2 + contentWidth() / 2 - SLIDER_W - 8;
            float ratio = (mouseX - trackX) / (float) (SLIDER_W - TOGGLE_H);
            int value = Math.round(min + Math.max(0.0f, Math.min(1.0f, ratio)) * (max - min));
            set.accept(config, value);
        }
    }

    public RemixSettingsScreen(RemixConfig config) {
        super(RemixLang.component("settings.title"));
        this.config = config;
    }

    private int contentWidth() {
        return Math.min(420, width - 2 * SIDE);
    }

    @Override
    protected void init() {
        rows.clear();
        rows.add(new Section(RemixLang.tr("settings.section.effects")));
        rows.add(new Toggle("hitEffects", c -> c.hitEffects, (c, v) -> c.hitEffects = v));
        rows.add(new Slider("hitParticleCount", RemixConfig.MIN_HIT_PARTICLES, RemixConfig.MAX_HIT_PARTICLES,
                c -> c.hitParticleCount, (c, v) -> c.hitParticleCount = v));
        rows.add(new Toggle("jumpCircles", c -> c.jumpCircles, (c, v) -> c.jumpCircles = v));
        rows.add(new Toggle("trails", c -> c.trails, (c, v) -> c.trails = v));
        rows.add(new Toggle("killEffect", c -> c.killEffect, (c, v) -> c.killEffect = v));
        rows.add(new Toggle("totemBurst", c -> c.totemBurst, (c, v) -> c.totemBurst = v));
        rows.add(new Toggle("damageNumbers", c -> c.damageNumbers, (c, v) -> c.damageNumbers = v));
        rows.add(new Toggle("lowHpEnabled", c -> c.lowHpEnabled, (c, v) -> c.lowHpEnabled = v));
        rows.add(new Slider("lowHpPercent", RemixConfig.MIN_LOW_HP, RemixConfig.MAX_LOW_HP,
                c -> c.lowHpPercent, (c, v) -> c.lowHpPercent = v));

        rows.add(new Section(RemixLang.tr("settings.section.crosshair")));
        rows.add(new Toggle("showCrosshair", c -> c.showCrosshair, (c, v) -> c.showCrosshair = v));
        rows.add(new Toggle("crosshairDot", c -> c.crosshairDot, (c, v) -> c.crosshairDot = v));
        rows.add(new Toggle("crosshairOutline", c -> c.crosshairOutline, (c, v) -> c.crosshairOutline = v));
        rows.add(new Toggle("crosshairHitTint", c -> c.crosshairHitTint, (c, v) -> c.crosshairHitTint = v));
        rows.add(new Slider("crosshairGap", RemixConfig.MIN_GAP, RemixConfig.MAX_GAP,
                c -> c.crosshairGap, (c, v) -> c.crosshairGap = v));
        rows.add(new Slider("crosshairLength", RemixConfig.MIN_LENGTH, RemixConfig.MAX_LENGTH,
                c -> c.crosshairLength, (c, v) -> c.crosshairLength = v));
        rows.add(new Slider("crosshairThickness", RemixConfig.MIN_THICKNESS, RemixConfig.MAX_THICKNESS,
                c -> c.crosshairThickness, (c, v) -> c.crosshairThickness = v));
        rows.add(new Slider("opacity", RemixConfig.MIN_OPACITY, RemixConfig.MAX_OPACITY,
                c -> c.opacity, (c, v) -> c.opacity = v));

        rows.add(new Section(RemixLang.tr("settings.section.utils")));
        rows.add(new Toggle("toggleSprint", c -> c.toggleSprint, (c, v) -> c.toggleSprint = v));
        rows.add(new Toggle("fullBrightness", c -> c.fullBrightness, (c, v) -> c.fullBrightness = v));
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor context, int mouseX, int mouseY, float delta) {
        Font font = this.font;
        context.fill(0, 0, width, height, COLOR_BACKDROP);

        int contentW = contentWidth();
        int x = width / 2 - contentW / 2;

        Component title = RemixLang.component("settings.title");
        context.centeredText(font, title, width / 2, 8, COLOR_TEXT);

        int contentTop = 26;
        int viewport = height - contentTop - 30;
        int total = 0;
        for (Row row : rows) {
            total += row.height() + 4;
        }
        int maxScroll = Math.max(0, total - viewport);
        scroll = Math.max(0.0f, Math.min(maxScroll, scroll));

        int y = contentTop - Math.round(scroll);
        for (Row row : rows) {
            if (y + row.height() >= contentTop && y <= contentTop + viewport) {
                row.draw(context, font, x, y, contentW, mouseX, mouseY);
            }
            y += row.height() + 4;
        }

        Component hint = RemixLang.component("settings.hint");
        context.centeredText(font, hint, width / 2, height - 14, COLOR_TEXT_DIM);
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubleClick) {
        int contentW = contentWidth();
        int x = width / 2 - contentW / 2;
        int contentTop = 26;
        int viewport = height - contentTop - 30;
        int y = contentTop - Math.round(scroll);
        for (Row row : rows) {
            int h = row.height();
            if (event.y() >= y && event.y() < y + h
                    && event.x() >= x && event.x() <= x + contentW
                    && event.y() >= contentTop && event.y() <= contentTop + viewport) {
                if (row.click(x, y, contentW, (int) event.x(), (int) event.y())) {
                    config.save();
                    return true;
                }
            }
            y += h + 4;
        }
        return super.mouseClicked(event, doubleClick);
    }

    @Override
    public boolean mouseDragged(MouseButtonEvent event, double deltaX, double deltaY) {
        for (Row row : rows) {
            if (row.dragging()) {
                row.drag((int) event.x());
                config.save();
                return true;
            }
        }
        return super.mouseDragged(event, deltaX, deltaY);
    }

    @Override
    public boolean mouseReleased(MouseButtonEvent event) {
        dragging = null;
        return super.mouseReleased(event);
    }

    @Override
    public boolean mouseScrolled(double mouseX, double mouseY, double horizontal, double vertical) {
        scroll -= (float) vertical * 24.0f;
        return true;
    }

    @Override
    public boolean keyPressed(KeyEvent event) {
        if (event.key() == InputConstants.KEY_H) {
            // H is the HUD editor key: jump straight there from the settings.
            Minecraft client = Minecraft.getInstance();
            client.setScreenAndShow(new RemixHudEditorScreen(config));
            return true;
        }
        return super.keyPressed(event);
    }

    @Override
    public void removed() {
        config.save();
        super.removed();
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
