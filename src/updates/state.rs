//! One update check loop per application, with a non-modal download offer.
use crate::services::updates::{self, DownloadProgress, Release};
use gpui_kit::*;
use std::{path::PathBuf, time::Duration};

#[derive(Default)]
pub(super) struct State {
    pub(super) release: Option<Release>,
    pub(super) package: Option<PathBuf>,
    pub(super) busy: bool,
    pub(super) download_progress: Option<DownloadProgress>,
    pub(super) installing: bool,
    pub(super) installed: bool,
    pub(super) error: Option<String>,
    pub(super) checking: bool,
    pub(super) status: Option<String>,
    pub(super) show_offer: bool,
    dismissed: Option<String>,
}
impl Global for State {}

pub(crate) fn start(cx: &mut App) {
    cx.set_global(State::default());
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        loop {
            cx.update(|cx| check_now(false, cx));
            executor.timer(Duration::from_secs(6 * 60 * 60)).await;
        }
    })
    .detach();
}

impl State {
    fn checked(&mut self, result: Result<updates::Check, String>, manual: bool) {
        self.checking = false;
        self.error = None;
        match result {
            Ok(updates::Check::Unsupported) => {
                self.status = Some("In-app installation is available for pacman-installed copies of Veyra. Update this portable or development copy from GitHub Releases.".into());
                self.release = None;
                self.package = None;
                self.show_offer = false;
            }
            Ok(updates::Check::Current) => {
                self.status = Some(if self.installed {
                    "Update installed successfully. Restart Veyra to use the new version.".into()
                } else {
                    "You're up to date. No newer stable Arch package is available.".into()
                });
                self.release = None;
                self.package = None;
                self.show_offer = false;
            }
            Ok(updates::Check::Available(release)) => {
                self.status = Some(format!("Veyra {} is available.", release.version));
                if self.release.as_ref().map(|old| &old.version) != Some(&release.version) {
                    self.package = None;
                    self.installed = false;
                }
                self.show_offer = !manual && self.dismissed.as_ref() != Some(&release.version);
                self.release = Some(release);
            }
            Err(error) => {
                self.status = Some("Could not check for updates. Try again.".into());
                self.error = Some(error);
            }
        }
    }
}

pub(super) fn check_now(manual: bool, cx: &mut App) {
    let state = cx.default_global::<State>();
    if state.checking || state.busy {
        return;
    }
    state.checking = true;
    state.error = None;
    cx.refresh_windows();
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        let result = executor.spawn(async { updates::check() }).await;
        cx.update(|cx| {
            cx.global_mut::<State>().checked(result, manual);
            cx.refresh_windows();
        });
    })
    .detach();
}

pub(super) fn download(cx: &mut App) {
    let state = cx.global_mut::<State>();
    if state.busy || state.checking {
        return;
    }
    let Some(release) = state.release.clone() else {
        return;
    };
    state.busy = true;
    state.download_progress = Some(DownloadProgress::Transferring(release.package_size.map(|_| 0)));
    state.error = None;
    cx.refresh_windows();
    let executor = cx.background_executor().clone();
    let (send, receive) = async_channel::unbounded();
    cx.spawn(async move |cx| {
        let download = executor.spawn(async move {
            updates::download(&release, |progress| {
                let _ = send.try_send(progress);
            })
        });
        while let Ok(mut progress) = receive.recv().await {
            while let Ok(next) = receive.try_recv() {
                progress = next;
            }
            cx.update(|cx| {
                cx.global_mut::<State>().download_progress = Some(progress);
                cx.refresh_windows();
            });
        }
        let result = download.await;
        cx.update(|cx| {
            let state = cx.global_mut::<State>();
            state.busy = false;
            state.download_progress = None;
            match result {
                Ok(path) => state.package = Some(path),
                Err(error) => state.error = Some(error),
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

pub(super) fn install(cx: &mut App) {
    let state = cx.global_mut::<State>();
    if state.busy || state.checking {
        return;
    }
    let Some(package) = state.package.clone() else {
        return;
    };
    state.busy = true;
    state.installing = true;
    state.error = None;
    state.status =
        Some("Authorize the update in the administrator-password popup. Installing…".into());
    cx.refresh_windows();
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        let result = executor
            .spawn(async move { updates::install(&package) })
            .await;
        cx.update(|cx| {
            cx.global_mut::<State>().installation_finished(result);
            cx.refresh_windows();
        });
    })
    .detach();
}

impl State {
    fn installation_finished(&mut self, result: Result<updates::InstallResult, String>) {
        self.busy = false;
        self.installing = false;
        self.error = None;
        match result {
            Ok(updates::InstallResult::Installed) => {
                self.installed = true;
                self.package = None;
                self.status = Some(
                    "Update installed successfully. Restart Veyra to use the new version.".into(),
                );
            }
            Ok(updates::InstallResult::Cancelled) => {
                self.status = Some("Installation cancelled. You can try again.".into());
                self.error = Some(
                    "Administrator authentication was cancelled. No update was installed.".into(),
                );
            }
            Err(error) => {
                self.status = Some("Installation failed. You can try again.".into());
                self.error = Some(error);
            }
        }
    }
}

pub(super) fn dismiss(cx: &mut App) {
    let state = cx.global_mut::<State>();
    if state.busy {
        return;
    }
    state.dismissed = state
        .release
        .as_ref()
        .map(|release| release.version.clone());
    state.show_offer = false;
    state.error = None;
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::State;
    use crate::services::updates::{self, Release};
    use std::path::PathBuf;
    #[test]
    fn settings_keeps_dismissed_download_and_manual_check_does_not_reopen_popup() {
        let release = Release {
            version: "0.1.12".into(),
            package: "veyra.pkg.tar.zst".into(),
            package_size: Some(1024),
        };
        let mut state = State::default();
        state.checked(Ok(updates::Check::Available(release.clone())), false);
        assert!(state.show_offer);
        state.dismissed = Some(release.version.clone());
        state.package = Some("/cached/package".into());
        state.checked(Ok(updates::Check::Available(release)), true);
        assert!(!state.show_offer);
        assert_eq!(state.package, Some(PathBuf::from("/cached/package")));
        assert!(state.release.is_some());
        state.checked(Err("offline".into()), true);
        assert!(state.error.is_some());
        assert!(!state.status.unwrap().contains("up to date"));
    }

    #[test]
    fn successful_retry_clears_error_and_unsupported_copy_is_not_reported_up_to_date() {
        let mut state = State::default();
        state.checked(Err("offline".into()), true);
        state.checked(Ok(updates::Check::Current), true);
        assert!(state.error.is_none());
        assert!(state.status.as_ref().unwrap().contains("up to date"));
        state.checked(Ok(updates::Check::Unsupported), true);
        assert!(state.status.as_ref().unwrap().contains("pacman-installed"));
        assert!(!state.status.as_ref().unwrap().contains("up to date"));
        assert!(state.release.is_none());
        assert!(!state.show_offer);
    }

    #[test]
    fn cancelled_install_keeps_download_for_retry_and_success_requires_restart() {
        let path = PathBuf::from("/cached/package");
        let mut state = State {
            package: Some(path.clone()),
            busy: true,
            installing: true,
            ..Default::default()
        };
        state.installation_finished(Ok(updates::InstallResult::Cancelled));
        assert!(!state.busy);
        assert!(!state.installed);
        assert_eq!(state.package, Some(path));
        state.installation_finished(Err("database locked".into()));
        assert!(!state.installed);
        assert_eq!(state.error.as_deref(), Some("database locked"));
        state.installation_finished(Ok(updates::InstallResult::Installed));
        assert!(state.installed);
        assert!(state.package.is_none());
        assert!(state.error.is_none());
        state.checked(Ok(updates::Check::Current), true);
        assert!(state.status.unwrap().contains("Restart Veyra"));
    }
}
