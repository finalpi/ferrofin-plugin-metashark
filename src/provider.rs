use crate::{
    get,
    matching::{
        clean_title, marker, normalized, number, rating, strings, text, unique_match, year,
    },
    ImageCandidate, Query, Record,
};
use serde_json::Value;

pub fn ids(id: u64) -> Vec<(String, String)> {
    vec![
        ("DoubanID".into(), id.to_string()),
        ("MetaSharkID".into(), format!("Douban_{id}")),
    ]
}

pub fn known_id(ids: &[(String, String)]) -> Option<u64> {
    let find = |key: &str| {
        ids.iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
    };
    find("DoubanID")
        .or_else(|| find("Douban"))
        .or_else(|| find("MetaSharkID")?.strip_prefix("Douban_"))
        .and_then(|s| number(&Value::from(s)))
}

fn encode(s: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            out.push(b as char)
        } else {
            write!(out, "%{b:02X}").unwrap()
        }
    }
    out
}

fn kind_of(kind: &str) -> &'static str {
    if kind == "Movie" {
        "movie"
    } else {
        "tv"
    }
}

fn select(q: &Query<'_>, v: &Value) -> Option<u64> {
    let is_tv = q.kind != "Movie";
    let choices = v.as_array()?.iter().filter_map(|row| {
        if row["type"] != "movie" || number(&row["episode"]).is_some() != is_tv {
            return None;
        }
        let title = row["title"].as_str()?;
        let subtitle = row["sub_title"].as_str().unwrap_or_default();
        let mut names = vec![title];
        if !is_tv || !title.contains('季') || title.ends_with("第一季") || title.ends_with("第1季")
        {
            names.push(subtitle);
            if let Some(plain) = title
                .strip_suffix("第一季")
                .or_else(|| title.strip_suffix("第1季"))
            {
                names.push(plain)
            }
        }
        Some((
            number(&row["id"])?,
            row["year"].as_str().and_then(year),
            names,
        ))
    });
    unique_match(q.name, q.year, choices)
}

fn image_url(v: &Value) -> Option<String> {
    let s = text(v)?;
    let host = s.strip_prefix("https://")?.split('/').next()?;
    (host.ends_with(".doubanio.com")
        && host.starts_with("img")
        && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.'))
    .then_some(s)
}

fn parse(v: &Value, id: u64, kind: &str, cfg: &Value) -> Option<Record> {
    if number(&v["id"]) != Some(id) || v["type"] != kind_of(kind) {
        return None;
    }
    let tags = if cfg["Tags"] == false {
        vec![]
    } else {
        strings(&v["tags"], Some("name"), 10)
    };
    let poster = if cfg["LargePoster"] != false {
        image_url(&v["cover"]["image"]["large"]["url"])
    } else {
        None
    }
    .or_else(|| image_url(&v["pic"]["large"]))
    .or_else(|| image_url(&v["cover_url"]));
    Some(Record {
        id,
        title: text(&v["title"])?,
        localized_title: text(&v["title"]),
        year: number(&v["year"]).and_then(|x| year(&x.to_string())),
        overview: text(&v["intro"]),
        rating: if cfg["Rating"] == false {
            None
        } else {
            rating(&v["rating"]["value"])
        },
        genres: strings(&v["genres"], None, 12),
        tags,
        poster,
        ..Default::default()
    })
}

fn season_query<'a>(q: &Query<'a>) -> Option<Query<'a>> {
    let mut parts = q.path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']);
    let leaf = parts.next()?.to_ascii_lowercase();
    if !matches!(leaf.as_str(), "season 1" | "season 01" | "s1" | "s01") {
        return None;
    }
    let (name, date) = clean_title(parts.next()?);
    Some(Query {
        kind: "Season",
        name,
        year: date,
        path: "",
        id: None,
    })
}

pub fn lookup(q: &Query<'_>, cfg: &Value) -> Result<Option<Record>, String> {
    let leaf = q
        .path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or_default();
    let explicit = q.id.or_else(|| marker(leaf, &["douban", "doubanid"]));
    let id = if let Some(id) = explicit {
        id
    } else {
        if cfg["Search"] == false {
            return Ok(None);
        }
        let season;
        let query = if q.kind == "Season" {
            let Some(s) = season_query(q) else {
                return Ok(None);
            };
            season = s;
            &season
        } else {
            q
        };
        if normalized(query.name).is_empty() || query.name.len() > 240 {
            return Ok(None);
        }
        let Some(data) = get(&format!(
            "https://movie.douban.com/j/subject_suggest?q={}",
            encode(query.name)
        ))?
        else {
            return Ok(None);
        };
        let Some(id) = select(query, &data) else {
            return Ok(None);
        };
        id
    };
    let url = format!(
        "https://m.douban.com/rexxar/api/v2/{}/{id}",
        kind_of(q.kind)
    );
    let Some(v) = get(&url)? else { return Ok(None) };
    Ok(parse(&v, id, q.kind, cfg))
}

fn backdrop(data: &Value) -> Option<ImageCandidate> {
    let mut candidates = data["photos"].as_array()?.iter().filter_map(|p| {
        let pic = &p["image"]["large"];
        let w = u32::try_from(number(&pic["width"])?).ok()?;
        let h = u32::try_from(number(&pic["height"])?).ok()?;
        if w < 720 || f64::from(w) / f64::from(h) < 1.45 {
            return None;
        }
        Some(ImageCandidate {
            kind: "Backdrop".into(),
            url: image_url(&pic["url"])?,
            width: Some(w),
            height: Some(h),
            language: None,
        })
    });
    candidates.next()
}

pub fn images(
    kind: &str,
    id: u64,
    poster: Option<String>,
    cfg: &Value,
) -> Result<Vec<ImageCandidate>, String> {
    let mut images = vec![];
    if let Some(url) = poster {
        images.push(ImageCandidate {
            kind: "Primary".into(),
            url,
            width: None,
            height: None,
            language: None,
        })
    }
    if cfg["Backdrop"] != false {
        let url = format!(
            "https://m.douban.com/rexxar/api/v2/{}/{id}/photos?count=15",
            kind_of(kind)
        );
        if let Ok(Some(photos)) = get(&url) {
            if let Some(img) = backdrop(&photos) {
                images.push(img)
            }
        }
    }
    Ok(images)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn provides_douban_title() {
        let v = json!({"id":"321","title":"  中文片名 ","type":"movie"});
        assert_eq!(
            parse(&v, 321, "Movie", &json!({}))
                .unwrap()
                .localized_title
                .as_deref(),
            Some("中文片名")
        );
    }

    #[test]
    fn preserve_ids_and_types() {
        assert_eq!(
            known_id(&[("MetaSharkID".into(), "Douban_123".into())]),
            Some(123)
        );
        assert_eq!(known_id(&[("MetaSharkID".into(), "Tmdb_123".into())]), None);
        assert_eq!(known_id(&ids(24)), Some(24));
        let r = json!({"type":"movie","title":"样本","id":"24","year":"2019","genres":["剧情"],"rating":{"value":8.8}});
        assert!(parse(&r, 24, "Series", &json!({})).is_none());
        assert_eq!(
            parse(&r, 24, "Movie", &json!({})).unwrap().genres,
            vec!["剧情"]
        );
        assert!(parse(&r, 25, "Movie", &json!({})).is_none());
    }
    #[test]
    fn avoid_wrong_season() {
        let v = json!([{"id":"1","type":"movie","title":"老友记 第一季","sub_title":"Friends","episode":"24","year":"1994"},{"id":"2","type":"movie","title":"老友记 第二季","sub_title":"Friends","episode":"24","year":"1995"}]);
        assert_eq!(
            select(&Query::new("Series", "Friends", "", None, None), &v),
            Some(1)
        );
        assert_eq!(
            select(&Query::new("Movie", "Friends", "", None, None), &v),
            None
        );
        assert!(season_query(&Query::new(
            "Season",
            "Season 2",
            "/Friends/Season 2",
            None,
            None
        ))
        .is_none());
        assert_eq!(encode("A & 爱"), "A%20%26%20%E7%88%B1");
    }
    #[test]
    fn image_hosts_and_orientation() {
        assert!(image_url(&json!("https://img3.doubanio.com.other/x")).is_none());
        assert!(backdrop(&json!({"photos":[{"image":{"large":{"width":1000,"height":1500,"url":"https://img2.doubanio.com/x"}}}]})).is_none());
        assert!(backdrop(&json!({"photos":[{"image":{"large":{"width":1600,"height":900,"url":"https://img2.doubanio.com/x"}}}]})).is_some());
    }
}
