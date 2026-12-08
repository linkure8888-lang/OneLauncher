package org.remixclient.companion;

import net.minecraft.client.Minecraft;
import org.polyfrost.oneconfig.api.config.v1.Property;
import org.polyfrost.oneconfig.api.config.v1.Tree;

import java.util.LinkedHashMap;
import java.util.Map;

/**
 * Rewrites the OneConfig descriptions of our options into Russian when the launcher runs in
 * Russian, while the option titles stay English (a mixed audience understands "Hit particles"
 * better than a translated name, but full sentences read better in their own language).
 *
 * <p>OneConfig resolves description keys through the game's own language, which is chosen
 * in-game and not by the launcher; rewriting the description metadata directly keeps the
 * text under our control. Titles are left untouched.</p>
 */
final class RemixDescriptions {

    private static boolean applied;

    private RemixDescriptions() {
    }

    /** Field name -> Russian description, mirrors the annotations in {@link RemixConfig}. */
    private static final Map<String, String> RU = new LinkedHashMap<>();

    /** Field name -> English description, mirrors the annotation descriptions. */
    private static final Map<String, String> EN = new LinkedHashMap<>();

    static {
        EN.put("opacity", "Background opacity of every HUD panel.");
        EN.put("hitEffects", "Particles when you hit an entity.");
        EN.put("jumpCircles", "A particle ring under your feet on every jump.");
        EN.put("trails", "A soft particle trail behind you while walking.");
        EN.put("hitParticleCount", "How many particles one hit produces.");
        EN.put("showCrosshair", "Use the companion crosshair instead of the vanilla one.");
        EN.put("crosshairDot", "Show the dot in the middle of the crosshair.");
        EN.put("crosshairOutline", "Dark outline around the crosshair lines.");
        EN.put("crosshairHitTint", "The crosshair turns red while hitting something.");
        EN.put("crosshairGap", "Distance between the centre and the lines.");
        EN.put("crosshairLength", "Length of each crosshair line.");
        EN.put("crosshairThickness", "Width of each crosshair line.");
        EN.put("fullBrightness", "Gamma boost, same as the B key.");
        EN.put("killEffect", "A particle burst when the entity you hit dies.");
        EN.put("totemBurst", "A golden particle fountain when a totem pops.");
        EN.put("damageNumbers", "Floating numbers near the crosshair when the target takes damage.");
        EN.put("lowHpEnabled", "A pulsing red screen border while low on health.");
        EN.put("lowHpPercent", "The health threshold for the low health warning.");
        EN.put("toggleSprint", "Keep sprinting while walking forward, without holding the sprint key.");
    }

    /** Title of one option in the player's language, for our own settings screen. */
    static String label(String field) {
        if (shouldUseRussianStatic()) {
            String ru = RU_LABELS.get(field);
            if (ru != null) {
                return ru;
            }
        }
        String en = EN_LABELS.get(field);
        return en != null ? en : field;
    }

    static {
        RU.put("showStatus", "Броня, оружие и тотемы в одной панели.");
        RU.put("showArmor", "Надетая броня с прочностью.");
        RU.put("showWeapon", "Предмет в руке и его количество.");
        RU.put("showTotems", "Счётчик тотемов и вспышка при использовании.");
        RU.put("showKeystrokes", "WASD, прыжок и кнопки мыши со счётчиком CPS.");
        RU.put("showKeybinds", "Индикаторы Shift, спринта и оффхенда.");
        RU.put("showTargetHud", "Здоровье и броня того, кто под прицелом.");
        RU.put("showPotions", "Активные эффекты и время их действия.");
        RU.put("showWatermark", "Название клиента, FPS и пинг.");
        RU.put("showCoords", "Текущие координаты XYZ.");
        RU.put("opacity", "Прозрачность фона всех панелей HUD.");
        RU.put("hitEffects", "Частицы при ударе по мобу.");
        RU.put("jumpCircles", "Кольцо частиц под ногами при прыжке.");
        RU.put("trails", "Мягкий след из частиц при ходьбе.");
        RU.put("hitParticleCount", "Сколько частиц создаёт один удар.");
        RU.put("showCrosshair", "Свой прицел вместо ванильного.");
        RU.put("crosshairDot", "Точка в центре прицела.");
        RU.put("crosshairOutline", "Тёмная обводка линий прицела.");
        RU.put("crosshairHitTint", "Прицел краснеет при попадании.");
        RU.put("crosshairGap", "Расстояние от центра до линий прицела.");
        RU.put("crosshairLength", "Длина каждой линии прицела.");
        RU.put("crosshairThickness", "Толщина линий прицела.");
        RU.put("fullBrightness", "Усиление гаммы, то же самое на клавишу B.");
        RU.putAll(Map.ofEntries(
                Map.entry("killEffect", "Взрыв частиц, когда убитый тобой моб умирает."),
                Map.entry("totemBurst", "Золотой фонтан частиц при срабатывании тотема."),
                Map.entry("damageNumbers", "Цифры урона всплывают у прицела."),
                Map.entry("lowHpEnabled", "Пульсирующая красная рамка при низком здоровье."),
                Map.entry("lowHpPercent", "Порог здоровья для предупреждения."),
                Map.entry("toggleSprint", "Спринт без удержания клавиши — просто иди вперёд.")));
    }

    /** Description of one option in the player's language, for our own settings screen. */
    static String description(String field) {
        String ru = RU.get(field);
        if (ru != null && shouldUseRussianStatic()) {
            return ru;
        }
        String en = EN.get(field);
        return en != null ? en : field;
    }

    private static boolean shouldUseRussianStatic() {
        String pinned = RemixCompanionClient.getConfig().language;
        if ("ru".equals(pinned)) {
            return true;
        }
        if ("en".equals(pinned)) {
            return false;
        }
        return shouldUseRussian(RemixCompanionClient.getConfig());
    }

    /**
     * Runs once, after OneConfig has built our tree: clears every description key and puts
     * the Russian text in its place when the launcher language is Russian (or the pinned
     * value is {@code auto} and the game itself runs in Russian).
     *
     * @return true when the rewrite has happened (or is not needed), false to retry later
     */
    /** Field name -> English title, mirrors the annotation titles in {@link RemixConfig}. */
    private static final Map<String, String> EN_LABELS = new LinkedHashMap<>();

    static {
        EN_LABELS.put("hitEffects", "Hit particles");
        EN_LABELS.put("jumpCircles", "Jump circles");
        EN_LABELS.put("trails", "Player trail");
        EN_LABELS.put("killEffect", "Kill effect");
        EN_LABELS.put("totemBurst", "Totem fountain");
        EN_LABELS.put("damageNumbers", "Damage numbers");
        EN_LABELS.put("lowHpEnabled", "Low health warning");
        EN_LABELS.put("lowHpPercent", "Low health threshold");
        EN_LABELS.put("hitParticleCount", "Hit particles count");
        EN_LABELS.put("showCrosshair", "Custom crosshair");
        EN_LABELS.put("crosshairDot", "Centre dot");
        EN_LABELS.put("crosshairOutline", "Crosshair outline");
        EN_LABELS.put("crosshairHitTint", "Hit highlight");
        EN_LABELS.put("crosshairGap", "Crosshair gap");
        EN_LABELS.put("crosshairLength", "Crosshair length");
        EN_LABELS.put("crosshairThickness", "Crosshair thickness");
        EN_LABELS.put("opacity", "Panel opacity");
        EN_LABELS.put("toggleSprint", "Toggle sprint");
        EN_LABELS.put("fullBrightness", "Full brightness");
    }

    /** Russian titles for the settings screen, mirroring {@link #EN_LABELS}. */
    private static final Map<String, String> RU_LABELS = new LinkedHashMap<>();

    static {
        RU_LABELS.put("hitEffects", "Частицы удара");
        RU_LABELS.put("jumpCircles", "Кольца при прыжке");
        RU_LABELS.put("trails", "След игрока");
        RU_LABELS.put("killEffect", "Эффект убийства");
        RU_LABELS.put("totemBurst", "Фонтан тотема");
        RU_LABELS.put("damageNumbers", "Цифры урона");
        RU_LABELS.put("lowHpEnabled", "Предупреждение о низком HP");
        RU_LABELS.put("lowHpPercent", "Порог низкого HP");
        RU_LABELS.put("hitParticleCount", "Количество частиц удара");
        RU_LABELS.put("showCrosshair", "Свой прицел");
        RU_LABELS.put("crosshairDot", "Точка в центре");
        RU_LABELS.put("crosshairOutline", "Обводка прицела");
        RU_LABELS.put("crosshairHitTint", "Подсветка при попадании");
        RU_LABELS.put("crosshairGap", "Зазор прицела");
        RU_LABELS.put("crosshairLength", "Длина линий");
        RU_LABELS.put("crosshairThickness", "Толщина линий");
        RU_LABELS.put("opacity", "Прозрачность панелей");
        RU_LABELS.put("toggleSprint", "Автоспринт");
        RU_LABELS.put("fullBrightness", "Полная яркость");
    }

    static boolean apply(RemixConfig config) {
        if (applied) {
            return true;
        }
        try {
            Tree tree = config.getTree();
            if (tree == null) {
                // OneConfig has not processed the init queue yet; try again next tick.
                return false;
            }
            if (!shouldUseRussian(config)) {
                applied = true;
                return true;
            }
            tree.onAllProps((id, prop) -> {
                String ru = RU.get(id);
                if (ru != null) {
                    // An empty key makes OneConfig fall back to the raw description text.
                    prop.addMetadata(Map.of("description", ru, "descriptionKey", ""));
                }
            });
            applied = true;
            RemixCompanionClient.LOGGER.info(
                    "[Remix Companion] Russian descriptions applied to the OneConfig page.");
        } catch (Throwable t) {
            RemixCompanionClient.LOGGER.error(
                    "[Remix Companion] Could not rewrite option descriptions.", t);
            applied = true;
        }
        return true;
    }

    private static boolean shouldUseRussian(RemixConfig config) {
        String pinned = config.language;
        if ("ru".equals(pinned)) {
            return true;
        }
        if ("en".equals(pinned)) {
            return false;
        }
        try {
            // auto: follow the game language.
            Minecraft client = Minecraft.getInstance();
            return client != null
                    && client.getLanguageManager() != null
                    && client.getLanguageManager().getSelected().toLowerCase(java.util.Locale.ROOT)
                            .startsWith("ru");
        } catch (Throwable t) {
            return false;
        }
    }
}
