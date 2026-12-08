package org.remixclient.companion;

import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.network.chat.Component;

import java.util.ArrayDeque;
import java.util.Iterator;

/**
 * Performance panel: FPS, server latency and left-clicks per second in one small block.
 *
 * <p>Every row hides itself while its value is unavailable (no server connection, no clicks in
 * the last second), so the panel shrinks instead of showing dashes.</p>
 */
final class RemixPerf implements RemixModule {

    static final RemixPerf INSTANCE = new RemixPerf();

    private static final long CPS_WINDOW_MS = 1000L;
    private static final int ROW_HEIGHT = 10;
    /**
     * Upper bound of the click buffer. The panel can be switched off for a whole session,
     * and the pre-attack callback keeps buffering in the meantime, so the deque has to be
     * capped: one entry per swing attempt forever would grow without limit.
     */
    private static final int MAX_CLICKS = 64;

    /** Attack timestamps, used to count clicks inside the last second. Client thread only. */
    private static final ArrayDeque<Long> CLICKS = new ArrayDeque<>();

    private RemixPerf() {
    }

    /** Called from the pre-attack callback: one entry per real swing attempt. */
    static void recordClick() {
        long now = System.currentTimeMillis();
        // Pruning happens here, not while drawing: render must not mutate shared state,
        // and width()/height()/render() would each prune the same buffer every frame.
        discardExpired(now);
        CLICKS.addLast(now);
        while (CLICKS.size() > MAX_CLICKS) {
            CLICKS.removeFirst();
        }
    }

    private static void discardExpired(long now) {
        Iterator<Long> it = CLICKS.iterator();
        while (it.hasNext()) {
            if (now - it.next() > CPS_WINDOW_MS) {
                it.remove();
            } else {
                // Entries are appended in time order, so the first live one ends the scan.
                break;
            }
        }
    }

    @Override
    public String id() {
        return "perf";
    }

    @Override
    public Component title() {
        return RemixLang.component("module.perf");
    }

    @Override
    public boolean enabled(RemixConfig config) {
        return config.showPerf;
    }

    @Override
    public void setEnabled(RemixConfig config, boolean enabled) {
        config.showPerf = enabled;
    }

    @Override
    public int width(Minecraft client, RemixConfig config) {
        Font font = client.font;
        int max = 0;
        for (Line line : lines(client)) {
            max = Math.max(max, font.width(line.text));
        }
        return Math.max(max, 28) + 6;
    }

    @Override
    public int height(Minecraft client, RemixConfig config) {
        return lines(client).size() * ROW_HEIGHT;
    }

    @Override
    public void render(GuiGraphicsExtractor context, Minecraft client, RemixConfig config) {
        Font font = client.font;
        int backgroundAlpha = config.backgroundAlpha();
        int y = 0;
        for (Line line : lines(client)) {
            RemixDraw.line(context, font, line.text, 0, y, line.color, backgroundAlpha);
            y += ROW_HEIGHT;
        }
    }

    @Override
    public Origin defaultOrigin(Minecraft client, RemixConfig config) {
        return new Origin(4, 4);
    }

    private java.util.List<Line> lines(Minecraft client) {
        java.util.List<Line> lines = new java.util.ArrayList<>(3);

        lines.add(new Line(client.getFps() + " FPS", RemixDraw.GREEN));

        if (client.player != null && client.getConnection() != null) {
            var info = client.getConnection().getPlayerInfo(client.player.getUUID());
            if (info != null) {
                lines.add(new Line(info.getLatency() + " ms", RemixDraw.TEXT));
            }
        }

        int cps = clicksInWindow(System.currentTimeMillis());
        if (cps > 0) {
            lines.add(new Line(cps + " CPS", RemixDraw.YELLOW));
        }
        return lines;
    }

    /** Clicks in the last second, without touching the buffer. */
    private static int clicksInWindow(long now) {
        int count = 0;
        for (long time : CLICKS) {
            if (now - time <= CPS_WINDOW_MS) {
                count++;
            }
        }
        return count;
    }

    private record Line(String text, int color) {
    }
}
