use serde::Serialize;
use serde_json::{Map, Value};

use crate::config_ini::IniDocument;
use crate::config_sandbox::SandboxDocument;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFieldDto {
    pub key: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub value: Value,
    pub category: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub options: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub advanced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigFileDto {
    pub file: String,
    pub path: String,
    pub raw: String,
    pub values: Map<String, Value>,
    pub fields: Vec<ConfigFieldDto>,
}

struct Meta {
    label: &'static str,
    category: &'static str,
    kind: &'static str,
    description: &'static str,
    min: Option<f64>,
    max: Option<f64>,
    options: Option<&'static [&'static str]>,
    unit: Option<&'static str>,
    group: Option<&'static str>,
}

fn meta(
    label: &'static str,
    category: &'static str,
    kind: &'static str,
    description: &'static str,
) -> Meta {
    Meta {
        label,
        category,
        kind,
        description,
        min: None,
        max: None,
        options: None,
        unit: None,
        group: None,
    }
}

fn num(mut m: Meta, min: f64, max: f64, unit: Option<&'static str>) -> Meta {
    m.kind = "number";
    m.min = Some(min);
    m.max = Some(max);
    m.unit = unit;
    m
}

fn opts(mut m: Meta, options: &'static [&'static str]) -> Meta {
    m.kind = "enum";
    m.options = Some(options);
    m
}

fn ini_meta(key: &str) -> Option<Meta> {
    let key_l = key.to_ascii_lowercase();
    let m = match key_l.as_str() {
        "public" => meta(
            "Public server",
            "Network",
            "boolean",
            "List the server in the public server browser.",
        ),
        "publicname" => meta(
            "Public name",
            "Network",
            "string",
            "Name shown in the public server browser.",
        ),
        "publicdescription" => meta(
            "Public description",
            "Network",
            "multiline",
            "Description shown in the server browser.",
        ),
        "defaultport" | "port" => num(
            meta(
                "Game port",
                "Network",
                "number",
                "Primary UDP/TCP game port.",
            ),
            1.0,
            65535.0,
            Some("port"),
        ),
        "udpport" => num(
            meta(
                "UDP port",
                "Network",
                "number",
                "Second UDP game port used by Project Zomboid.",
            ),
            1.0,
            65535.0,
            Some("port"),
        ),
        "steamport1" => num(
            meta(
                "Steam port 1",
                "Network",
                "number",
                "First additional Steam query port.",
            ),
            1.0,
            65535.0,
            Some("port"),
        ),
        "steamport2" => num(
            meta(
                "Steam port 2",
                "Network",
                "number",
                "Second additional Steam query port.",
            ),
            1.0,
            65535.0,
            Some("port"),
        ),
        "upnpmode" => opts(
            meta(
                "UPnP mode",
                "Network",
                "enum",
                "Automatic port forwarding mode.",
            ),
            &["0", "1", "2"],
        ),
        "pinglimit" => num(
            meta(
                "Ping limit",
                "Network",
                "number",
                "Maximum player ping in milliseconds.",
            ),
            50.0,
            2000.0,
            Some("ms"),
        ),
        "serverplayerid" => meta(
            "Server player ID",
            "Network",
            "number",
            "Persistent server identity used by PZ.",
        ),
        "map" => meta(
            "Map",
            "Network",
            "string",
            "Map or map collection loaded by the server.",
        ),
        "rconport" => num(
            meta("RCON port", "RCON", "number", "TCP port for Source RCON."),
            1.0,
            65535.0,
            Some("port"),
        ),
        "rconpassword" => meta(
            "RCON password",
            "RCON",
            "string",
            "Password used by the panel to authenticate with RCON.",
        ),
        "password" => meta(
            "Server password",
            "Players",
            "string",
            "Password players must enter to join. Leave empty for an open server.",
        ),
        "maxplayers" => num(
            meta(
                "Max players",
                "Players",
                "number",
                "Maximum number of connected survivors.",
            ),
            1.0,
            100.0,
            None,
        ),
        "pauseempty" => meta(
            "Pause when empty",
            "Players",
            "boolean",
            "Pause the world when no players are online.",
        ),
        "open" => meta(
            "Open server",
            "Players",
            "boolean",
            "Allow new players to join without an invite.",
        ),
        "globalchat" => meta(
            "Global chat",
            "Chat",
            "boolean",
            "Enable the global chat channel.",
        ),
        "chatstreams" => meta(
            "Chat streams",
            "Chat",
            "list",
            "Semicolon-separated chat channels enabled on the server.",
        ),
        "serverwelcomemessage" => meta(
            "Welcome message",
            "Chat",
            "multiline",
            "Message shown to players when they join.",
        ),
        "loglocalchat" => meta(
            "Log local chat",
            "Chat",
            "boolean",
            "Write local chat to the server log.",
        ),
        "displayusername" => meta(
            "Display username",
            "Players",
            "boolean",
            "Show account usernames instead of character names.",
        ),
        "showfirstandlastname" => meta(
            "Show full names",
            "Players",
            "boolean",
            "Show first and last name in player lists.",
        ),
        "autocreateuserinwhitelist" => meta(
            "Auto whitelist",
            "Players",
            "boolean",
            "Automatically whitelist users who join.",
        ),
        "safetysystem" => meta(
            "Safety system",
            "Safety",
            "boolean",
            "Enable the PvP safety toggle system.",
        ),
        "showsafety" => meta(
            "Show safety",
            "Safety",
            "boolean",
            "Display safety state above player heads.",
        ),
        "safetytoggletimer" => num(
            meta(
                "Safety toggle timer",
                "Safety",
                "number",
                "Seconds required to toggle safety.",
            ),
            0.0,
            60.0,
            Some("s"),
        ),
        "safetycooldowntimer" => num(
            meta(
                "Safety cooldown",
                "Safety",
                "number",
                "Cooldown before safety can be toggled again.",
            ),
            0.0,
            120.0,
            Some("s"),
        ),
        "pvp" => meta(
            "PvP",
            "PvP",
            "boolean",
            "Allow players to damage each other.",
        ),
        "pvpmeleedamagemodifier" => num(
            meta(
                "PvP melee damage",
                "PvP",
                "number",
                "Multiplier applied to melee damage against players.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "pvpfirearmdamagemodifier" => num(
            meta(
                "PvP firearm damage",
                "PvP",
                "number",
                "Multiplier applied to firearm damage against players.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "spawnpoint" => meta(
            "Spawn point",
            "Players",
            "string",
            "Default spawn coordinates.",
        ),
        "workshopitems" => meta(
            "Workshop items",
            "Other",
            "list",
            "Semicolon-separated Steam Workshop IDs loaded by the server.",
        ),
        "mods" => meta(
            "Mods",
            "Other",
            "list",
            "Semicolon-separated mod IDs loaded by the server.",
        ),
        _ => return None,
    };
    Some(m)
}

fn sandbox_meta(key: &str) -> Option<Meta> {
    let key_l = key.to_ascii_lowercase();
    let m = match key_l.as_str() {
        "zombies" => num(
            meta(
                "Zombie population",
                "Zombies",
                "number",
                "Overall zombie population preset (0 = none, higher = denser).",
            ),
            0.0,
            6.0,
            None,
        ),
        "zombiecount" => num(
            meta(
                "Zombie count",
                "Zombies",
                "number",
                "Global zombie population multiplier.",
            ),
            0.0,
            10.0,
            None,
        ),
        "zombieattractionmultiplication" | "zombieattractionmultipler" => num(
            meta(
                "Zombie attraction",
                "Zombies",
                "number",
                "How strongly zombies are attracted to noise and players.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "zombiehealth" => num(
            meta(
                "Zombie health",
                "Zombies",
                "number",
                "Zombie health multiplier.",
            ),
            0.1,
            10.0,
            Some("x"),
        ),
        "zombiespeed" => num(
            meta(
                "Zombie speed",
                "Zombies",
                "number",
                "Zombie movement speed multiplier.",
            ),
            0.1,
            10.0,
            Some("x"),
        ),
        "zombiestrength" => num(
            meta(
                "Zombie strength",
                "Zombies",
                "number",
                "Zombie attack strength multiplier.",
            ),
            0.1,
            10.0,
            Some("x"),
        ),
        "zombietoughness" => num(
            meta(
                "Zombie toughness",
                "Zombies",
                "number",
                "How hard zombies are to kill.",
            ),
            0.1,
            10.0,
            Some("x"),
        ),
        "zombiecognition" => num(
            meta(
                "Zombie cognition",
                "Zombies",
                "number",
                "Zombie pathfinding and awareness quality.",
            ),
            0.0,
            5.0,
            None,
        ),
        "zombiememory" => num(
            meta(
                "Zombie memory",
                "Zombies",
                "number",
                "How long zombies remember a target.",
            ),
            0.0,
            10.0,
            None,
        ),
        "zombiesight" => num(
            meta(
                "Zombie sight",
                "Zombies",
                "number",
                "Zombie visual range multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "zombiehearing" => num(
            meta(
                "Zombie hearing",
                "Zombies",
                "number",
                "Zombie hearing range multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "zombiecrawlers" => num(
            meta(
                "Zombie crawlers",
                "Zombies",
                "number",
                "Chance for zombies to crawl.",
            ),
            0.0,
            100.0,
            Some("%"),
        ),
        "zombiefences" => num(
            meta(
                "Zombies break fences",
                "Zombies",
                "number",
                "Chance zombies can destroy fences.",
            ),
            0.0,
            100.0,
            Some("%"),
        ),
        "zombielore" => num(
            meta(
                "Zombie lore",
                "Zombies",
                "number",
                "Zombie behaviour lore preset.",
            ),
            0.0,
            5.0,
            None,
        ),
        "zombielorespeed" => num(
            meta(
                "Zombie lore speed",
                "Zombies",
                "number",
                "Speed modifier for the zombie lore preset.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "lootrespawn" => opts(
            meta(
                "Loot respawn",
                "Loot",
                "enum",
                "How often containers respawn loot.",
            ),
            &[
                "Never",
                "Every day",
                "Every week",
                "Every month",
                "Every year",
            ],
        ),
        "lootzombiechance" => num(
            meta(
                "Zombie loot chance",
                "Loot",
                "number",
                "Chance that killed zombies drop loot.",
            ),
            0.0,
            100.0,
            Some("%"),
        ),
        "foodlootnew" => num(
            meta("Food loot", "Loot", "number", "Fresh food loot abundance."),
            0.0,
            5.0,
            None,
        ),
        "cannedfoodlootnew" => num(
            meta(
                "Canned food loot",
                "Loot",
                "number",
                "Canned food loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "weaponlootnew" => num(
            meta("Weapon loot", "Loot", "number", "Weapon loot abundance."),
            0.0,
            5.0,
            None,
        ),
        "medicallootnew" => num(
            meta(
                "Medical loot",
                "Loot",
                "number",
                "Medical supply loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "mechanicslootnew" => num(
            meta(
                "Mechanics loot",
                "Loot",
                "number",
                "Mechanics and tool loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "literaturelootnew" => num(
            meta(
                "Literature loot",
                "Loot",
                "number",
                "Books and magazine loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "survivalgearslootnew" => num(
            meta(
                "Survival gear loot",
                "Loot",
                "number",
                "Survival gear loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "clothinglootnew" => num(
            meta(
                "Clothing loot",
                "Loot",
                "number",
                "Clothing loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "vehiclepartloot" => num(
            meta(
                "Vehicle part loot",
                "Vehicles",
                "number",
                "Vehicle part loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "daylength" => num(
            meta(
                "Day length",
                "Time",
                "number",
                "Real time hours per in-game day.",
            ),
            0.1,
            24.0,
            Some("h"),
        ),
        "startyear" => num(
            meta("Start year", "Time", "number", "In-game starting year."),
            1990.0,
            2100.0,
            None,
        ),
        "startmonth" => num(
            meta(
                "Start month",
                "Time",
                "number",
                "In-game starting month (1-12).",
            ),
            1.0,
            12.0,
            None,
        ),
        "startday" => num(
            meta(
                "Start day",
                "Time",
                "number",
                "In-game starting day of month.",
            ),
            1.0,
            28.0,
            None,
        ),
        "starttime" => num(
            meta(
                "Start time",
                "Time",
                "number",
                "In-game starting hour (0-23).",
            ),
            0.0,
            23.0,
            Some("h"),
        ),
        "timesinceapc" | "timesinceapocalypse" => num(
            meta(
                "Time since apocalypse",
                "Time",
                "number",
                "In-game hours since the outbreak began.",
            ),
            0.0,
            24.0,
            Some("h"),
        ),
        "temperature" => num(
            meta(
                "Temperature",
                "Weather",
                "number",
                "Global temperature offset.",
            ),
            -30.0,
            50.0,
            Some("°C"),
        ),
        "rainchance" => num(
            meta("Rain chance", "Weather", "number", "Chance of rain."),
            0.0,
            100.0,
            Some("%"),
        ),
        "fogchance" => num(
            meta("Fog chance", "Weather", "number", "Chance of fog."),
            0.0,
            100.0,
            Some("%"),
        ),
        "snowchance" => num(
            meta("Snow chance", "Weather", "number", "Chance of snow."),
            0.0,
            100.0,
            Some("%"),
        ),
        "stormchance" => num(
            meta(
                "Storm chance",
                "Weather",
                "number",
                "Chance of thunderstorms.",
            ),
            0.0,
            100.0,
            Some("%"),
        ),
        "watershut" => num(
            meta(
                "Water shutoff",
                "Weather",
                "number",
                "Days before water is shut off (0 = never).",
            ),
            0.0,
            365.0,
            Some("days"),
        ),
        "elecshut" => num(
            meta(
                "Power shutoff",
                "Weather",
                "number",
                "Days before electricity is shut off (0 = never).",
            ),
            0.0,
            365.0,
            Some("days"),
        ),
        "watershutmodifier" => num(
            meta(
                "Water shutoff modifier",
                "Weather",
                "number",
                "Random variation added to the water shutoff day.",
            ),
            0.0,
            365.0,
            Some("days"),
        ),
        "elecshutmodifier" => num(
            meta(
                "Power shutoff modifier",
                "Weather",
                "number",
                "Random variation added to the power shutoff day.",
            ),
            0.0,
            365.0,
            Some("days"),
        ),
        "alarmdecay" => num(
            meta(
                "Alarm decay",
                "Weather",
                "number",
                "How quickly house alarms become less common.",
            ),
            0.0,
            365.0,
            Some("days"),
        ),
        "lockedhouses" => num(
            meta(
                "Locked houses",
                "Safety",
                "number",
                "Proportion of houses that start locked.",
            ),
            0.0,
            100.0,
            Some("%"),
        ),
        "helicopter" => opts(
            meta(
                "Helicopter event",
                "Weather",
                "enum",
                "Meta event helicopter frequency.",
            ),
            &["Never", "Once", "Sometimes", "Often"],
        ),
        "metaevent" => num(
            meta(
                "Meta event frequency",
                "Weather",
                "number",
                "Frequency of off-screen meta events.",
            ),
            0.0,
            10.0,
            None,
        ),
        "farmingspeed" => num(
            meta(
                "Farming speed",
                "Farming",
                "number",
                "Crop growth speed multiplier.",
            ),
            0.1,
            10.0,
            Some("x"),
        ),
        "farmingyield" => num(
            meta(
                "Farming yield",
                "Farming",
                "number",
                "Harvest yield multiplier.",
            ),
            0.1,
            10.0,
            Some("x"),
        ),
        "plantresilience" => num(
            meta(
                "Plant resilience",
                "Farming",
                "number",
                "How well crops survive disease and weather.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "plantabundance" => num(
            meta(
                "Plant abundance",
                "Farming",
                "number",
                "Wild plant abundance.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "composttime" => num(
            meta(
                "Compost time",
                "Farming",
                "number",
                "Hours needed to produce compost.",
            ),
            0.0,
            1000.0,
            Some("h"),
        ),
        "farming" => meta(
            "Farming enabled",
            "Farming",
            "boolean",
            "Enable farming and crop growth.",
        ),
        "meleedamagemultiplier" => num(
            meta(
                "Melee damage",
                "Combat",
                "number",
                "Global melee damage multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "firearmdamagemultiplier" => num(
            meta(
                "Firearm damage",
                "Combat",
                "number",
                "Global firearm damage multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "firearmnoisemultiplier" => num(
            meta(
                "Firearm noise",
                "Combat",
                "number",
                "How far gunshots attract zombies.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "gunrecoil" => num(
            meta(
                "Gun recoil",
                "Combat",
                "number",
                "Firearm recoil multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "ammoloot" => num(
            meta(
                "Ammo loot",
                "Combat",
                "number",
                "Ammunition loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "meleeweaponloot" => num(
            meta(
                "Melee weapon loot",
                "Combat",
                "number",
                "Melee weapon loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "firearmloot" => num(
            meta(
                "Firearm loot",
                "Combat",
                "number",
                "Firearm loot abundance.",
            ),
            0.0,
            5.0,
            None,
        ),
        "vehiclespawn" => num(
            meta(
                "Vehicle spawn",
                "Vehicles",
                "number",
                "Vehicle spawn rate multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "vehicleeasyuse" => meta(
            "Vehicle easy use",
            "Vehicles",
            "boolean",
            "Vehicles are easier to operate and start.",
        ),
        "vehiclegasconsumption" => num(
            meta(
                "Vehicle fuel use",
                "Vehicles",
                "number",
                "Vehicle fuel consumption multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "vehicledamage" => num(
            meta(
                "Vehicle damage",
                "Vehicles",
                "number",
                "Vehicle collision damage multiplier.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "caralarm" => num(
            meta(
                "Car alarm chance",
                "Vehicles",
                "number",
                "Chance vehicles trigger an alarm.",
            ),
            0.0,
            100.0,
            Some("%"),
        ),
        "safetysystem" => meta(
            "Safety system",
            "Safety",
            "boolean",
            "Enable the PvP safety toggle system.",
        ),
        "showsafety" => meta(
            "Show safety",
            "Safety",
            "boolean",
            "Display safety state above player heads.",
        ),
        "safetytoggletimer" => num(
            meta(
                "Safety toggle timer",
                "Safety",
                "number",
                "Seconds required to toggle safety.",
            ),
            0.0,
            60.0,
            Some("s"),
        ),
        "safetycooldowntimer" => num(
            meta(
                "Safety cooldown",
                "Safety",
                "number",
                "Cooldown before safety can be toggled again.",
            ),
            0.0,
            120.0,
            Some("s"),
        ),
        "pvp" => meta(
            "PvP",
            "PvP",
            "boolean",
            "Allow players to damage each other.",
        ),
        "pvpmeleedamagemodifier" => num(
            meta(
                "PvP melee damage",
                "PvP",
                "number",
                "Multiplier applied to melee damage against players.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "pvpfirearmdamagemodifier" => num(
            meta(
                "PvP firearm damage",
                "PvP",
                "number",
                "Multiplier applied to firearm damage against players.",
            ),
            0.0,
            10.0,
            Some("x"),
        ),
        "serverwelcomemessage" => meta(
            "Welcome message",
            "Chat",
            "multiline",
            "Message shown to players when they join.",
        ),
        "globalchat" => meta(
            "Global chat",
            "Chat",
            "boolean",
            "Enable the global chat channel.",
        ),
        _ => return None,
    };
    Some(m)
}

pub fn ini_fields(doc: &IniDocument) -> Vec<ConfigFieldDto> {
    doc.values()
        .into_iter()
        .map(|(key, value)| field_for(&key, value, ini_meta(&key)))
        .collect()
}

pub fn sandbox_fields(doc: &SandboxDocument) -> Vec<ConfigFieldDto> {
    doc.values()
        .into_iter()
        .map(|(key, value)| field_for(&key, value, sandbox_meta(&key)))
        .collect()
}

fn field_for(key: &str, value: Value, meta: Option<Meta>) -> ConfigFieldDto {
    let value = coerce_value(value);
    let (label, category, kind, description, min, max, options, unit, advanced, group, group_name) =
        match meta {
            Some(meta) => {
                let kind = normalize_kind(meta.kind, &value);
                (
                    meta.label.to_string(),
                    meta.category.to_string(),
                    kind.to_string(),
                    meta.description.to_string(),
                    meta.min,
                    meta.max,
                    meta.options
                        .map(|o| o.iter().map(|s| s.to_string()).collect()),
                    meta.unit.map(|s| s.to_string()),
                    false,
                    true,
                    meta.group
                        .map(|s| s.to_string())
                        .or_else(|| Some(meta.category.to_string())),
                )
            }
            None => {
                let kind = infer_kind(&value);
                (
                    humanize(key),
                    "Other".to_string(),
                    kind.to_string(),
                    "Advanced Project Zomboid option. Edit with care.".to_string(),
                    None,
                    None,
                    None,
                    None,
                    true,
                    false,
                    Some("Other".to_string()),
                )
            }
        };
    ConfigFieldDto {
        key: key.to_string(),
        label,
        kind,
        value,
        category,
        description,
        min,
        max,
        options,
        unit,
        advanced,
        group: if group { group_name } else { None },
    }
}

fn coerce_value(value: Value) -> Value {
    match value {
        Value::Array(items) => Value::String(
            items
                .iter()
                .map(|v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                })
                .collect::<Vec<_>>()
                .join(";"),
        ),
        other => other,
    }
}

fn normalize_kind(kind: &str, value: &Value) -> &'static str {
    match kind {
        "number"
            if value.is_number() || value.as_str().is_some_and(|s| s.parse::<f64>().is_ok()) =>
        {
            "number"
        }
        "boolean" if value.is_boolean() => "boolean",
        "enum" => "enum",
        "list" => "list",
        "multiline" => "multiline",
        _ => infer_kind(value),
    }
}

fn infer_kind(value: &Value) -> &'static str {
    match value {
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(s) if s.contains('\n') => "multiline",
        Value::String(s) if s.contains(';') || s.contains(',') => "list",
        _ => "string",
    }
}

pub fn humanize(key: &str) -> String {
    let mut out = String::with_capacity(key.len() + 4);
    let mut prev_lower = false;
    for (idx, ch) in key.chars().enumerate() {
        if ch == '_' || ch == '-' {
            if !out.ends_with(' ') {
                out.push(' ');
            }
            prev_lower = false;
            continue;
        }
        if ch.is_uppercase() && prev_lower && idx > 0 {
            out.push(' ');
        }
        out.push(ch);
        prev_lower = ch.is_lowercase() || ch.is_ascii_digit();
    }
    let mut chars = out.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => key.to_string(),
    }
}

#[derive(Debug)]
pub struct ValidationIssue {
    pub field: String,
    pub message: String,
}

fn control_issue(text: &str) -> Option<char> {
    text.chars().find(|ch| ch.is_control())
}

fn value_control_issue(value: &Value) -> Option<char> {
    match value {
        Value::String(text) => control_issue(text),
        Value::Array(items) => items.iter().find_map(value_control_issue),
        _ => None,
    }
}

pub fn validate_ini_document(
    values: &std::collections::BTreeMap<String, String>,
) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for (key, value) in values {
        if let Some(ch) = control_issue(key) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Key contains a control character (U+{:04X})", ch as u32),
            });
        }
        if let Some(ch) = control_issue(value) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Value contains a control character (U+{:04X})", ch as u32),
            });
        }
    }
    issues
}

pub fn validate_sandbox_document(doc: &SandboxDocument) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for (key, value) in doc.values() {
        if let Some(ch) = control_issue(&key) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Key contains a control character (U+{:04X})", ch as u32),
            });
            continue;
        }
        if let Value::String(text) = value {
            if let Some(ch) = control_issue(&text) {
                issues.push(ValidationIssue {
                    field: key.clone(),
                    message: format!("Value contains a control character (U+{:04X})", ch as u32),
                });
            }
        }
    }
    issues
}

pub fn validate_ini(values: &Map<String, Value>) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for (key, value) in values {
        if let Some(ch) = control_issue(key) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Key contains a control character (U+{:04X})", ch as u32),
            });
            continue;
        }
        if let Some(ch) = value_control_issue(value) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Value contains a control character (U+{:04X})", ch as u32),
            });
            continue;
        }
        if let Some(meta) = ini_meta(key) {
            validate_field(key, value, &meta, &mut issues);
        } else if value.is_object()
            || (value.is_array() && value.as_array().is_some_and(|a| a.is_empty()))
        {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: "Value must be a string, number or boolean".to_string(),
            });
        } else if let Some(s) = value.as_str() {
            if s.contains('\n') || s.contains('\r') || s.contains('\0') {
                issues.push(ValidationIssue {
                    field: key.clone(),
                    message: "INI values must be single-line".to_string(),
                });
            }
            if s.len() > 8192 {
                issues.push(ValidationIssue {
                    field: key.clone(),
                    message: "Value is too long".to_string(),
                });
            }
        }
    }
    issues
}

pub fn validate_sandbox(values: &Map<String, Value>) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for (key, value) in values {
        if let Some(ch) = control_issue(key) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Key contains a control character (U+{:04X})", ch as u32),
            });
            continue;
        }
        if let Some(ch) = value_control_issue(value) {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: format!("Value contains a control character (U+{:04X})", ch as u32),
            });
            continue;
        }
        if let Some(meta) = sandbox_meta(key) {
            validate_field(key, value, &meta, &mut issues);
        } else if value.is_object() {
            issues.push(ValidationIssue {
                field: key.clone(),
                message: "Nested tables cannot be edited here; use the raw editor".to_string(),
            });
        }
    }
    issues
}

fn validate_field(key: &str, value: &Value, meta: &Meta, issues: &mut Vec<ValidationIssue>) {
    match meta.kind {
        "number" => {
            let number = match value {
                Value::Number(n) => n.as_f64(),
                Value::String(s) => s.parse::<f64>().ok(),
                _ => None,
            };
            match number {
                Some(n) if n.is_finite() => {
                    if let Some(min) = meta.min {
                        if n < min {
                            issues.push(ValidationIssue {
                                field: key.to_string(),
                                message: format!("Must be at least {min}"),
                            });
                        }
                    }
                    if let Some(max) = meta.max {
                        if n > max {
                            issues.push(ValidationIssue {
                                field: key.to_string(),
                                message: format!("Must be at most {max}"),
                            });
                        }
                    }
                }
                _ => issues.push(ValidationIssue {
                    field: key.to_string(),
                    message: "Must be a number".to_string(),
                }),
            }
        }
        "boolean" => {
            if !value.is_boolean() {
                issues.push(ValidationIssue {
                    field: key.to_string(),
                    message: "Must be true or false".to_string(),
                });
            }
        }
        "enum" => {
            if let Some(options) = meta.options {
                let rendered = match value {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                };
                if !options.iter().any(|o| o.eq_ignore_ascii_case(&rendered)) {
                    issues.push(ValidationIssue {
                        field: key.to_string(),
                        message: format!("Must be one of: {}", options.join(", ")),
                    });
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn humanizes_keys() {
        assert_eq!(humanize("PublicName"), "Public Name");
        assert_eq!(humanize("RCONPort"), "RCONPort");
        assert_eq!(humanize("zombie_speed"), "Zombie speed");
    }

    #[test]
    fn unknown_fields_are_advanced() {
        let doc = IniDocument::parse("WeirdCustomKey=42\nPublic=true\n");
        let fields = ini_fields(&doc);
        let weird = fields.iter().find(|f| f.key == "WeirdCustomKey").unwrap();
        assert!(weird.advanced);
        assert_eq!(weird.category, "Other");
        assert_eq!(weird.kind, "number");
        let public = fields.iter().find(|f| f.key == "Public").unwrap();
        assert!(!public.advanced);
    }

    #[test]
    fn rejects_control_characters_inside_arrays() {
        let map: Map<String, Value> =
            serde_json::from_str(r#"{"Mods":["SafeMod","Bad\nInjected=1"]}"#).unwrap();
        let issues = validate_ini(&map);
        assert!(
            issues
                .iter()
                .any(|issue| issue.message.contains("control character")),
            "{issues:?}"
        );
    }

    #[test]
    fn validates_bounds() {
        let map: Map<String, Value> =
            serde_json::from_str(r#"{"Port":99999,"MaxPlayers":0,"Public":"yes"}"#).unwrap();
        let issues = validate_ini(&map);
        assert_eq!(issues.len(), 3);
    }
}
