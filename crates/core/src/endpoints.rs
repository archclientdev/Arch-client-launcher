//! Service endpoints. The ARCH_*_URL environment variables can point them at a mock server for offline tests.
fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| default.to_string()).trim_end_matches('/').to_string()
}
pub fn manifest_url() -> String { env_or("ARCH_MANIFEST_URL", "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json") }
pub fn resources_url() -> String { env_or("ARCH_RESOURCES_URL", "https://resources.download.minecraft.net") }
pub fn libraries_url() -> String { env_or("ARCH_LIBRARIES_URL", "https://libraries.minecraft.net") }
pub fn adoptium_url() -> String { env_or("ARCH_ADOPTIUM_URL", "https://api.adoptium.net") }
pub fn fabric_meta_url() -> String { env_or("ARCH_FABRIC_URL", "https://meta.fabricmc.net") }
pub fn quilt_meta_url() -> String { env_or("ARCH_QUILT_URL", "https://meta.quiltmc.org") }
pub fn forge_maven_url() -> String { env_or("ARCH_FORGE_URL", "https://maven.minecraftforge.net") }
pub fn forge_files_url() -> String { env_or("ARCH_FORGE_FILES_URL", "https://files.minecraftforge.net") }
pub fn neoforge_maven_url() -> String { env_or("ARCH_NEOFORGE_URL", "https://maven.neoforged.net") }
pub fn modrinth_url() -> String { env_or("ARCH_MODRINTH_URL", "https://api.modrinth.com/v2") }
pub fn minecraft_services_url() -> String { env_or("ARCH_MCSERVICES_URL", "https://api.minecraftservices.com") }
pub fn ms_authority_url() -> String { env_or("ARCH_MS_URL", "https://login.microsoftonline.com/consumers/oauth2/v2.0") }
pub fn xbl_url() -> String { env_or("ARCH_XBL_URL", "https://user.auth.xboxlive.com") }
pub fn xsts_url() -> String { env_or("ARCH_XSTS_URL", "https://xsts.auth.xboxlive.com") }
