use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Map, Value};

use crate::config_ini::IniDocument;
use crate::config_meta::{
    ini_fields, sandbox_fields, validate_ini, validate_ini_document, validate_sandbox,
    validate_sandbox_document, ConfigFileDto, ValidationIssue,
};
use crate::config_sandbox::SandboxDocument;
use crate::error::AppError;
use crate::models::ServerRow;
use crate::runtime::Runtime;
use crate::util::sanitize_single_line;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigFileKind {
    Ini,
    Sandbox,
}

impl ConfigFileKind {
    pub fn parse(value: &str) -> Result<Self, AppError> {
        match value {
            "ini" => Ok(Self::Ini),
            "sandbox" => Ok(Self::Sandbox),
            _ => Err(AppError::bad_request(
                "INVALID_CONFIG_FILE",
                "file must be 'ini' or 'sandbox'",
            )),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ini => "ini",
            Self::Sandbox => "sandbox",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConfigView {
    pub ini: ConfigFileDto,
    pub sandbox: ConfigFileDto,
    pub restart_required: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ConfigUpdate {
    pub ini: Option<Map<String, Value>>,
    pub sandbox: Option<Map<String, Value>>,
    pub raw_ini: Option<String>,
    pub raw_sandbox: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ConfigUpdateResult {
    pub restart_required: bool,
    pub warnings: Vec<String>,
    pub ini: ConfigFileDto,
    pub sandbox: ConfigFileDto,
}

pub struct ConfigStore<'a> {
    pub runtime: &'a dyn Runtime,
    pub server: &'a ServerRow,
    pub data_dir: &'a Path,
}

impl<'a> ConfigStore<'a> {
    pub fn new(runtime: &'a dyn Runtime, server: &'a ServerRow, data_dir: &'a Path) -> Self {
        Self {
            runtime,
            server,
            data_dir,
        }
    }

    pub fn ini_rel(&self) -> String {
        format!("Server/{}.ini", self.server.server_name)
    }

    pub fn sandbox_rel(&self) -> String {
        format!("Server/{}_SandboxVars.lua", self.server.server_name)
    }

    pub fn rel(&self, kind: ConfigFileKind) -> String {
        match kind {
            ConfigFileKind::Ini => self.ini_rel(),
            ConfigFileKind::Sandbox => self.sandbox_rel(),
        }
    }

    pub fn display_path(&self, kind: ConfigFileKind) -> String {
        let filename = match kind {
            ConfigFileKind::Ini => format!("{}.ini", self.server.server_name),
            ConfigFileKind::Sandbox => format!("{}_SandboxVars.lua", self.server.server_name),
        };
        match self.runtime.kind() {
            crate::config::RuntimeKind::Mock => self
                .data_dir
                .join("servers")
                .join(&self.server.slug)
                .join("Zomboid")
                .join("Server")
                .join(filename)
                .display()
                .to_string(),
            crate::config::RuntimeKind::Docker => {
                format!("/home/steam/Zomboid/Server/{filename}")
            }
        }
    }

    pub async fn load_ini(&self) -> Result<IniDocument, AppError> {
        match self
            .runtime
            .read_server_file(self.server, &self.ini_rel())
            .await?
        {
            Some(raw) => Ok(IniDocument::parse(&raw)),
            None => {
                let raw = default_ini(self.server);
                self.runtime
                    .write_server_file(self.server, &self.ini_rel(), &raw)
                    .await?;
                Ok(IniDocument::parse(&raw))
            }
        }
    }

    pub async fn load_sandbox(&self) -> Result<SandboxDocument, AppError> {
        match self
            .runtime
            .read_server_file(self.server, &self.sandbox_rel())
            .await?
        {
            Some(raw) if raw.contains("SandboxVars") => Ok(SandboxDocument::parse(&raw)),
            _ => {
                let raw = default_sandbox(self.server);
                self.runtime
                    .write_server_file(self.server, &self.sandbox_rel(), &raw)
                    .await?;
                Ok(SandboxDocument::parse(&raw))
            }
        }
    }

    pub async fn view(&self) -> Result<ConfigView, AppError> {
        let ini = self.load_ini().await?;
        let sandbox = self.load_sandbox().await?;
        Ok(ConfigView {
            ini: self.ini_dto(&ini),
            sandbox: self.sandbox_dto(&sandbox),
            restart_required: self.server.restart_required != 0,
        })
    }

    pub fn ini_dto(&self, doc: &IniDocument) -> ConfigFileDto {
        let values: Map<String, Value> = doc.values().into_iter().collect();
        ConfigFileDto {
            file: "ini".to_string(),
            path: self.display_path(ConfigFileKind::Ini),
            raw: doc.raw(),
            values,
            fields: ini_fields(doc),
        }
    }

    pub fn sandbox_dto(&self, doc: &SandboxDocument) -> ConfigFileDto {
        let values: Map<String, Value> = doc.values().into_iter().collect();
        ConfigFileDto {
            file: "sandbox".to_string(),
            path: self.display_path(ConfigFileKind::Sandbox),
            raw: doc.raw(),
            values,
            fields: sandbox_fields(doc),
        }
    }

    pub async fn update(
        &self,
        update: &ConfigUpdate,
        restart: bool,
    ) -> Result<ConfigUpdateResult, AppError> {
        if let Some(map) = &update.ini {
            let issues = validate_ini(map);
            if !issues.is_empty() {
                return Err(validation_error(issues));
            }
        }
        if let Some(map) = &update.sandbox {
            let issues = validate_sandbox(map);
            if !issues.is_empty() {
                return Err(validation_error(issues));
            }
        }
        if update
            .raw_ini
            .as_ref()
            .is_some_and(|s| s.len() > 2 * 1024 * 1024)
            || update
                .raw_sandbox
                .as_ref()
                .is_some_and(|s| s.len() > 2 * 1024 * 1024)
        {
            return Err(AppError::bad_request(
                "CONFIG_TOO_LARGE",
                "Configuration payload exceeds 2 MiB",
            ));
        }
        if update
            .raw_ini
            .as_deref()
            .is_some_and(|raw| raw.contains('\0'))
            || update
                .raw_sandbox
                .as_deref()
                .is_some_and(|raw| raw.contains('\0'))
        {
            return Err(AppError::bad_request(
                "INVALID_CONFIG",
                "Configuration contains NUL bytes",
            ));
        }

        let mut warnings = Vec::new();
        let mut ini = self.load_ini().await?;
        let mut sandbox = self.load_sandbox().await?;
        let before_ini = ini.raw();
        let before_sandbox = sandbox.raw();

        if let Some(raw) = &update.raw_ini {
            let parsed = IniDocument::parse(raw);
            let issues = validate_ini_document(&parsed.string_values());
            if !issues.is_empty() {
                return Err(validation_error(issues));
            }
            ini = parsed;
        }
        if let Some(raw) = &update.raw_sandbox {
            if !raw.contains("SandboxVars") {
                return Err(AppError::bad_request(
                    "INVALID_SANDBOX",
                    "Sandbox file must define the SandboxVars table",
                ));
            }
            let parsed = SandboxDocument::parse(raw);
            let issues = validate_sandbox_document(&parsed);
            if !issues.is_empty() {
                return Err(validation_error(issues));
            }
            sandbox = parsed;
        }
        if let Some(map) = &update.ini {
            ini.apply_map(map);
        }
        if let Some(map) = &update.sandbox {
            sandbox.apply_map(map);
        }

        if update.ini.as_ref().is_some_and(|m| {
            m.contains_key("DefaultPort")
                || m.contains_key("Port")
                || m.contains_key("UDPPort")
                || m.contains_key("RCONPort")
        }) {
            warnings.push("Port changes require the server to restart.".to_string());
        }
        if update
            .ini
            .as_ref()
            .is_some_and(|m| m.contains_key("Mods") || m.contains_key("WorkshopItems"))
        {
            warnings.push(
                "Mods/WorkshopItems are normally managed from the Mods page. Saving here updates existing enable flags; add or remove mods on the Mods page so its metadata and load order stay in sync."
                    .to_string(),
            );
        }

        let ini_changed = ini.raw() != before_ini;
        let sandbox_changed = sandbox.raw() != before_sandbox;
        if ini_changed {
            self.runtime
                .write_server_file(self.server, &self.ini_rel(), &ini.raw())
                .await?;
        }
        if sandbox_changed {
            if let Err(err) = self
                .runtime
                .write_server_file(self.server, &self.sandbox_rel(), &sandbox.raw())
                .await
            {
                // Best-effort rollback of the first file so the pair does not
                // diverge when the second write fails.
                if ini_changed {
                    let _ = self
                        .runtime
                        .write_server_file(self.server, &self.ini_rel(), &before_ini)
                        .await;
                }
                return Err(err.into());
            }
        }

        let mut restart_required = self.server.restart_required != 0;
        if !self.server.is_running() {
            restart_required = false;
        } else if ini_changed || sandbox_changed {
            restart_required = true;
        }
        if restart && self.server.is_running() {
            warnings.push("Restart requested; the panel will restart the server.".to_string());
        }

        Ok(ConfigUpdateResult {
            restart_required,
            warnings,
            ini: self.ini_dto(&ini),
            sandbox: self.sandbox_dto(&sandbox),
        })
    }

    pub fn validate(
        ini: Option<&Map<String, Value>>,
        sandbox: Option<&Map<String, Value>>,
    ) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        if let Some(map) = ini {
            issues.extend(validate_ini(map));
        }
        if let Some(map) = sandbox {
            issues.extend(validate_sandbox(map));
        }
        issues
    }

    pub async fn get_raw(&self, kind: ConfigFileKind) -> Result<(String, String), AppError> {
        let raw = match kind {
            ConfigFileKind::Ini => self.load_ini().await?.raw(),
            ConfigFileKind::Sandbox => self.load_sandbox().await?.raw(),
        };
        Ok((kind.as_str().to_string(), raw))
    }

    pub async fn put_raw(&self, kind: ConfigFileKind, content: &str) -> Result<(), AppError> {
        if content.len() > 2 * 1024 * 1024 {
            return Err(AppError::bad_request(
                "CONFIG_TOO_LARGE",
                "Configuration payload exceeds 2 MiB",
            ));
        }
        if content.contains('\0') {
            return Err(AppError::bad_request(
                "INVALID_CONFIG",
                "Configuration contains NUL bytes",
            ));
        }
        match kind {
            ConfigFileKind::Ini => {
                let doc = IniDocument::parse(content);
                let issues = validate_ini_document(&doc.string_values());
                if !issues.is_empty() {
                    return Err(validation_error(issues));
                }
            }
            ConfigFileKind::Sandbox => {
                if !content.contains("SandboxVars") {
                    return Err(AppError::bad_request(
                        "INVALID_SANDBOX",
                        "Sandbox file must define the SandboxVars table",
                    ));
                }
                let doc = SandboxDocument::parse(content);
                let issues = validate_sandbox_document(&doc);
                if !issues.is_empty() {
                    return Err(validation_error(issues));
                }
            }
        }
        self.runtime
            .write_server_file(self.server, &self.rel(kind), content)
            .await?;
        Ok(())
    }
}

pub async fn write_defaults(
    runtime: &dyn Runtime,
    server: &ServerRow,
    data_dir: &Path,
) -> Result<(), AppError> {
    let store = ConfigStore::new(runtime, server, data_dir);
    let ini = default_ini(server);
    let sandbox = default_sandbox(server);
    if runtime
        .read_server_file(server, &store.ini_rel())
        .await?
        .is_none()
    {
        runtime
            .write_server_file(server, &store.ini_rel(), &ini)
            .await?;
    }
    if runtime
        .read_server_file(server, &store.sandbox_rel())
        .await?
        .is_none()
    {
        runtime
            .write_server_file(server, &store.sandbox_rel(), &sandbox)
            .await?;
    }
    Ok(())
}

fn validation_error(issues: Vec<ValidationIssue>) -> AppError {
    let details = issues
        .iter()
        .map(|i| serde_json::json!({"field": i.field, "message": i.message}))
        .collect::<Vec<_>>();
    AppError::validation("Configuration is invalid", Value::Array(details))
}

pub fn default_ini(server: &ServerRow) -> String {
    let public_name = sanitize_single_line(&server.public_name, 120);
    let description = sanitize_single_line(&server.description, 250);
    let (port, udp_port, rcon_port) = if server.runtime == "docker" {
        (16261, 16262, 27015)
    } else {
        (server.port, server.udp_port, server.rcon_port)
    };
    format!(
        "# Project Zomboid server configuration\n\
# Managed by Spiffo Panel. Comments and unknown keys are preserved.\n\
PVP={pvp}\n\
PauseEmpty=true\n\
GlobalChat=true\n\
ChatStreams=s,r,a,w,y,se,f,g,h,i,j,k,l,m,n,o,p,q,t,u,v,x,z\n\
Open=true\n\
ServerWelcomeMessage=Welcome to {public_name}. Stay alive.\n\
LogLocalChat=false\n\
AutoCreateUserInWhiteList=false\n\
DisplayUsername=false\n\
ShowFirstAndLastName=false\n\
SafetySystem=true\n\
ShowSafety=true\n\
SafetyToggleTimer=2\n\
SafetyCooldownTimer=3\n\
SpawnPoint=0,0,0\n\
Public={public}\n\
PublicName={public_name}\n\
PublicDescription={description}\n\
DefaultPort={port}\n\
UDPPort={udp}\n\
SteamPort1=8766\n\
SteamPort2=8767\n\
UPnPMode=2\n\
PingLimit=250\n\
MaxPlayers={max_players}\n\
ServerPlayerID={player_id}\n\
Map={map}\n\
RCONPort={rcon_port}\n\
RCONPassword={rcon_password}\n\
Mods=\n\
WorkshopItems=\n\
SteamVAC=true\n\
# Advanced\n\
AntiCheatProtectionType1=true\n\
AntiCheatProtectionType2=true\n\
AntiCheatProtectionType3=true\n\
AntiCheatProtectionType4=true\n\
AntiCheatProtectionType5=true\n\
AntiCheatProtectionType6=true\n\
AntiCheatProtectionType7=true\n\
AntiCheatProtectionType8=true\n\
AntiCheatProtectionType9=true\n\
AntiCheatProtectionType10=true\n\
AntiCheatProtectionType11=true\n\
AntiCheatProtectionType12=true\n\
AntiCheatProtectionType13=true\n\
AntiCheatProtectionType14=true\n\
AntiCheatProtectionType15=true\n\
AntiCheatProtectionType16=true\n\
AntiCheatProtectionType17=true\n\
AntiCheatProtectionType18=true\n\
AntiCheatProtectionType19=true\n\
AntiCheatProtectionType20=true\n",
        public = if server.public_listing != 0 {
            "true"
        } else {
            "false"
        },
        pvp = if server.pvp != 0 { "true" } else { "false" },
        port = port,
        udp = udp_port,
        max_players = server.max_players,
        player_id = server.port,
        map = server.map_name,
        rcon_port = rcon_port,
        rcon_password = server.rcon_password,
    )
}

pub fn default_sandbox(server: &ServerRow) -> String {
    let mut values: BTreeMap<&str, String> = BTreeMap::new();
    for (key, value) in [
        ("Version", "4"),
        ("Zombies", "4"),
        ("Distribution", "1"),
        ("ZombieCount", "1"),
        ("ZombieAttractionMultiplier", "1"),
        ("ZombieHealth", "1"),
        ("ZombieSpeed", "1"),
        ("ZombieStrength", "1"),
        ("ZombieToughness", "1"),
        ("ZombieCognition", "3"),
        ("ZombieMemory", "2"),
        ("ZombieSight", "1"),
        ("ZombieHearing", "1"),
        ("ZombieCrawlers", "5"),
        ("ZombieFences", "0.2"),
        ("ZombieLore", "1"),
        ("ZombieLoreSpeed", "1"),
        ("LootRespawn", "\"Never\""),
        ("LootZombieChance", "8"),
        ("FoodLootNew", "1"),
        ("CannedFoodLootNew", "1"),
        ("WeaponLootNew", "1"),
        ("MedicalLootNew", "1"),
        ("MechanicsLootNew", "1"),
        ("LiteratureLootNew", "1"),
        ("SurvivalGearsLootNew", "1"),
        ("ClothingLootNew", "1"),
        ("VehicleSpawn", "1"),
        ("VehicleEasyUse", "false"),
        ("VehicleGasConsumption", "1"),
        ("VehicleDamage", "1"),
        ("CarAlarm", "10"),
        ("DayLength", "1"),
        ("StartYear", "1993"),
        ("StartMonth", "7"),
        ("StartDay", "9"),
        ("StartTime", "9"),
        ("TimeSinceApc", "0"),
        ("Temperature", "0"),
        ("RainChance", "50"),
        ("FogChance", "10"),
        ("SnowChance", "10"),
        ("StormChance", "10"),
        ("WaterShut", "0"),
        ("ElecShut", "0"),
        ("WaterShutModifier", "14"),
        ("ElecShutModifier", "14"),
        ("AlarmDecay", "1"),
        ("LockedHouses", "10"),
        ("Helicopter", "\"Once\""),
        ("MetaEvent", "1"),
        ("Farming", "true"),
        ("FarmingSpeed", "1"),
        ("FarmingYield", "1"),
        ("PlantResilience", "1"),
        ("PlantAbundance", "1"),
        ("CompostTime", "168"),
        ("MeleeDamageMultiplier", "1"),
        ("FirearmDamageMultiplier", "1"),
        ("FirearmNoiseMultiplier", "1"),
        ("GunRecoil", "1"),
        ("AmmoLoot", "1"),
        ("MeleeWeaponLoot", "1"),
        ("FirearmLoot", "1"),
        ("PVP", "false"),
        ("PVPMeleeDamageModifier", "1"),
        ("PVPFirearmDamageModifier", "1"),
        ("SafetySystem", "true"),
        ("ShowSafety", "true"),
        ("SafetyToggleTimer", "2"),
        ("SafetyCooldownTimer", "3"),
        ("ServerWelcomeMessage", "\"Welcome to the apocalypse.\""),
    ] {
        values.insert(key, value.to_string());
    }
    let mut out = String::from("-- Project Zomboid sandbox settings\n");
    out.push_str("-- Spiffo Panel preserves comments and unknown keys.\n");
    out.push_str("SandboxVars = {\n");
    for (key, value) in values {
        out.push_str(&format!("    {key} = {value},\n"));
    }
    out.push_str("}\n");
    let _ = server;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_files_parse() {
        let server = crate::seed::test_server_row();
        let ini = IniDocument::parse(&default_ini(&server));
        assert_eq!(ini.get("RCONPort"), Some("27015"));
        assert_eq!(ini.get("PublicName"), Some("Riverside Requiem"));
        let sandbox = SandboxDocument::parse(&default_sandbox(&server));
        assert!(sandbox.has_sandbox_table());
        assert!(sandbox.values().contains_key("Zombies"));
        assert!(!sandbox_fields(&sandbox).is_empty());
    }
}
