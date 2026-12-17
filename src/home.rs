//! The personalized Home filter: light keyword matching over the real
//! YouTube recommendations tubetui already fetches (no model, no network).
//!
//! The rules live in `[home]` in `config.toml` and are editable from the
//! Settings screen. `f` switches between the filtered home and the original
//! feed without asking YouTube again.

use crate::config::HomeConfig;
use crate::domain::Video;

/// Whether a video counts as a Short: YouTube says so, its address is
/// `/shorts/`, its title carries `#shorts`, or it lasts 60 seconds or less.
pub fn is_short(video: &Video) -> bool {
    if video.short {
        return true;
    }
    if video.duration.is_some_and(|seconds| seconds > 0 && seconds <= 60) {
        return true;
    }
    if video.title.to_lowercase().contains("#shorts") {
        return true;
    }
    let id = video.id.to_lowercase();
    if id.contains("/shorts/") {
        return true;
    }
    if video.channel_url.as_deref().is_some_and(|url| url.to_lowercase().contains("/shorts/")) {
        return true;
    }
    video.url().to_lowercase().contains("/shorts/")
}

fn terms(list: &[String]) -> impl Iterator<Item = String> + '_ {
    list.iter().map(|term| term.trim().to_lowercase()).filter(|term| !term.is_empty())
}

fn matches_any(text: &[&str], term: &str) -> bool {
    text.iter().any(|field| field.contains(term))
}

/// Whether `video` passes the filtered Home rules. With `filtered = false`
/// every video passes: that is the original YouTube feed.
pub fn matches(video: &Video, config: &HomeConfig) -> bool {
    if !config.filtered {
        return true;
    }
    if config.hide_shorts && is_short(video) {
        return false;
    }
    let title = video.title.to_lowercase();
    let channel = video.channel.to_lowercase();
    let channel_id = video.channel_id.as_deref().unwrap_or_default().to_lowercase();
    let fields = [title.as_str(), channel.as_str(), channel_id.as_str()];

    if terms(&config.exclude).any(|term| matches_any(&fields, &term)) {
        return false;
    }
    if terms(&config.exclude_channels).any(|term| matches_any(&[channel.as_str(), channel_id.as_str()], &term)) {
        return false;
    }
    let include: Vec<String> = terms(&config.include).collect();
    if include.is_empty() {
        return true;
    }
    include.iter().any(|term| matches_any(&fields, term))
}

/// The videos that pass the filtered Home rules, in their original order.
pub fn filter(videos: &[Video], config: &HomeConfig) -> Vec<Video> {
    videos.iter().filter(|video| matches(video, config)).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Live, video};

    fn with_title(mut video: Video, title: &str) -> Video {
        video.title = title.into();
        video
    }

    #[test]
    fn inclusion_keeps_only_interests_when_set() {
        let config = HomeConfig {
            include: vec!["rust".into(), "Jazz".into()],
            ..Default::default()
        };
        let videos = vec![
            with_title(video("a"), "Rust en 10 minutos"),
            with_title(video("b"), "Smooth jazz night"),
            with_title(video("c"), "Cocina rápida"),
        ];
        assert_eq!(filter(&videos, &config), vec![videos[0].clone(), videos[1].clone()]);
    }

    #[test]
    fn empty_include_list_keeps_everything() {
        let config = HomeConfig { hide_shorts: false, ..Default::default() };
        let videos = vec![video("a"), video("b")];
        assert_eq!(filter(&videos, &config), videos);
    }

    #[test]
    fn exclusion_removes_words_and_channels() {
        let config = HomeConfig {
            exclude: vec!["clickbait".into(), "spoiler".into()],
            exclude_channels: vec!["Canal Ruidoso".into(), "UCmalo".into()],
            ..Default::default()
        };
        let mut bad_channel = video("b");
        bad_channel.channel = "Canal Ruidoso".into();
        let mut bad_id = video("c");
        bad_id.channel_id = Some("UCmalo".into());
        let videos = vec![
            with_title(video("a"), "Buen video de programación"),
            with_title(video("b"), "Algo interesante"),
            bad_id,
            with_title(video("d"), "Esto es CLICKBAIT"),
            with_title(video("e"), "Un spoiler enorme"),
        ];
        let kept = filter(&videos, &config);
        assert_eq!(kept.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    }

    #[test]
    fn shorts_are_detected_by_duration_url_or_hashtag() {
        let mut flagged = video("flag");
        flagged.short = true;
        let mut by_duration = video("dur");
        by_duration.duration = Some(60);
        let mut long = video("long");
        long.duration = Some(61);
        let by_hashtag = with_title(video("tag"), "Mi video divertido #Shorts");
        let mut by_url = video("url");
        by_url.id = "https://www.youtube.com/shorts/abc123".into();
        let mut by_channel_url = video("churl");
        by_channel_url.channel_url = Some("https://www.youtube.com/shorts/xyz".into());
        let mut live = video("live");
        live.duration = None;
        live.live = Live::Now;

        for short in [&flagged, &by_duration, &by_hashtag, &by_url, &by_channel_url] {
            assert!(is_short(short), "{}", short.id);
        }
        assert!(!is_short(&long));
        assert!(!is_short(&live));

        let config = HomeConfig { hide_shorts: true, ..Default::default() };
        let videos = vec![flagged, by_duration, long.clone(), by_hashtag, by_url, by_channel_url, live.clone()];
        let kept = filter(&videos, &config);
        assert_eq!(kept.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(), ["long", "live"]);
    }

    #[test]
    fn unfiltered_mode_keeps_everything_even_shorts_and_exclusions() {
        let config = HomeConfig {
            include: vec!["rust".into()],
            exclude: vec!["rust".into()],
            hide_shorts: true,
            filtered: false,
            ..Default::default()
        };
        let mut short = video("s");
        short.short = true;
        let videos = vec![with_title(video("a"), "cualquier cosa"), short];
        assert_eq!(filter(&videos, &config), videos);
    }
}
