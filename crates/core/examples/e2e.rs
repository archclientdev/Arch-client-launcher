//! End-to-end test against mockserver.py: download Java → install Fabric/vanilla → build the command → run a fake game → fake Microsoft sign-in.
use archcore::{auth, config::Config, java, launch, loaders, modrinth, mojang, Ctx, Level};
use std::sync::{Arc, Mutex};

fn check(cond: bool, what: &str) { if !cond { eprintln!("FAIL: {what}"); std::process::exit(1); } println!("ok   {what}"); }

fn main() {
    let tmp = std::env::temp_dir().join(format!("arch-e2e-{}", archcore::util::now_secs()));
    std::env::set_var("ARCH_CONFIG_DIR", tmp.join("cfg")); std::env::set_var("ARCH_CACHE_DIR", tmp.join("cache"));
    let lines: Arc<Mutex<Vec<String>>> = Arc::default();
    let l2 = lines.clone();
    let ctx = Ctx::new(move |lv, m| { if lv != Level::Dim { println!("  [{lv:?}] {m}"); } l2.lock().unwrap().push(m.to_string()); }, |_, _| {});

    let mut cfg = Config::default();
    cfg.mc_dir = tmp.join("mc").to_string_lossy().into_owned();
    let mc = cfg.mc_path();

    // --- Java: not installed → download from the fake Adoptium, verify sha256, extract, probe
    let j = java::ensure(&ctx, "/nonexistent/java", 21).expect("java::ensure");
    check(j.major == 21 && j.bits == 64, "Java 21 downloaded and detected (21, 64-bit)");
    check(java::find_any("", 21).is_some(), "the launcher-installed Java is found next time");

    // --- vanilla 1.21.1 + Fabric
    check(loaders::supports("fabric", "1.21.1") == Some(true) && loaders::supports("fabric", "1.12.2") == Some(false), "Fabric: supports 1.21.1, not 1.12.2");
    check(loaders::list_versions("fabric", "release").unwrap() == vec!["1.21.1".to_string()], "Fabric version list is filtered correctly");
    let id = loaders::install(&ctx, &mc, "fabric", "1.21.1", Some(&j.exe)).expect("install fabric");
    check(id == "fabric-loader-0.16.5-1.21.1", "Fabric picks the stable loader 0.16.5");
    check(loaders::find_installed(&mc, "fabric", "1.21.1").as_deref() == Some(id.as_str()), "find_installed sees the Fabric install");
    check(mojang::client_jar_path(&mc, &id).is_file(), "client jar is copied into the Fabric version folder");
    check(mc.join("assets/objects").read_dir().unwrap().count() == 2, "2 assets downloaded with the right hash");
    check(mc.join("assets/log_configs/client-1.12.xml").is_file(), "log4j config (Log4Shell fix) downloaded");
    check(!mc.join("libraries/com/example/winonly").exists(), "Windows-only library is skipped on Linux");

    // --- build the command + run the fake game
    let auth = launch::GameAuth { name: "Bob".into(), uuid: auth::offline_uuid("Bob"), token: "SECRET_TOKEN_123".into(), microsoft: false };
    let gdir = tmp.join("game");
    let st = launch::start(&ctx, &cfg, &id, &gdir, &j, &auth, 2048, mojang::Features::default()).expect("launch::start");
    let mut child = st.child;
    check(child.wait().unwrap().success(), "fake game process exits with code 0");
    let log = std::fs::read_to_string(&st.log_path).unwrap();
    let args = log.trim().strip_prefix("FAKE_JAVA_ARGS: ").expect("log contains the arguments").to_string();
    check(args.contains("-Xmx2048M") && args.contains("-Dlog4j2.formatMsgNoLookups=true"), "JVM flags: -Xmx and the Log4Shell fix");
    check(args.contains("net.fabricmc.loader.impl.launch.knot.KnotClient"), "mainClass comes from the Fabric profile");
    check(args.contains("--username Bob") && args.contains("--accessToken SECRET_TOKEN_123") && args.contains("--userType legacy"), "game arguments have their variables substituted");
    check(args.contains("fabric-loader-0.16.5.jar") && args.contains("logging-1.0.0.jar") && args.contains("lwjgl-3.3.3-natives-linux.jar"), "classpath has the Fabric lib + vanilla lib + Linux natives");
    check(!args.contains("winonly") && !args.contains("natives-linux-arm64") && !args.contains("--demo") && !args.contains("--width"), "OS/arch/feature rules drop the right libraries and arguments");
    check(args.contains("-Dlog4j.configurationFile=") && args.contains("-XX:+UseG1GC"), "log4j config + G1GC");
    check(!st.command_preview.contains("SECRET_TOKEN_123"), "access token is masked in the command preview");
    let mut pos = 0; let shown = launch::read_new_log(&st.log_path, &mut pos);
    check(shown.iter().all(|l| !l.contains("SECRET_TOKEN_123")), "access token is masked in the displayed log");

    // --- custom resolution turns the feature on
    let st2 = launch::start(&ctx, &cfg, &id, &gdir, &j, &auth, 2048, mojang::Features { resolution: Some((1280, 720)), demo: true }).unwrap();
    let _ = { let mut c = st2.child; c.wait() };
    let l2 = std::fs::read_to_string(&st2.log_path).unwrap();
    check(l2.contains("--width 1280 --height 720") && l2.contains("--demo"), "has_custom_resolution/is_demo_user features work");

    // --- vanilla 1.12.2: natives + assets virtual + minecraftArguments
    let id12 = loaders::install(&ctx, &mc, "vanilla", "1.12.2", None).expect("install 1.12.2");
    check(id12 == "1.12.2", "vanilla 1.12.2 installs");
    check(mc.join("assets/virtual/legacy/minecraft/sounds/a.ogg").is_file(), "legacy assets are mapped to assets/virtual/legacy");
    let st3 = launch::start(&ctx, &cfg, &id12, &tmp.join("g12"), &j, &auth, 2048, mojang::Features::default()).unwrap();
    let _ = { let mut c = st3.child; c.wait() };
    let l3 = std::fs::read_to_string(&st3.log_path).unwrap();
    check(l3.contains("--versionType release") && l3.contains("--assetIndex legacy") && l3.contains("-Djava.library.path="), "legacy minecraftArguments format");
    check(mc.join("versions/1.12.2/natives/libjinput-linux64.so").is_file() && !mc.join("versions/1.12.2/natives/META-INF").exists(), "legacy natives are extracted without META-INF");

    // --- Microsoft: refresh via Xbox → XSTS → Minecraft services
    let ms = auth::refresh("my-client", "OLD_REFRESH").expect("ms refresh");
    check(ms.name == "MsPlayer" && ms.access_token == "MC_ACCESS_TOKEN_VALUE" && ms.refresh_token == "MS_REFRESH_NEW", "Microsoft/Xbox/XSTS/Minecraft sign-in chain (mock)");

    // --- Modrinth: search, install a mod + required dependency, SHA-512 check
    let (hits, total) = modrinth::search("sodium", "mod", "1.21.1", &["fabric"], 0, 20).unwrap();
    check(total == 18 && hits.len() == 18 && hits[0].title == "Sodium" && hits[0].downloads == 1000, "Modrinth: search");
    let inst = modrinth::Installer { ctx: &ctx, game_dir: gdir.clone(), mc: "1.21.1".into(), loaders: vec!["fabric"] };
    let got = inst.install("sodium", "mod", true).unwrap();
    check(got.contains(&"sodium-1.jar".to_string()) && got.contains(&"fabric-api.jar".to_string()), "Modrinth: installs a mod with its required dependency");
    check(gdir.join("mods/sodium-1.jar").is_file() && gdir.join(".arch-installed.json").is_file(), "Modrinth: files are in mods/ and tracked in the ledger");

    // --- .mrpack modpack
    let ipath = tmp.join("instances");
    let info = modrinth::install_modpack_project(&ctx, "mypack", "1.21.1", &ipath).unwrap();
    check(info.name == "My Pack" && info.mc_version == "1.21.1" && info.loader == "fabric" && info.loader_version == "0.16.5", "Modpack: version + loader read correctly");
    check(info.dir.join("mods/packmod.jar").is_file() && info.dir.join("config/pack.toml").is_file() && info.dir.join("options.txt").is_file(), "Modpack: files downloaded + overrides and client-overrides extracted");
    let info2 = modrinth::install_modpack_project(&ctx, "mypack", "1.21.1", &ipath).unwrap();
    check(info2.dir != info.dir, "Modpack: a second install creates a new instance without overwriting");
    let vid = loaders::install_with(&ctx, &mc, &info.loader, &info.mc_version, Some(&info.loader_version), Some(&j.exe)).unwrap();
    check(vid == "fabric-loader-0.16.5-1.21.1", "Modpack: installs the exact loader version the pack asks for");
    std::fs::write(tmp.join("evil.mrpack"), archcore::net::get_bytes(&format!("{}/dl/evil.mrpack", std::env::var("ARCH_LIBRARIES_URL").unwrap().replace("/libs", "")), 1 << 20).unwrap()).unwrap();
    let evil = modrinth::install_mrpack(&ctx, &tmp.join("evil.mrpack"), &ipath);
    check(evil.is_err() && !tmp.join("evil.txt").exists(), "Modpack: ../ paths inside the pack are blocked");

    // --- security: a download with the wrong hash must be rejected
    let bad = archcore::net::download(&ctx, &format!("{}/libs/com/mojang/logging/1.0.0/logging-1.0.0.jar", std::env::var("ARCH_LIBRARIES_URL").unwrap()), &tmp.join("x.jar"), &archcore::net::Hash::sha1(&"0".repeat(40)), |_| {});
    check(bad.is_err() && !tmp.join("x.jar").exists(), "a file with a wrong hash is rejected and no file is left behind");
    println!("\nE2E OK");
}
