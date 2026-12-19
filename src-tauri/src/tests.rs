//! Tests de bout en bout (réseau + vrai lancement) : `cargo test -- --ignored --nocapture`
//! Le jeu est lancé hors-ligne dans un dossier temporaire puis arrêté dès que la fenêtre est créée.
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Notify;

use crate::{auth, config, install, launch, net::Reporter};

#[test]
fn offline_uuid_matches_python() {
    // uuid.UUID(bytes=hashlib.md5(b"OfflinePlayer:Steve").digest(), version=3)
    assert_eq!(auth::offline_uuid("Steve"), "5627dd98-e6be-3c21-b8a8-e92344183641");
}

#[test]
fn maven_paths() {
    assert_eq!(install::maven_path("net.fabricmc:fabric-loader:0.16.9", None).unwrap(), "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar");
    assert_eq!(install::maven_path("org.lwjgl:lwjgl:3.3.3:natives-windows", None).unwrap(), "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar");
    assert_eq!(install::maven_path("a.b:c:1@zip", None).unwrap(), "a/b/c/1/c-1.zip");
}

#[test]
fn log4j_xml_to_text() {
    let mut f = super::launch::tests_api::Log4jText::default();
    assert_eq!(f.feed("plain line").as_deref(), Some("plain line"));
    assert!(f.feed(r#"<log4j:Event logger="x" timestamp="0" level="INFO" thread="Render thread">"#).is_none());
    assert!(f.feed("  <log4j:Message><![CDATA[Hello]]></log4j:Message>").is_none());
    let out = f.feed("</log4j:Event>").unwrap();
    assert!(out.ends_with("[Render thread/INFO]: Hello"), "{out}");
}

async fn install_and_launch(loader: &str, mcv: &str) {
    let rep = Reporter::stdout();
    let mc = config::mc_dir();
    let t0 = std::time::Instant::now();
    let (id, v) = install::ensure_installed(&mc, loader, mcv, "", &rep).await.expect("installation");
    let java = install::ensure_java(&mc, &v, &rep).await.expect("java");
    println!("== {id} prêt en {:.1}s (java : {})", t0.elapsed().as_secs_f32(), java.display());

    let gamedir = std::env::temp_dir().join(format!("solvarix-test-{id}"));
    let uuid = auth::offline_uuid("SolvarixTest");
    let cmd = launch::build_command(&launch::LaunchOpts {
        mc: &mc, id: &id, version: &v, java: &java, gamedir: &gamedir, username: "SolvarixTest", uuid: &uuid, token: "0",
        ram: 2048, jvm_extra: "", server: "", world: None,
    }).expect("commande");

    // on arrête le jeu au bout de 60 s maximum
    let kill = Arc::new(Notify::new());
    let k2 = kill.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        k2.notify_waiters();
    });
    let code = launch::run(cmd, &gamedir, &rep, &kill).await.expect("lancement");
    let log = std::fs::read_to_string(gamedir.join("logs/latest.log")).unwrap_or_default();
    let ok = ["Backend library", "LWJGL", "Created: ", "Sound engine started", "Reloading ResourceManager"].iter().any(|m| log.contains(m));
    println!("== code de sortie {code}, jeu démarré : {ok}");
    assert!(ok, "Minecraft n'a pas démarré (voir la sortie ci-dessus)");
}

#[tokio::test]
#[ignore]
async fn e2e_fabric_recent() {
    install_and_launch("fabric", "1.21.4").await;
}

#[tokio::test]
#[ignore]
async fn e2e_vanilla_legacy() {
    install_and_launch("vanilla", "1.12.2").await;
}
