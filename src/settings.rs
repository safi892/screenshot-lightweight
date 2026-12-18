use std::{fs, path::PathBuf};

use directories::{ProjectDirs, UserDirs};
use eframe::egui;
use serde::{Deserialize, Serialize};

use crate::hotkeys::parse_ctrl_shift_hotkey;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub save_directory: PathBuf,
    pub default_format: ScreenshotFormat,
    pub annotation_color: [u8; 4],
    pub stroke_width: f32,
    pub area_hotkey: String,
    pub full_screen_hotkey: String,
}

impl Default for Settings {
    fn default() -> Self {
        let save_directory = UserDirs::new()
            .and_then(|dirs| dirs.picture_dir().map(PathBuf::from))
            .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

        Self {
            save_directory,
            default_format: ScreenshotFormat::Png,
            annotation_color: [235, 55, 55, 255],
            stroke_width: 4.0,
            area_hotkey: "Ctrl+Shift+X".to_owned(),
            full_screen_hotkey: "Ctrl+Shift+F".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ScreenshotFormat {
    #[default]
    Png,
    Jpeg,
}

impl ScreenshotFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        let Some(path) = config_path() else {
            return Self::default();
        };

        match fs::read_to_string(path) {
            Ok(contents) => toml::from_str(&contents).unwrap_or_else(|error| {
                eprintln!("Could not read Snapr settings; using defaults: {error}");
                Self::default()
            }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(error) => {
                eprintln!("Could not load Snapr settings; using defaults: {error}");
                Self::default()
            }
        }
    }

    pub fn save(&self) -> Result<(), String> {
        let path = config_path().ok_or_else(|| "Could not find the config directory".to_owned())?;
        let parent = path
            .parent()
            .ok_or_else(|| "The settings path has no parent directory".to_owned())?;
        fs::create_dir_all(parent)
            .map_err(|error| format!("Could not create config folder: {error}"))?;
        fs::create_dir_all(&self.save_directory)
            .map_err(|error| format!("Could not create save folder: {error}"))?;
        let contents = toml::to_string_pretty(self)
            .map_err(|error| format!("Could not encode settings: {error}"))?;
        fs::write(path, contents).map_err(|error| format!("Could not save settings: {error}"))
    }
}

fn config_path() -> Option<PathBuf> {
    ProjectDirs::from("org", "snapr", "Snapr").map(|dirs| dirs.config_dir().join("settings.toml"))
}

pub fn run_settings_window() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([540.0, 500.0])
            .with_min_inner_size([500.0, 420.0])
            .with_title("Snapr Settings"),
        ..Default::default()
    };

    eframe::run_native(
        "Snapr Settings",
        options,
        Box::new(|_| Ok(Box::new(SettingsEditor::default()))),
    )
}

struct SettingsEditor {
    settings: Settings,
    save_directory_text: String,
    feedback: Option<(bool, String)>,
}

impl Default for SettingsEditor {
    fn default() -> Self {
        let settings = Settings::load();
        let save_directory_text = settings.save_directory.display().to_string();
        Self {
            settings,
            save_directory_text,
            feedback: None,
        }
    }
}

impl eframe::App for SettingsEditor {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.heading("Snapr Settings");
        ui.label("Defaults used by new captures and annotations.");
        ui.add_space(12.0);
        ui.separator();

        ui.label("Save folder");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.save_directory_text)
                    .desired_width(ui.available_width() - 94.0),
            );
            if ui.button("Browse…").clicked()
                && let Some(path) = rfd::FileDialog::new().pick_folder()
            {
                self.save_directory_text = path.display().to_string();
            }
        });

        ui.add_space(8.0);
        egui::ComboBox::from_label("Default image format")
            .selected_text(self.settings.default_format.label())
            .show_ui(ui, |ui| {
                ui.selectable_value(
                    &mut self.settings.default_format,
                    ScreenshotFormat::Png,
                    "PNG",
                );
                ui.selectable_value(
                    &mut self.settings.default_format,
                    ScreenshotFormat::Jpeg,
                    "JPEG",
                );
            });

        ui.add_space(8.0);
        ui.label("Default annotation color");
        ui.horizontal(|ui| {
            for color in [
                [235, 55, 55, 255],
                [40, 120, 245, 255],
                [35, 160, 95, 255],
                [245, 190, 35, 255],
                [255, 255, 255, 255],
                [20, 20, 20, 255],
            ] {
                let color32 =
                    egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
                let selected = self.settings.annotation_color == color;
                let response = ui.add(
                    egui::Button::new(" ")
                        .fill(color32)
                        .min_size(egui::vec2(28.0, 24.0))
                        .stroke(if selected {
                            egui::Stroke::new(2.0, ui.visuals().strong_text_color())
                        } else {
                            egui::Stroke::NONE
                        }),
                );
                if response.clicked() {
                    self.settings.annotation_color = color;
                }
            }
        });

        ui.add(
            egui::Slider::new(&mut self.settings.stroke_width, 1.0..=16.0)
                .text("Stroke width")
                .suffix(" px"),
        );

        ui.add_space(8.0);
        ui.label("Global shortcuts (Ctrl+Shift plus one letter or digit)");
        ui.horizontal(|ui| {
            ui.label("Area");
            ui.text_edit_singleline(&mut self.settings.area_hotkey);
        });
        ui.horizontal(|ui| {
            ui.label("Full screen");
            ui.text_edit_singleline(&mut self.settings.full_screen_hotkey);
        });
        ui.label("Restart Snapr after changing shortcuts to apply them.");

        ui.add_space(12.0);
        ui.horizontal(|ui| {
            if ui.button("Save settings").clicked() {
                self.save_settings();
            }
            if let Some((success, message)) = &self.feedback {
                ui.colored_label(
                    if *success {
                        egui::Color32::from_rgb(35, 150, 80)
                    } else {
                        ui.visuals().error_fg_color
                    },
                    message,
                );
            }
        });
    }
}

impl SettingsEditor {
    fn save_settings(&mut self) {
        let Some(area_hotkey) = parse_ctrl_shift_hotkey(&self.settings.area_hotkey) else {
            self.feedback = Some((false, "Area shortcut must look like Ctrl+Shift+X".into()));
            return;
        };
        let Some(full_screen_hotkey) = parse_ctrl_shift_hotkey(&self.settings.full_screen_hotkey)
        else {
            self.feedback = Some((
                false,
                "Full-screen shortcut must look like Ctrl+Shift+F".into(),
            ));
            return;
        };
        if area_hotkey.id() == full_screen_hotkey.id() {
            self.feedback = Some((false, "Choose different shortcuts for each action".into()));
            return;
        }

        self.settings.save_directory = PathBuf::from(self.save_directory_text.trim());
        if self.settings.save_directory.as_os_str().is_empty() {
            self.feedback = Some((false, "Choose a save folder".into()));
            return;
        }

        self.feedback = Some(match self.settings.save() {
            Ok(()) => (true, "Settings saved".into()),
            Err(error) => (false, error),
        });
    }
}
