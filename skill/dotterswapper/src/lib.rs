//! DotterSwapper Skill Library

pub mod discover;
pub mod analyze;
pub mod profile;
pub mod events;
pub mod config;
pub mod wizard;

pub use discover::{DotfilesDiscovery, DiscoveredConfig, ConfigType, DiscoveryConfig};
pub use analyze::{ConfigAnalyzer, AnalyzedConfig, AnalysisConfig, DetailedStructure, HookInfo, HookTrigger};
pub use profile::{ProfileCreator, CreateOptions, ProfileCreationConfig};
pub use events::{EventEmitter, EventConfig, SkillEvent};
pub use config::{SkillConfig, SyncConfig};
pub use wizard::{SetupWizard, WizardConfig, WizardResult, ApplyStats};