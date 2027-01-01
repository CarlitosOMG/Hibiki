//! Transport requests have one destination and one attempt.
use super::{Control, Source, Status, Watch, enabled_controls};
use hibiki::media::Command;
use windows::core::Result;

pub(super) fn dispatch(request: Command, catalog: &[Watch]) -> bool {
    let sources = catalog
        .iter()
        .map(|watch| (watch.state.instance, &watch.endpoint));
    request.dispatch(
        sources,
        |source| {
            let info = source.GetPlaybackInfo().ok()?;
            if info.PlaybackStatus().ok()? == Status::Closed {
                return None;
            }
            enabled_controls(&info.Controls().ok()?).ok()
        },
        |source, control| send(source, control).unwrap_or(false),
    )
}

fn send(source: &Source, control: Control) -> Result<bool> {
    let op = match control {
        Control::Play => source.TryPlayAsync(),
        Control::Pause => source.TryPauseAsync(),
        Control::PlayPauseToggle => source.TryTogglePlayPauseAsync(),
        Control::Stop => source.TryStopAsync(),
        Control::Next => source.TrySkipNextAsync(),
        Control::Previous => source.TrySkipPreviousAsync(),
        Control::Rewind => source.TryRewindAsync(),
        Control::FastForward => source.TryFastForwardAsync(),
        Control::ChannelUp => source.TryChangeChannelUpAsync(),
        Control::ChannelDown => source.TryChangeChannelDownAsync(),
        _ => return Ok(false),
    }?;
    op.join()
}
