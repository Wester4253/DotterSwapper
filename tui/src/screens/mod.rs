//! Screen definitions for the TUI

use dotterswapper_core::{Profile, ProfileSource};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    ProfileList,
    ProfileDetail(Uuid),
    ProfileCreate,
    ProfileEdit(Uuid),
    ImportProfile,
    ExportProfile(Uuid),
    Settings,
    Help,
    ApplyConfirm(Uuid),
    ApplyProgress,
    Logs(Uuid),
    BackupList,
    BackupDetail(Uuid),
}

impl Screen {
    pub fn title(&self) -> &'static str {
        match self {
            Screen::ProfileList => "DotterSwapper - Profiles",
            Screen::ProfileDetail(_) => "Profile Details",
            Screen::ProfileCreate => "Create Profile",
            Screen::ProfileEdit(_) => "Edit Profile",
            Screen::ImportProfile => "Import Profile",
            Screen::ExportProfile(_) => "Export Profile",
            Screen::Settings => "Settings",
            Screen::Help => "Help",
            Screen::ApplyConfirm(_) => "Confirm Apply",
            Screen::ApplyProgress => "Applying Profile",
            Screen::Logs(_) => "Apply Logs",
            Screen::BackupList => "Backups",
            Screen::BackupDetail(_) => "Backup Details",
        }
    }

    pub fn is_modal(&self) -> bool {
        matches!(
            self,
            Screen::ApplyConfirm(_) | Screen::ApplyProgress | Screen::Help
        )
    }
}

#[derive(Debug, Clone)]
pub struct ProfileListItem {
    pub profile: Profile,
    pub status: ProfileItemStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileItemStatus {
    Active,
    Inactive,
    Outdated,
}

impl ProfileListItem {
    pub fn from_profile(profile: Profile, active_id: Option<Uuid>) -> Self {
        let status = if Some(profile.id) == active_id {
            ProfileItemStatus::Active
        } else if profile.is_active {
            ProfileItemStatus::Outdated
        } else {
            ProfileItemStatus::Inactive
        };
        Self { profile, status }
    }

    pub fn source_display(&self) -> String {
        match &self.profile.source {
            ProfileSource::Local { path } => format!("📁 {}", path.display()),
            ProfileSource::Git { url, branch, .. } => {
                let branch_str = branch.as_deref().unwrap_or("main");
                format!("🌿 {}@{}", url, branch_str)
            }
            ProfileSource::Script { url, .. } => format!("📜 {}", url),
            ProfileSource::Archive { url, .. } => format!("📦 {}", url),
        }
    }

    pub fn short_source_display(&self) -> String {
        match &self.profile.source {
            ProfileSource::Local { path } => {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("local")
                    .to_string()
            }
            ProfileSource::Git { url, .. } => {
                url.split('/').last().unwrap_or("git").replace(".git", "")
            }
            ProfileSource::Script { url, .. } => {
                url.split('/').last().unwrap_or("script").to_string()
            }
            ProfileSource::Archive { url, .. } => {
                url.split('/').last().unwrap_or("archive").to_string()
            }
        }
    }
}