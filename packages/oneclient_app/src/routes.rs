use freya::prelude::*;
use freya::router::*;

use crate::i18n::t;
use crate::layout::AppShell;
use crate::layout::ClusterShell;
use crate::layout::OnboardingShell;
use crate::layout::RootLayout;
use crate::layout::SettingsShell;

use crate::view::{
    NotFound, Relocating, Startup,
    app::{
        Clusters, Home, Skins, Stats,
        browser::{Browser, BrowserPackage},
        cluster::{
            ClusterDataPacks, ClusterLogs, ClusterMods, ClusterOverview, ClusterScreenshots,
            ClusterSettings, ClusterShaders, ClusterTextures, ClusterWorlds, ProcessLogs,
        },
        settings::{
            SettingsAccounts, SettingsApis, SettingsAppearance, SettingsCompanion,
            SettingsDeveloper, SettingsHelp, SettingsJava, SettingsLanguage, SettingsLauncher,
            SettingsMinecraft, SettingsStorage, SettingsThemeEditor,
        },
    },
    onboarding::{
        OnboardingAccount, OnboardingBundles, OnboardingHardware, OnboardingLanguage,
        OnboardingLocation, OnboardingMigration, OnboardingPreferences, OnboardingSkin,
        OnboardingSummary, OnboardingTerms, OnboardingWelcome,
    },
};

#[derive(Routable, Debug, Clone, PartialEq)]
#[rustfmt::skip]
pub enum Route {
    #[layout(RootLayout)]
        #[route("/")]
        Startup {},
        #[route("/moving")]
        Relocating {},

        #[layout(OnboardingShell)]
            #[route("/onboarding")]
            OnboardingWelcome {},
            #[route("/onboarding/location")]
            OnboardingLocation {},
            #[route("/onboarding/terms")]
            OnboardingTerms {},
            #[route("/onboarding/migration")]
            OnboardingMigration {},
            #[route("/onboarding/language")]
            OnboardingLanguage {},
            #[route("/onboarding/skin")]
            OnboardingSkin {},
            #[route("/onboarding/hardware")]
            OnboardingHardware {},
            #[route("/onboarding/account")]
            OnboardingAccount {},
            #[route("/onboarding/preferences")]
            OnboardingPreferences {},
            #[route("/onboarding/bundles")]
            OnboardingBundles {},
            #[route("/onboarding/summary")]
            OnboardingSummary {},
        #[end_layout]
        
        #[layout(AppShell)]
            #[route("/app")]
            Home {},
            #[route("/app/clusters")]
            Clusters {},

            #[layout(ClusterShell)]
                #[route("/app/clusters/:cluster_id")]
                ClusterOverview { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/logs")]
                ClusterLogs { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/process")]
                ProcessLogs { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/screenshots")]
                ClusterScreenshots { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/mods")]
                ClusterMods { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/shaders")]
                ClusterShaders { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/textures")]
                ClusterTextures { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/worlds")]
                ClusterWorlds { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/datapacks")]
                ClusterDataPacks { cluster_id: i64 },
                #[route("/app/clusters/:cluster_id/settings")]
                ClusterSettings { cluster_id: i64 },
            #[end_layout]

            #[route("/app/browser/:cluster_id/:package_type?:pick_cluster")]
            Browser { cluster_id: i64, package_type: String, pick_cluster: bool },
            #[route("/app/browser/:cluster_id/:package_type/package/:package_id?:add_to_cluster")]
            BrowserPackage {
                cluster_id: i64,
                package_type: String,
                package_id: String,
                add_to_cluster: bool,
            },
            #[route("/app/skins")]
            Skins {},
            #[route("/app/stats")]
            Stats {},

            #[layout(SettingsShell)]
                #[route("/app/settings/appearance")]
                SettingsAppearance {},
                #[route("/app/settings/appearance/theme")]
                SettingsThemeEditor {},
                #[route("/app/settings/minecraft")]
                SettingsMinecraft {},
                #[route("/app/settings/companion")]
                SettingsCompanion {},
                #[route("/app/settings/accounts")]
                SettingsAccounts {},
                #[route("/app/settings/launcher")]
                SettingsLauncher {},
                #[route("/app/settings/java")]
                SettingsJava {},
                #[route("/app/settings/storage")]
                SettingsStorage {},
                #[route("/app/settings/apis")]
                SettingsApis {},
                #[route("/app/settings/language")]
                SettingsLanguage {},
                #[route("/app/settings/developer")]
                SettingsDeveloper {},
                #[route("/app/settings/help")]
                SettingsHelp {},
                // #[route("/app/settings/feedback")]
                // SettingsFeedback {},
            #[end_layout]
        #[end_layout]

        #[route("/:..path")]
        NotFound { path: Vec<String> },
}

impl Route {
    pub fn title(&self) -> String {
        let title = match self {
            Route::Startup { .. } => t("oneclient.routes.startup"),
            Route::Relocating { .. } => t("oneclient.routes.relocating"),
            Route::OnboardingWelcome { .. } => t("oneclient.routes.onboarding_welcome"),
            Route::OnboardingLocation { .. } => t("oneclient.routes.onboarding_location"),
            Route::OnboardingTerms { .. } => t("oneclient.routes.onboarding_terms"),
            Route::OnboardingMigration { .. } => t("oneclient.routes.onboarding_migration"),
            Route::OnboardingLanguage { .. } => t("oneclient.routes.onboarding_language"),
            Route::OnboardingSkin { .. } => t("oneclient.routes.onboarding_skin"),
            Route::OnboardingHardware { .. } => t("oneclient.routes.onboarding_hardware"),
            Route::OnboardingAccount { .. } => t("oneclient.routes.onboarding_account"),
            Route::OnboardingPreferences { .. } => t("oneclient.routes.onboarding_preferences"),
            Route::OnboardingBundles { .. } => t("oneclient.routes.onboarding_bundles"),
            Route::OnboardingSummary { .. } => t("oneclient.routes.onboarding_summary"),
            Route::Home { .. } => t("oneclient.routes.home"),
            Route::Clusters { .. } => t("oneclient.routes.clusters"),
            Route::ClusterOverview { .. } => t("oneclient.routes.cluster_overview"),
            Route::ClusterLogs { .. } => t("oneclient.routes.cluster_logs"),
            Route::ProcessLogs { .. } => t("oneclient.routes.process_logs"),
            Route::ClusterScreenshots { .. } => t("oneclient.routes.cluster_screenshots"),
            Route::ClusterMods { .. } => t("oneclient.routes.cluster_mods"),
            Route::ClusterShaders { .. } => t("oneclient.routes.cluster_shaders"),
            Route::ClusterTextures { .. } => t("oneclient.routes.cluster_textures"),
            Route::ClusterWorlds { .. } => t("oneclient.routes.cluster_worlds"),
            Route::ClusterDataPacks { .. } => t("oneclient.routes.cluster_data_packs"),
            Route::ClusterSettings { .. } => t("oneclient.routes.cluster_settings"),
            Route::Browser { .. } => t("oneclient.routes.browser"),
            Route::BrowserPackage { .. } => t("oneclient.routes.browser_package"),
            Route::Skins { .. } => t("oneclient.routes.skins"),
            Route::Stats { .. } => t("oneclient.routes.stats"),
            Route::SettingsAppearance { .. } => t("oneclient.routes.settings_appearance"),
            Route::SettingsThemeEditor { .. } => t("oneclient.routes.settings_theme_editor"),
            Route::SettingsMinecraft { .. } => t("oneclient.routes.settings_minecraft"),
            Route::SettingsCompanion { .. } => t("oneclient.routes.settings_companion"),
            Route::SettingsAccounts { .. } => t("oneclient.routes.settings_accounts"),
            Route::SettingsLauncher { .. } => t("oneclient.routes.settings_launcher"),
            Route::SettingsJava { .. } => t("oneclient.routes.settings_java"),
            Route::SettingsStorage { .. } => t("oneclient.routes.settings_storage"),
            Route::SettingsApis { .. } => t("oneclient.routes.settings_apis"),
            Route::SettingsLanguage { .. } => t("oneclient.routes.settings_language"),
            Route::SettingsDeveloper { .. } => t("oneclient.routes.settings_developer"),
            Route::SettingsHelp { .. } => t("oneclient.routes.settings_help"),
            // Route::SettingsFeedback { .. } => "Feedback".to_string(),
            Route::NotFound { .. } => t("oneclient.routes.not_found"),
        };
        title.to_string()
    }
}

pub fn router() -> impl IntoElement {
    Router::<Route>::new(|| RouterConfig::default().with_initial_path(Route::Startup {}))
}
