# OneConfig rebrand -> Remix Companion

OneConfig is LGPL-3.0: we may ship a modified build. The rebrand replaces
everything a player can SEE; bytecode package names (org.polyfrost.*) stay
untouched because renaming them risks runtime breakage.

1. Download the source jar from Modrinth (project AibBIVmj).
2. Unpack it into `src104/` (adjust version paths in the scripts).
3. `node brand104.cjs`  — rewrites outer fabric.mod.json (name/authors/icon;
   id stays `oneconfig`, mods depend on it), outer lang, CHANGELOG, brand png.
4. `node jarrepack.cjs` — repack inner + outer jars with the JDK `jar` tool.
   Do NOT use PowerShell Compress-Archive: it writes backslash entry names.
5. Verify: nested-jar CRC (41/41), `grep OneConfig|polyfrost` in lang values
   (key names may keep the `oneconfig.` prefix — invisible), deploy only while
   the game is closed, update `cluster_artifacts.cluster_file_name`.
