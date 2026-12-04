# Superseded mod features

How NVForever loads a modpack whose mods add something NVForever now does of its own, without
editing those mods, and without changing what the original game loads from the same install.

[design: TiredPoison, 2026-12-04; first case observed in the Nuclear Sunset list, see §5]

## 1. The problem

Big modpacks (Nuclear Sunset, Viva New Vegas-style lists) bring UI and gameplay mods written
for the original engine. NVForever builds some of those features in: Quick Loot, the HUD's
enemy health bar, the weapon wheel, map and compass features. When the pack's mod and the
native feature are both on, the player gets both:

- two loot lists on the same container, each binding E and R
  (`nvforever-20261204-094322-14296.log`; §5);
- two keys or menus answering one press;
- doubled HUD elements, overlapping text.

Telling players to disable the mod is not a real answer. The same MO2 profile has to keep
working in the original game, where the mod is the only copy of the feature. Many such
features also live in multi-module packs. Just Assorted Mods carries a loot menu next to hit
markers, a dynamic crosshair, objective markers and a weapon wheel. Turning the whole plugin
off loses the parts NVForever does not replace. Editing the mod's files or INI changes the
original game too.

## 2. The rule

A table of **superseded mod features** (`crates/fnv-game/src/superseded.rs`, `TABLE`). Each
entry names:

| Field | What it is |
|---|---|
| `native` | the NVForever feature that replaces it (`Native::QuickLoot`, …) |
| `name` | the mod's feature, for the log |
| `plugins` | the plugins that carry it; any one in the load order counts |
| `global` | the GLOB the mod reads as its own on/off switch (object id in the plugin) and the value it reads instead |
| `uio_includes` | the mod's UIO menu files (as its `uio\public\*.txt` names them) not to add |

While the native feature is **on** (its settings row; `superseded::set_native`) and one of the
plugins is loaded:

1. **The switch reads as off** to scripts: script variable reads, `GetGlobalValue`, LU's
   `GetGlobalVariable` (`Game::global_value`). The mod's own code then turns itself off: its
   handlers stay unregistered, its keys stay free. Writes still land in the world, so a save
   keeps the mod's real value.
2. **Its UIO menu files are left out** (`fnv_ui::uio::Report::supersede`) before menus load, so
   nothing of it is drawn. The UIO report line says so:
   `… -> Menu("hudmainmenu"): superseded by NVForever's Quick Loot (0 applications)`.
3. **Nothing is written** to the mod's plugin, files, INI or the load order. The original game
   and MO2 see the mod exactly as installed.

While the native feature is **off**, the mod runs as installed, from its next load. This makes
the native row the player's single switch between the two.

The log says what happened once per run:

```
superseded: Just Loot Menu (JLM) (JustAssortedMods.esp C3005A00): NVForever's Quick Loot is on,
so the mod's copy is off (its switch reads 0, its UIO menu files are not added)
```

## 3. Why a switch and not a patch

- **The mod already knows how to be off.** MCM-configurable mods keep their on/off in a GLOB
  and check it on load. Reading that switch as 0 uses the mod author's own off path. It does
  not use one we guessed.
- **It is per feature, not per plugin.** Only the superseded module goes. The rest of a
  multi-module pack runs.
- **It is reversible and save-safe.** The pin is a read-time view (process-wide, like the
  Script Runner skip list), not a stored value. Old saves load, new saves keep the mod's own
  value, and turning the native row off restores the mod.
- **It needs no game data in the repo.** An entry is a plugin name, an object id and a file
  path, each tagged with how it was found.

## 4. Adding an entry

1. Find the mod's switch: a GLOB its quest script tests before registering handlers (read the
   plugin's SCPT source text or `fnvtool` output). Record its object id and where you saw it
   (`[observed: …]`). A guessed id for a variant plugin is tagged `[hypothesis]`. `resolve`
   checks the id is a GLOB in that plugin and logs a warning when it is not, so a wrong guess
   pins nothing.
2. List its UIO includes from its `uio\public\*.txt`.
3. Name the native feature it duplicates; add a `Native` variant if it is new, and call
   `superseded::set_native` from that feature's settings row setter.
4. Add a unit test in `superseded::tests` and a smoke expectation for the `superseded:` line.

What the table does **not** cover yet, and the hook each case would need:

| The mod has | Hook |
|---|---|
| no switch GLOB, only Script Runner / UDF files | an entry field listing script files to skip, through the same mechanism as the Script Runner skip list |
| a menu file that replaces a vanilla one outright (not a UIO include) | an entry field naming menu paths to read from the next archive down, not the loose override |
| no off path at all | out of scope: needs a mod-specific patch, kept out of the engine |

## 5. First entry: JAM's Just Loot Menu vs Quick Loot

- **Mod:** Just Assorted Mods, `JustAssortedMods.esp`, module JLM (standalone:
  `JustLootMenu.esp`).
- **Switch:** GLOB `JLMEnabled`, object `005A00` [observed: the plugin's GLOB records].
  `JLMScript` returns on load when it is 0, after unregistering its render, inventory, scroll and
  key handlers [observed: its SCTX]. `JustLootMenu.esp` is assumed to use the same id
  [hypothesis: Corpse Looting Restrictions takes object 5805 from either plugin].
- **UIO:** `uio\public\JLM.txt` → `JLM\JLM.xml::hudmainmenu` [observed].
- **Before:** both lists drawn on a locker; JLM's header "Weight 77/75" over Quick Loot's rows
  (`nvforever-20261204-094322-14296.log`: `quick-loot on`, `jlm\jlm.xml -> Menu("hudmainmenu"):
  applied`).
- **After:** only Quick Loot's list; `superseded:` line and `superseded by NVForever's Quick Loot
  (0 applications)` in `nvforever-20261204-105325-20864.log`. The rest of JAM was unchanged.
  Tested in game on the Nuclear Sunset list, 2026-12-04.
