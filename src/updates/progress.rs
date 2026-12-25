//! Download feedback shared by the update offer and About settings.
use crate::services::updates::DownloadProgress;
use gpui_kit::{
    component::{Sizable, Size, progress::Progress},
    *,
};

pub(super) fn view(id: &'static str, progress: DownloadProgress) -> AnyElement {
    match progress {
        DownloadProgress::Transferring(percent) => div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(div().text_size(px(13.)).child(match percent {
                Some(percent) => format!("Downloading package… {percent}%"),
                None => "Downloading package…".into(),
            }))
            .child(
                Progress::new(id)
                    .with_size(Size::XSmall)
                    .value(f32::from(percent.unwrap_or_default()))
                    .loading(percent.is_none())
                    .accessibility_label("Package download progress"),
            )
            .into_any_element(),
        DownloadProgress::Verifying => div()
            .text_size(px(13.))
            .child("Verifying the downloaded package…")
            .into_any_element(),
    }
}
