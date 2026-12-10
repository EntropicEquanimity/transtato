//! "Grab next…": grab the open page, follow its next-chapter link, repeat.

use async_trait::async_trait;
use serde::Serialize;

use super::GrabResult;
use super::garble::{self, GarbleVerdict};
use crate::engines::langs::Lang;

/// Fewer paragraphs than this means a login wall or paywall, not a chapter.
pub const MIN_PARAGRAPHS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum StopReason {
    NoNextUrl,
    Garbled,
    LoginWall,
    Error,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchProgress {
    pub done: u32,
    pub total: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped_reason: Option<StopReason>,
    /// Plain-language detail for a stop (garble reason, error text).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// True on the last event of a batch.
    pub finished: bool,
}

/// What the batch loop needs from the browser and the library. Faked in tests.
#[async_trait]
pub trait Grabber: Send {
    /// Extract the chapter on the page that is open now.
    async fn extract(&mut self) -> Result<GrabResult, String>;
    /// Save a good chapter to the novel.
    async fn save(&mut self, result: &GrabResult) -> Result<(), String>;
    /// Open `url`, wait until it has loaded (or the timeout passed), then wait the polite delay.
    async fn open(&mut self, url: &str) -> Result<(), String>;
    /// The user pressed Stop.
    fn stop_requested(&self) -> bool;
    fn progress(&mut self, progress: &BatchProgress);
}

pub async fn run_batch<G: Grabber>(g: &mut G, n: u32, lang: Lang) -> BatchProgress {
    let mut done = 0u32;
    let finish = |done: u32, reason: Option<StopReason>, message: Option<String>| BatchProgress {
        done,
        total: n,
        stopped_reason: reason,
        message,
        finished: true,
    };
    let last = loop {
        if g.stop_requested() {
            break finish(done, Some(StopReason::Stopped), None);
        }
        let result = match g.extract().await {
            Ok(r) => r,
            Err(e) => break finish(done, Some(StopReason::Error), Some(e)),
        };
        if result.paragraphs.len() < MIN_PARAGRAPHS {
            break finish(
                done,
                Some(StopReason::LoginWall),
                Some(
                    "This page has almost no text. You may need to sign in or unlock the chapter."
                        .into(),
                ),
            );
        }
        if let GarbleVerdict::Garbled { reason } = garble::check(&result.paragraphs, lang) {
            break finish(done, Some(StopReason::Garbled), Some(reason));
        }
        if let Err(e) = g.save(&result).await {
            break finish(done, Some(StopReason::Error), Some(e));
        }
        done += 1;
        if done >= n {
            break finish(done, None, None);
        }
        g.progress(&BatchProgress {
            done,
            total: n,
            stopped_reason: None,
            message: None,
            finished: false,
        });
        let next = match result.next_url.as_deref() {
            Some(u) if !u.is_empty() && u != result.url => u.to_string(),
            _ => break finish(done, Some(StopReason::NoNextUrl), None),
        };
        if g.stop_requested() {
            break finish(done, Some(StopReason::Stopped), None);
        }
        if let Err(e) = g.open(&next).await {
            break finish(done, Some(StopReason::Error), Some(e));
        }
    };
    g.progress(&last);
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct FakeGrabber {
        pages: VecDeque<Result<GrabResult, String>>,
        saved: Vec<String>,
        opened: Vec<String>,
        events: Vec<BatchProgress>,
        stop_after_saves: Option<usize>,
        fail_save: bool,
    }

    impl FakeGrabber {
        fn new(pages: Vec<Result<GrabResult, String>>) -> Self {
            Self {
                pages: pages.into(),
                saved: vec![],
                opened: vec![],
                events: vec![],
                stop_after_saves: None,
                fail_save: false,
            }
        }
    }

    #[async_trait]
    impl Grabber for FakeGrabber {
        async fn extract(&mut self) -> Result<GrabResult, String> {
            self.pages
                .pop_front()
                .unwrap_or_else(|| Err("no page".into()))
        }
        async fn save(&mut self, r: &GrabResult) -> Result<(), String> {
            if self.fail_save {
                return Err("disk full".into());
            }
            self.saved.push(r.url.clone());
            Ok(())
        }
        async fn open(&mut self, url: &str) -> Result<(), String> {
            self.opened.push(url.into());
            Ok(())
        }
        fn stop_requested(&self) -> bool {
            self.stop_after_saves.is_some_and(|n| self.saved.len() >= n)
        }
        fn progress(&mut self, p: &BatchProgress) {
            self.events.push(p.clone());
        }
    }

    // Invented text only.
    fn page(i: u32, next: bool) -> Result<GrabResult, String> {
        Ok(GrabResult {
            url: format!("https://example.test/book/1/{i}"),
            title: format!("第{i}章"),
            paragraphs: vec![
                "山门前落满了雪。".into(),
                "少年往上走。".into(),
                "老人没有回头。".into(),
            ],
            next_url: next.then(|| format!("https://example.test/book/1/{}", i + 1)),
        })
    }

    #[tokio::test]
    async fn batch_stops_on_n_reached() {
        let mut g = FakeGrabber::new((1..=5).map(|i| page(i, true)).collect());
        let p = run_batch(&mut g, 3, Lang::Zh).await;
        assert_eq!(p.done, 3);
        assert_eq!(p.stopped_reason, None);
        assert!(p.finished);
        assert_eq!(g.saved.len(), 3);
        assert_eq!(
            g.opened,
            vec![
                "https://example.test/book/1/2",
                "https://example.test/book/1/3"
            ]
        );
        assert_eq!(g.events.len(), 3);
    }

    #[tokio::test]
    async fn batch_stops_on_no_next_url() {
        let mut g = FakeGrabber::new(vec![page(1, true), page(2, false)]);
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!(p.done, 2);
        assert_eq!(p.stopped_reason, Some(StopReason::NoNextUrl));
    }

    #[tokio::test]
    async fn batch_stops_on_garbled() {
        let mut bad = page(2, true).unwrap();
        bad.paragraphs = vec![
            "\u{E001}\u{E002}\u{E003}".into(),
            "\u{E004}\u{E005}".into(),
            "雪".into(),
        ];
        let mut g = FakeGrabber::new(vec![page(1, true), Ok(bad), page(3, true)]);
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!(p.done, 1);
        assert_eq!(p.stopped_reason, Some(StopReason::Garbled));
        assert!(p.message.is_some());
        assert_eq!(g.saved.len(), 1, "the garbled page is not saved");
    }

    #[tokio::test]
    async fn batch_stops_on_login_wall() {
        let mut wall = page(2, true).unwrap();
        wall.paragraphs = vec!["请登录后阅读".into()];
        let mut g = FakeGrabber::new(vec![page(1, true), Ok(wall)]);
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!(p.done, 1);
        assert_eq!(p.stopped_reason, Some(StopReason::LoginWall));
    }

    #[tokio::test]
    async fn batch_stops_on_error() {
        let mut g = FakeGrabber::new(vec![page(1, true), Err("page didn't answer".into())]);
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!(p.done, 1);
        assert_eq!(p.stopped_reason, Some(StopReason::Error));
        assert_eq!(p.message.as_deref(), Some("page didn't answer"));

        let mut g = FakeGrabber::new(vec![page(1, true)]);
        g.fail_save = true;
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!((p.done, p.stopped_reason), (0, Some(StopReason::Error)));
    }

    #[tokio::test]
    async fn batch_stops_on_stop_request() {
        let mut g = FakeGrabber::new((1..=5).map(|i| page(i, true)).collect());
        g.stop_after_saves = Some(2);
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!(p.done, 2);
        assert_eq!(p.stopped_reason, Some(StopReason::Stopped));
    }

    #[tokio::test]
    async fn batch_stops_on_next_url_pointing_at_same_page() {
        let mut same = page(1, true).unwrap();
        same.next_url = Some(same.url.clone());
        let mut g = FakeGrabber::new(vec![Ok(same)]);
        let p = run_batch(&mut g, 5, Lang::Zh).await;
        assert_eq!((p.done, p.stopped_reason), (1, Some(StopReason::NoNextUrl)));
    }
}
