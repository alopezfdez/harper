use harper_core::linting::Lint;
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// Maximum number of distinct texts whose lint results are cached. A focused
/// app exposes at most a handful of text elements at a time, so a small bound
/// is plenty while keeping memory use predictable.
const MAX_CACHED_TEXTS: usize = 32;

/// Caches lint results per exact text so the highlighter only lints a text
/// element when its content actually changes.
///
/// Linting is deterministic for a given text and linter configuration, so a
/// cache hit is always valid until [`DebounceState::clear`] is called (which
/// callers must do whenever the linter, dictionary, or ignored lints change).
/// Without this cache the accessibility read loop re-linted every element on
/// every frame, saturating the main thread and starving click handling.
#[derive(Default)]
pub(crate) struct DebounceState {
    /// Lint results keyed by the text they were produced from, least recently
    /// used first so eviction can pop from the front.
    cached_lints: Vec<(String, BTreeMap<String, Vec<Lint>>)>,
    /// When each not-yet-linted text was first observed, for debouncing.
    first_observed: Vec<(String, Instant)>,
}

impl DebounceState {
    pub(crate) fn status(&mut self, text: &str, debounce_ms: u64) -> DebounceStatus {
        if let Some(index) = self
            .cached_lints
            .iter()
            .position(|(cached_text, _)| cached_text == text)
        {
            // Move the entry to the back so eviction drops the least recently
            // used text first.
            let entry = self.cached_lints.remove(index);
            let lints = entry.1.clone();
            self.cached_lints.push(entry);

            return DebounceStatus::Cached(lints);
        }

        if debounce_ms == 0 {
            return DebounceStatus::Ready;
        }

        let now = Instant::now();

        match self
            .first_observed
            .iter()
            .position(|(observed_text, _)| observed_text == text)
        {
            Some(index) => {
                let (_, first_observed_at) = self.first_observed[index];

                if now.duration_since(first_observed_at) >= Duration::from_millis(debounce_ms) {
                    self.first_observed.remove(index);
                    DebounceStatus::Ready
                } else {
                    DebounceStatus::Cached(BTreeMap::new())
                }
            }
            None => {
                self.first_observed.push((text.to_string(), now));

                if self.first_observed.len() > MAX_CACHED_TEXTS {
                    self.first_observed.remove(0);
                }

                DebounceStatus::Cached(BTreeMap::new())
            }
        }
    }

    pub(crate) fn store_lints(&mut self, text: &str, lints: &BTreeMap<String, Vec<Lint>>) {
        self.cached_lints
            .retain(|(cached_text, _)| cached_text != text);
        self.cached_lints.push((text.to_string(), lints.clone()));

        if self.cached_lints.len() > MAX_CACHED_TEXTS {
            self.cached_lints.remove(0);
        }
    }

    /// Drops all cached results. Must be called whenever anything that affects
    /// lint output changes: linter config, dialect, dictionary, ignored lints.
    pub(crate) fn clear(&mut self) {
        self.cached_lints.clear();
        self.first_observed.clear();
    }
}

pub(crate) enum DebounceStatus {
    Ready,
    Cached(BTreeMap<String, Vec<Lint>>),
}

#[cfg(test)]
mod tests {
    use super::{DebounceState, DebounceStatus, MAX_CACHED_TEXTS};
    use std::collections::BTreeMap;

    fn lints_with_marker(marker: &str) -> BTreeMap<String, Vec<harper_core::linting::Lint>> {
        BTreeMap::from([(marker.to_string(), Vec::new())])
    }

    #[test]
    fn identical_text_hits_cache_even_without_debounce() {
        let mut state = DebounceState::default();

        assert!(matches!(state.status("hello", 0), DebounceStatus::Ready));
        state.store_lints("hello", &lints_with_marker("first"));

        match state.status("hello", 0) {
            DebounceStatus::Cached(lints) => assert!(lints.contains_key("first")),
            DebounceStatus::Ready => panic!("expected cached lints for identical text"),
        }
    }

    #[test]
    fn distinct_texts_are_cached_independently() {
        let mut state = DebounceState::default();

        assert!(matches!(state.status("one", 0), DebounceStatus::Ready));
        state.store_lints("one", &lints_with_marker("one"));
        assert!(matches!(state.status("two", 0), DebounceStatus::Ready));
        state.store_lints("two", &lints_with_marker("two"));

        match state.status("one", 0) {
            DebounceStatus::Cached(lints) => assert!(lints.contains_key("one")),
            DebounceStatus::Ready => panic!("cache lost entry for `one`"),
        }
        match state.status("two", 0) {
            DebounceStatus::Cached(lints) => assert!(lints.contains_key("two")),
            DebounceStatus::Ready => panic!("cache lost entry for `two`"),
        }
    }

    #[test]
    fn cache_evicts_least_recently_used_beyond_capacity() {
        let mut state = DebounceState::default();

        for index in 0..=MAX_CACHED_TEXTS {
            let text = format!("text-{index}");
            state.store_lints(&text, &lints_with_marker(&text));
        }

        assert!(matches!(state.status("text-0", 0), DebounceStatus::Ready));
        assert!(matches!(
            state.status(&format!("text-{MAX_CACHED_TEXTS}"), 0),
            DebounceStatus::Cached(_)
        ));
    }

    #[test]
    fn new_text_waits_for_debounce_window() {
        let mut state = DebounceState::default();

        // A long debounce keeps brand-new text in the waiting state.
        assert!(matches!(
            state.status("draft", 60_000),
            DebounceStatus::Cached(_)
        ));
        assert!(matches!(
            state.status("draft", 60_000),
            DebounceStatus::Cached(_)
        ));

        // A zero debounce is ready immediately.
        assert!(matches!(state.status("other", 0), DebounceStatus::Ready));
    }

    #[test]
    fn clear_drops_cached_results() {
        let mut state = DebounceState::default();

        state.store_lints("hello", &lints_with_marker("first"));
        state.clear();

        assert!(matches!(state.status("hello", 0), DebounceStatus::Ready));
    }
}
