//! Make a playlist: songs for a style (one of Explore's Moods & genres categories) or for
//! words the listener typed, mixed from several of YouTube Music's own lists and searches.
//! Nothing here touches the account: the songs come back for a preview, and saving them
//! is the ordinary Create playlist.

use std::collections::HashSet;

use futures_util::future::join_all;

use crate::model::{ShelfKind, Target, Track};
use crate::ytm::{self, Filter};
use crate::ytmapi::Api;

/// What the playlist is made from.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// A Moods & genres category, by its browse params.
    Mood(String),
    /// The listener's own words, searched.
    Words(String),
    /// Songs picked by the listener: the playlist opens with them, then their radios.
    Songs(Vec<Track>),
}

/// Songs one playlist can be based on at most.
pub const MAX_SEEDS: usize = 5;

/// Sizes offered.
pub const SIZES: [usize; 3] = [25, 50, 100];

/// Lists drawn from at most: enough for variety, few enough to answer in a few seconds.
const MAX_LISTS: usize = 8;
/// Songs read from each list.
const PER_LIST: usize = 80;

/// `size` songs for `source`, in an order `seed` decides (another seed, another mix).
pub async fn make(api: &Api, source: &Source, size: usize, me: bool, seed: u64) -> anyhow::Result<Vec<Track>> {
    let mut lists: Vec<Vec<Track>> = Vec::new();
    let mut playlist_ids: Vec<String> = Vec::new();
    let mut seeds: &[Track] = &[];
    match source {
        Source::Songs(picked) => {
            seeds = picked;
            let radios = join_all(picked.iter().map(|t| ytm::radio(api, &t.id, None, me, size.min(100)))).await;
            for r in radios {
                match r {
                    Ok(r) => lists.push(r),
                    Err(e) => log::warn!("make playlist: a song's radio didn't load: {e:#}"),
                }
            }
        }
        Source::Mood(params) => {
            let page = ytm::mood(api, params, me).await?;
            for shelf in page.shelves {
                match shelf.kind {
                    ShelfKind::Cards(cards) => playlist_ids.extend(cards.into_iter().filter_map(|c| match c.target {
                        Target::Playlist(id) => Some(id),
                        _ => None,
                    })),
                    ShelfKind::Songs { tracks, .. } => lists.push(tracks),
                }
            }
        }
        Source::Words(words) => {
            // Signed out: a playlist made from words shouldn't fill the account's search history.
            let first = ytm::search_songs_page(api, words, false).await?;
            let mut songs = first.tracks;
            let mut token = first.continuation;
            while songs.len() < size * 2
                && let Some(t) = token.take()
                && let Ok(page) = ytm::search_more(api, &t, false).await
            {
                songs.extend(page.tracks);
                token = page.continuation;
            }
            lists.push(songs);
            if let Ok(cards) = ytm::search_cards(api, words, Filter::Playlists, false).await {
                playlist_ids.extend(cards.into_iter().filter_map(|c| match c.target {
                    Target::Playlist(id) => Some(id),
                    _ => None,
                }));
            }
        }
    }
    let mut seen = HashSet::new();
    playlist_ids.retain(|id| seen.insert(id.clone()));
    playlist_ids.truncate(MAX_LISTS);
    let fetched = join_all(playlist_ids.iter().map(|id| ytm::playlist(api, id, me, Some(PER_LIST)))).await;
    for c in fetched {
        match c {
            Ok(c) => lists.push(c.tracks),
            Err(e) => log::warn!("make playlist: a list didn't load: {e:#}"),
        }
    }
    let songs = mix_after(seeds, lists, size, seed);
    anyhow::ensure!(songs.len() > seeds.len(), "no songs found");
    Ok(songs)
}

/// Up to `size` songs taken in turn from each list (each list shuffled first, so a new
/// seed picks other songs), no song twice, then shuffled together.
#[cfg(test)]
pub fn mix(lists: Vec<Vec<Track>>, size: usize, seed: u64) -> Vec<Track> {
    mix_after(&[], lists, size, seed)
}

/// [`mix`] after `first`: they open the playlist in their order, and none of them comes
/// again among the rest.
pub fn mix_after(first: &[Track], mut lists: Vec<Vec<Track>>, size: usize, seed: u64) -> Vec<Track> {
    let mut rng = Rng(seed | 1);
    for l in &mut lists {
        l.retain(|t| !t.id.is_empty() && !t.title.is_empty());
        rng.shuffle(l);
    }
    let mut ids: HashSet<String> = first.iter().map(|t| t.id.clone()).collect();
    let mut names: HashSet<String> = first.iter().map(name_key).collect();
    let size = size.saturating_sub(first.len());
    let mut out = Vec::new();
    let mut iters: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    'outer: while out.len() < size {
        let mut any = false;
        for it in &mut iters {
            let Some(t) = it.next() else { continue };
            any = true;
            // The same song as another upload (a video, a re-release) counts as the same.
            if ids.insert(t.id.clone()) && names.insert(name_key(&t)) {
                out.push(t);
                if out.len() == size {
                    break 'outer;
                }
            }
        }
        if !any {
            break;
        }
    }
    rng.shuffle(&mut out);
    first.iter().cloned().chain(out).collect()
}

/// A song's title and first artist, lowercased, with what's in brackets dropped
/// ("Song (Official Video)" is "song").
fn name_key(t: &Track) -> String {
    let mut title = String::new();
    let mut depth = 0u32;
    for c in t.title.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => title.extend(c.to_lowercase()),
            _ => {}
        }
    }
    let artist = t.artists.first().map(|a| a.name.to_lowercase()).unwrap_or_default();
    format!("{}\u{1f}{}", title.split_whitespace().collect::<Vec<_>>().join(" "), artist.trim())
}

/// A small seeded generator (xorshift64): the mix needs to differ each time, not to be
/// unpredictable.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.next() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }
}

/// A fresh seed for each mix.
pub fn new_seed() -> u64 {
    getrandom::u64().unwrap_or_else(|_| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Link;

    fn song(id: &str, title: &str, artist: &str) -> Track {
        Track {
            id: id.into(),
            title: title.into(),
            artists: vec![Link { name: artist.into(), id: None }],
            ..Default::default()
        }
    }

    fn ids(v: &[Track]) -> Vec<&str> {
        let mut v: Vec<&str> = v.iter().map(|t| t.id.as_str()).collect();
        v.sort_unstable();
        v
    }

    #[test]
    fn takes_from_every_list_and_stops_at_the_size() {
        let a: Vec<Track> = (0..10).map(|i| song(&format!("a{i}"), &format!("A song {i}"), "A")).collect();
        let b: Vec<Track> = (0..10).map(|i| song(&format!("b{i}"), &format!("B song {i}"), "B")).collect();
        let out = mix(vec![a, b], 6, 42);
        assert_eq!(out.len(), 6);
        assert_eq!(out.iter().filter(|t| t.id.starts_with('a')).count(), 3);
        assert_eq!(out.iter().filter(|t| t.id.starts_with('b')).count(), 3);
    }

    #[test]
    fn no_song_twice_by_id_or_by_name() {
        let a = vec![song("x1", "Hello", "Adele"), song("x2", "Other", "Someone")];
        let b = vec![song("x1", "Hello", "Adele"), song("v9", "Hello (Official Video)", "adele")];
        let out = mix(vec![a, b], 10, 7);
        assert_eq!(ids(&out).len(), 2);
        assert_eq!(out.iter().filter(|t| t.title.starts_with("Hello")).count(), 1);
    }

    #[test]
    fn fewer_songs_than_asked_gives_what_there_is() {
        let out = mix(vec![vec![song("1", "One", "X")], vec![], vec![song("2", "Two", "Y")]], 25, 3);
        assert_eq!(ids(&out), vec!["1", "2"]);
    }

    #[test]
    fn another_seed_picks_other_songs() {
        let a: Vec<Track> = (0..60).map(|i| song(&format!("s{i}"), &format!("Song {i}"), "Z")).collect();
        let one = ids(&mix(vec![a.clone()], 10, 1)).join(",");
        let two = ids(&mix(vec![a], 10, 2)).join(",");
        assert_ne!(one, two);
    }

    #[test]
    fn picked_songs_open_the_list_once_and_count_in_the_size() {
        let picked = vec![song("p1", "Picked", "Me"), song("p2", "Also picked", "Me")];
        let radio = vec![song("p1", "Picked", "Me"), song("p1v", "Picked (Live)", "me"), song("r1", "R1", "X"), song("r2", "R2", "X"), song("r3", "R3", "X")];
        let out = mix_after(&picked, vec![radio], 4, 5);
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].id, "p1");
        assert_eq!(out[1].id, "p2");
        assert!(out[2..].iter().all(|t| t.id.starts_with('r')));
    }

    #[test]
    fn rows_without_an_id_or_title_are_left_out() {
        let out = mix(vec![vec![song("", "No id", "X"), song("ok", "", "X"), song("good", "Good", "X")]], 5, 9);
        assert_eq!(ids(&out), vec!["good"]);
    }
}
