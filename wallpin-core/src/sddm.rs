use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use crate::{db::Wallpaper, desktop::has_bin};

pub const THEME_NAME: &str = "aether-wallpin";
pub const SYSTEM_THEME_DIR: &str = "/usr/share/sddm/themes/aether-wallpin";
pub const SDDM_CONF_PATH: &str = "/etc/sddm.conf.d/10-aether-wallpin.conf";

#[derive(Debug, Clone, Serialize)]
pub struct SddmStatus {
    pub has_sddm: bool,
    pub has_greeter_qt6: bool,
    pub has_pkexec: bool,
    pub staged_dir: String,
    pub system_theme_installed: bool,
    pub config_active: bool,
    pub staged_wallpaper_title: Option<String>,
}

pub fn staged_theme_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("sddm-theme").join(THEME_NAME)
}

pub fn get_status(data_dir: &Path) -> SddmStatus {
    let staged = staged_theme_dir(data_dir);
    let system_installed = Path::new(SYSTEM_THEME_DIR).join("Main.qml").is_file();
    let config_active = fs::read_to_string(SDDM_CONF_PATH)
        .map(|s| s.contains(THEME_NAME))
        .unwrap_or(false);
    let staged_wallpaper_title = fs::read_to_string(staged.join("wallpin_title.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    SddmStatus {
        has_sddm: has_bin("sddm"),
        has_greeter_qt6: has_bin("sddm-greeter-qt6") || has_bin("sddm-greeter"),
        has_pkexec: has_bin("pkexec"),
        staged_dir: staged.to_string_lossy().to_string(),
        system_theme_installed: system_installed,
        config_active,
        staged_wallpaper_title,
    }
}

pub fn prepare_theme(data_dir: &Path, wp: &Wallpaper) -> Result<PathBuf, String> {
    prepare_theme_with_layout(data_dir, wp, "glass")
}

pub fn prepare_theme_with_layout(data_dir: &Path, wp: &Wallpaper, layout: &str) -> Result<PathBuf, String> {
    let dir = staged_theme_dir(data_dir);
    let _ = fs::create_dir_all(&dir);
    let src = Path::new(&wp.file_path);
    if !src.exists() {
        return Err("El archivo del fondo no existe en disco.".into());
    }
    if let Ok(entries) = fs::read_dir(&dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("background.") {
                let _ = fs::remove_file(e.path());
            }
        }
    }

    let is_video = wp.kind == "video"
        || src
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| ["mp4", "webm", "mkv", "mov"].contains(&e.to_lowercase().as_str()))
            .unwrap_or(false);

    let bg_file: String;
    let mut video_file = String::new();

    if is_video && src.is_file() {
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
        let dst_vid = dir.join(format!("background.{ext}"));
        fs::copy(src, &dst_vid).map_err(|e| format!("No se pudo copiar el video: {e}"))?;
        video_file = format!("background.{ext}");

        let dst_poster = dir.join("background.jpg");
        bg_file = "background.jpg".into();
        if has_bin("ffmpeg") {
            let _ = Command::new("ffmpeg")
                .args(["-y", "-i", &src.to_string_lossy(), "-frames:v", "1", "-q:v", "2", &dst_poster.to_string_lossy()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        } else if !wp.thumb_path.is_empty() && Path::new(&wp.thumb_path).is_file() {
            let _ = fs::copy(&wp.thumb_path, &dst_poster);
        }
    } else if src.is_file() {
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("png").to_lowercase();
        let target_name = format!("background.{ext}");
        fs::copy(src, dir.join(&target_name)).map_err(|e| format!("No se pudo copiar la imagen: {e}"))?;
        bg_file = target_name;
    } else if !wp.thumb_path.is_empty() && Path::new(&wp.thumb_path).is_file() {
        fs::copy(&wp.thumb_path, dir.join("background.jpg"))
            .map_err(|e| format!("No se pudo copiar la miniatura: {e}"))?;
        bg_file = "background.jpg".into();
    } else {
        return Err("Este tipo de fondo no tiene imagen o video exportable para SDDM.".into());
    }

    let metadata = (
        "[SddmGreeterTheme]\n\
         Name=AETHER WallPin\n\
         Description=Tema SDDM minimalista generado desde AETHER x WallPin\n\
         Author=AETHER x WallPin\n\
         Copyright=(c) 2026\n\
         License=MIT\n\
         Type=sddm-theme\n\
         Version=2.5.0\n\
         Website=https://github.com/Almamu/linux-wallpaperengine\n\
         MainScript=Main.qml\n\
         ConfigFile=theme.conf\n\
         QtVersion=6\n"
    ).to_string();

    let theme_conf = format!(
        "[General]\n\
         background={bg_file}\n\
         video={video_file}\n\
         font=Inter\n\
         accent=#83aaff\n\
         title={}\nlayout={layout}\n",
        wp.title.replace('\n', " ")
    );

    let multimedia_import = if is_video { "import QtMultimedia\n" } else { "" };
    let video_nodes = if is_video {
        r#"
    MediaPlayer {
        id: bgPlayer
        source: root.hasVideo ? Qt.resolvedUrl(config.video) : ""
        loops: MediaPlayer.Infinite
        audioOutput: AudioOutput { muted: true }
        videoOutput: bgVideo
        Component.onCompleted: if (root.hasVideo) play()
    }

    VideoOutput {
        id: bgVideo
        anchors.fill: parent
        fillMode: VideoOutput.PreserveAspectCrop
        visible: root.hasVideo
    }
"#
    } else {
        ""
    };

    let main_qml = format!(
        r##"import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
{multimedia_import}import SddmComponents 2.0

Rectangle {{
    id: root
    width: 1920
    height: 1080
    color: "#0c1018"

    property bool hasVideo: config.video !== undefined && config.video !== ""
    property int sessionIndex: sessionModel.lastIndex >= 0 ? sessionModel.lastIndex : 0
    property int userIndex: userModel.lastIndex >= 0 ? userModel.lastIndex : 0

    Image {{
        id: bgImage
        anchors.fill: parent
        source: config.background || "background.jpg"
        fillMode: Image.PreserveAspectCrop
        smooth: true
    }}
{video_nodes}
    Rectangle {{
        anchors.fill: parent
        gradient: Gradient {{
            GradientStop {{ position: 0.0; color: "#44070a10" }}
            GradientStop {{ position: 0.55; color: "#22070a10" }}
            GradientStop {{ position: 1.0; color: "#99070a10" }}
        }}
    }}

    Column {{
        anchors.top: parent.top
        anchors.topMargin: parent.height * 0.12
        anchors.horizontalCenter: parent.horizontalCenter
        spacing: 6

        Text {{
            id: clockText
            anchors.horizontalCenter: parent.horizontalCenter
            color: "#f2f5ff"
            font.pixelSize: Math.max(48, root.height * 0.085)
            font.weight: Font.Light
            text: Qt.formatTime(new Date(), "hh:mm")
        }}

        Text {{
            id: dateText
            anchors.horizontalCenter: parent.horizontalCenter
            color: "#b7c5e6"
            font.pixelSize: Math.max(14, root.height * 0.02)
            text: Qt.formatDate(new Date(), "dddd, d MMMM")
        }}

        Timer {{
            interval: 1000
            running: true
            repeat: true
            onTriggered: {{
                clockText.text = Qt.formatTime(new Date(), "hh:mm")
                dateText.text = Qt.formatDate(new Date(), "dddd, d MMMM")
            }}
        }}
    }}

    Rectangle {{
        width: Math.min(360, root.width * 0.86)
        height: 290
        radius: 18
        color: "#aa101621"
        border.color: "#4483aaff"
        border.width: 1
        anchors.horizontalCenter: config.layout === "split" ? undefined : parent.horizontalCenter
        anchors.right: config.layout === "split" ? parent.right : undefined
        anchors.rightMargin: config.layout === "split" ? root.width * 0.08 : 0
        anchors.verticalCenter: config.layout === "zen" ? undefined : parent.verticalCenter
        anchors.verticalCenterOffset: config.layout === "glass" ? root.height * 0.06 : 0
        anchors.bottom: config.layout === "zen" ? parent.bottom : undefined
        anchors.bottomMargin: config.layout === "zen" ? root.height * 0.07 : 0

        ColumnLayout {{
            anchors.fill: parent
            anchors.margins: 26
            spacing: 12

            Text {{
                text: "AETHER × WALLPIN"
                color: config.accent || "#83aaff"
                font.pixelSize: 11
                font.letterSpacing: 2.2
                font.weight: Font.DemiBold
                Layout.alignment: Qt.AlignHCenter
            }}

            ComboBox {{
                id: userBox
                Layout.fillWidth: true
                model: userModel
                currentIndex: root.userIndex
                textRole: "name"
            }}

            TextField {{
                id: passField
                Layout.fillWidth: true
                echoMode: TextInput.Password
                placeholderText: "Contraseña"
                color: "#f2f5ff"
                focus: true
                onAccepted: sddm.login(userBox.currentText, passField.text, sessionBox.currentIndex)
            }}

            ComboBox {{
                id: sessionBox
                Layout.fillWidth: true
                model: sessionModel
                currentIndex: root.sessionIndex
                textRole: "name"
            }}

            Text {{
                id: errorMsg
                text: ""
                color: "#ff8c8c"
                font.pixelSize: 12
                visible: text !== ""
                Layout.alignment: Qt.AlignHCenter
            }}

            Button {{
                text: "Iniciar sesión"
                Layout.fillWidth: true
                onClicked: sddm.login(userBox.currentText, passField.text, sessionBox.currentIndex)
            }}
        }}
    }}

    Connections {{
        target: sddm
        function onLoginFailed() {{
            errorMsg.text = "Contraseña incorrecta"
            passField.text = ""
            passField.focus = true
        }}
    }}
}}
"##
    );

    fs::write(dir.join("metadata.desktop"), metadata).map_err(|e| e.to_string())?;
    fs::write(dir.join("theme.conf"), theme_conf).map_err(|e| e.to_string())?;
    fs::write(dir.join("Main.qml"), main_qml).map_err(|e| e.to_string())?;
    fs::write(dir.join("wallpin_title.txt"), &wp.title).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn install_via_pkexec(staged_dir: &Path) -> Result<String, String> {
    if !has_bin("pkexec") {
        return Err(format!(
            "No se encontró 'pkexec'. Instalá manualmente con:\n\
             sudo mkdir -p {SYSTEM_THEME_DIR} && sudo cp -r {}/* {SYSTEM_THEME_DIR}/ && \
             printf '[Theme]\\nCurrent={THEME_NAME}\\n' | sudo tee {SDDM_CONF_PATH}",
            staged_dir.display()
        ));
    }

    let script = format!(
        "mkdir -p '{SYSTEM_THEME_DIR}' /etc/sddm.conf.d && \
         rm -rf '{SYSTEM_THEME_DIR}'/* && \
         cp -r '{}'/* '{SYSTEM_THEME_DIR}/' && \
         printf '[Theme]\\nCurrent={THEME_NAME}\\n' > '{SDDM_CONF_PATH}'",
        staged_dir.display().to_string().replace('\'', "'\\''")
    );

    let out = Command::new("pkexec")
        .args(["sh", "-c", &script])
        .output()
        .map_err(|e| format!("No se pudo lanzar pkexec: {e}"))?;

    if out.status.success() {
        Ok(format!("Tema SDDM '{THEME_NAME}' instalado y activado en {SDDM_CONF_PATH}"))
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        Err(format!("Instalación cancelada o con error: {}", stderr.trim()))
    }
}

pub fn test_preview(staged_dir: &Path) -> Result<String, String> {
    let bin = if has_bin("sddm-greeter-qt6") {
        "sddm-greeter-qt6"
    } else if has_bin("sddm-greeter") {
        "sddm-greeter"
    } else {
        return Err("No se encontró sddm-greeter-qt6. Instalá sddm en Arch con: sudo pacman -S sddm qt6-multimedia".into());
    };

    Command::new(bin)
        .args(["--test-mode", "--theme", &staged_dir.to_string_lossy()])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Error al abrir vista previa SDDM: {e}"))?;

    Ok(format!("Vista previa iniciada con {bin}"))
}
