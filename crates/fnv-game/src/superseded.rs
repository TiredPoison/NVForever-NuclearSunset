//! Mod features NVForever now has of its own (docs/design/superseded-mod-features.md) [design: TiredPoison, 2026-12-04, "I'd like NVF
//! to recognize when this mod is present and passively not load it since its functionality
//! is now native"].
//!
//! A mod in the load order may add something NVForever also draws or does natively. With
//! both on, both show: Just Assorted Mods' loot menu (JLM) drew its own list beside the
//! crosshair over NVForever's Quick Loot list, with its own keys on E, R and T [observed:
//! `nvforever-20261204-094322-14296.log`, the user's screenshots of a locker in Nuclear
//! Sunset, 2026-12-04].
//!
//! Each [`Superseded`] names the native feature, the plugins that carry the mod's copy and
//! the switch the mod reads to know whether its copy is on. While the native feature is on
//! ([`set_native`]) and the plugin is in the load order:
//!
//! - **the mod's switch reads as off** to scripts ([`Game::global_value`]: script variables,
//!   GetGlobalValue, LU's GetGlobalVariable). A script's write still lands in the world, so a
//!   save keeps the mod's own value, and the mod runs again as before when the native feature
//!   is off. The mod's own scripts decide what "off" does: JLM's quest script unregisters its
//!   crosshair, inventory and key handlers on a load when `JLMEnabled` is 0 [observed:
//!   `JustAssortedMods.esp` JLMScript's source text, `if JLMEnabled == 0 … return`];
//! - **the mod's UIO includes are not applied** (`fnv_ui::uio::Report::supersede`): its menu
//!   file is not added to the HUD, so nothing of it is drawn.
//!
//! Nothing is written to the mod's files or INI: the original game and other tools see the
//! mod as installed. A change of the native feature's row takes effect from the next load
//! (the mod reads its switch on a load) and the next menu build.
//!
//! Logs: `superseded: <name> (<plugin> <id>): <native> is on, …` once per run, and
//! fnv-ui's UIO line for the include, `superseded by NVForever's <native>`.

use crate::game::Game;
use fnv_sim::FormId;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::RwLock;

/// A feature NVForever has of its own that a mod may also bring.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Native {
    /// The Quick Loot list (nvf-play `quick_loot`, docs/design/quick-loot.md).
    QuickLoot,
}

impl Native {
    fn bit(self) -> u32 {
        match self {
            Native::QuickLoot => 1,
        }
    }

    /// The name the player knows it by (the settings page's section).
    pub fn label(self) -> &'static str {
        match self {
            Native::QuickLoot => "Quick Loot",
        }
    }
}

/// A mod's copy of a native feature.
#[derive(Debug)]
pub struct Superseded {
    pub native: Native,
    /// The mod's feature, for the log.
    pub name: &'static str,
    /// The plugins that carry it, any one of which counts (file names, any case).
    pub plugins: &'static [&'static str],
    /// The GLOB the mod reads as its on/off switch: its object id in the plugin (the low 24
    /// bits of its FormID), and the value it reads instead.
    pub global: Option<(u32, f32)>,
    /// The mod's UIO includes (menu files, as a UIO list names them) not applied.
    pub uio_includes: &'static [&'static str],
}

/// The mods' features NVForever has of its own.
pub const TABLE: &[Superseded] = &[Superseded {
    native: Native::QuickLoot,
    name: "Just Loot Menu (JLM)",
    // JLM ships in Just Assorted Mods and on its own [observed: Corpse Looting Restrictions'
    // scripts ask IsModLoaded for both names and take the same object, 5805, from either].
    plugins: &["JustAssortedMods.esp", "JustLootMenu.esp"],
    // `JLMEnabled`, GLOB 005A00 in JustAssortedMods.esp [observed: the plugin's records];
    // the same id in JustLootMenu.esp [hypothesis: the shared layout above; a wrong id is not
    // a GLOB and is reported, not pinned].
    global: Some((0x00_5A00, 0.0)),
    // `uio\public\JLM.txt`: `JLM\JLM.xml::hudmainmenu` [observed].
    uio_includes: &["jlm\\jlm.xml"],
}];

/// Which native features are on ([`Native::bit`]).
static ON: AtomicU32 = AtomicU32::new(0);

/// The switches found in this run's load order ([`resolve`]): the FormID, the value read
/// instead and the feature it belongs to. Held for the process, as the load order is.
static PINS: RwLock<Vec<(FormId, f32, Native)>> = RwLock::new(Vec::new());

/// The native feature `n` is on or off (its settings row; read on every global read).
pub fn set_native(n: Native, on: bool) {
    if on {
        ON.fetch_or(n.bit(), Ordering::Relaxed);
    } else {
        ON.fetch_and(!n.bit(), Ordering::Relaxed);
    }
}

pub fn native_on(n: Native) -> bool {
    ON.load(Ordering::Relaxed) & n.bit() != 0
}

/// A mod's copy found in the load order.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub entry: usize,
    pub plugin: String,
    /// The switch's FormID, when the entry has one and the plugin holds a GLOB there.
    pub global: Option<FormId>,
    /// The entry has a switch but the plugin holds no GLOB at its id.
    pub global_missing: bool,
}

/// The [`TABLE`] entries whose plugin is in `load_order`, the first of an entry's plugins
/// that is; `is_global` says whether a FormID is a GLOB.
pub fn find(load_order: &[String], is_global: impl Fn(FormId) -> bool) -> Vec<Found> {
    let mut out = Vec::new();
    for (entry, s) in TABLE.iter().enumerate() {
        let Some((index, plugin)) = s.plugins.iter().find_map(|p| load_order.iter().position(|l| l.eq_ignore_ascii_case(p)).map(|i| (i, load_order[i].clone()))) else {
            continue;
        };
        let (global, global_missing) = match s.global {
            Some((object, _)) if index < 0xFE => {
                let id = FormId(((index as u32) << 24) | (object & 0x00FF_FFFF));
                if is_global(id) {
                    (Some(id), false)
                } else {
                    (None, true)
                }
            }
            Some(_) => (None, true),
            None => (None, false),
        };
        out.push(Found { entry, plugin, global, global_missing });
    }
    out
}

/// Find the mods' copies in this game's load order, hold their switches for every game of
/// the process, and log each one found with what will happen to it.
pub fn resolve(game: &Game) -> Vec<Found> {
    let found = find(&game.data.load_order, |id| game.world.forms.globals.contains_key(&id));
    let pins: Vec<_> = found.iter().filter_map(|f| Some((f.global?, TABLE[f.entry].global?.1, TABLE[f.entry].native))).collect();
    if let Ok(mut p) = PINS.write() {
        *p = pins;
    }
    for f in &found {
        let s = &TABLE[f.entry];
        let id = f.global.map_or_else(|| "no switch".to_string(), |g| format!("{:08X}", g.0));
        if f.global_missing {
            tracing::warn!("superseded: {} ({}): no GLOB at its switch's id; its menu files are still left out while {} is on", s.name, f.plugin, s.native.label());
        }
        if native_on(s.native) {
            tracing::info!("superseded: {} ({} {id}): NVForever's {} is on, so the mod's copy is off (its switch reads 0, its UIO menu files are not added)", s.name, f.plugin, s.native.label());
        } else {
            tracing::info!("superseded: {} ({} {id}): NVForever's {} is off, so the mod runs as installed", s.name, f.plugin, s.native.label());
        }
    }
    found
}

/// The value scripts read for global `id` instead of its own, while the native feature that
/// supersedes the mod owning it is on.
pub fn pinned(id: FormId) -> Option<f32> {
    if ON.load(Ordering::Relaxed) == 0 {
        return None;
    }
    let pins = PINS.read().ok()?;
    pins.iter().find(|(g, _, n)| *g == id && native_on(*n)).map(|(_, v, _)| *v)
}

/// The UIO includes (normalised, lower case) to leave out with `load_order`, and the reason
/// the UIO report gives.
pub fn uio_left_out(load_order: &[String]) -> Vec<(String, String)> {
    find(load_order, |_| false)
        .into_iter()
        .map(|f| &TABLE[f.entry])
        .filter(|s| native_on(s.native))
        .flat_map(|s| s.uio_includes.iter().map(move |i| (i.to_ascii_lowercase(), format!("superseded by NVForever's {}", s.native.label()))))
        .collect()
}

impl Game<'_> {
    /// The value scripts read for global `id`: the world's, or the one a superseded mod's
    /// switch reads instead ([`pinned`]).
    pub fn global_value(&self, id: FormId) -> Result<f32, fnv_sim::world::SimError> {
        match pinned(id) {
            Some(v) if self.world.forms.globals.contains_key(&id) => Ok(v),
            _ => self.world.global(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn jam_is_found_by_its_load_order_index_and_its_glob() {
        let lo = order(&["FalloutNV.esm", "DeadMoney.esm", "justassortedmods.esp"]);
        let f = find(&lo, |id| id == FormId(0x0200_5A00));
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].plugin, "justassortedmods.esp");
        assert_eq!(f[0].global, Some(FormId(0x0200_5A00)));
        assert!(!f[0].global_missing);
    }

    #[test]
    fn a_plugin_without_the_glob_is_reported_and_not_pinned() {
        let lo = order(&["FalloutNV.esm", "JustLootMenu.esp"]);
        let f = find(&lo, |_| false);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].global, None);
        assert!(f[0].global_missing);
    }

    #[test]
    fn nothing_without_the_plugins() {
        assert!(find(&order(&["FalloutNV.esm", "JIP Selective-Fire.esp"]), |_| true).is_empty());
    }

    #[test]
    fn the_switch_reads_off_only_while_the_native_feature_is_on() {
        // A FormID no other test of this process uses (index 0xFD).
        let id = FormId(0xFD00_5A00);
        if let Ok(mut p) = PINS.write() {
            p.push((id, 0.0, Native::QuickLoot));
        }
        set_native(Native::QuickLoot, true);
        assert_eq!(pinned(id), Some(0.0));
        assert_eq!(uio_left_out(&order(&["JustAssortedMods.esp"])), vec![("jlm\\jlm.xml".to_string(), "superseded by NVForever's Quick Loot".to_string())]);
        set_native(Native::QuickLoot, false);
        assert_eq!(pinned(id), None);
        assert!(uio_left_out(&order(&["JustAssortedMods.esp"])).is_empty());
        if let Ok(mut p) = PINS.write() {
            p.retain(|(g, ..)| *g != id);
        }
    }
}
