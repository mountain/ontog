//! Integration contracts for the bundled examples, independent of the CLI.
use ontog::{Engine, Pair, PyRandom};
use std::collections::BTreeSet;

fn library() -> Engine {
    Engine::from_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/stdlib")).unwrap()
}

fn round_trip(e: &Engine, table: &str, seed: u64) -> Pair {
    let id = e.id(table).unwrap();
    let (text, path) = e.traced(id, &mut PyRandom::new(seed));
    assert_eq!(text, e.draw(id, &mut PyRandom::new(seed)));
    let [zh, en] = &text;
    for (z, a) in [
        (Some(zh.as_str()), None),
        (None, Some(en.as_str())),
        (Some(zh.as_str()), Some(en.as_str())),
    ] {
        let matches = e.reverse(id, z, a).unwrap();
        assert!(matches.has(&path), "{table}, seed {seed}");
    }
    text
}

#[test]
fn short_editions_are_the_opening_of_the_same_story() {
    let e = library();
    for (long, short, paragraphs) in [
        ("resume", "resume-short", 6),
        ("weather", "weather-short", 7),
    ] {
        let mut stories = BTreeSet::new();
        for seed in 0..32 {
            let story = round_trip(&e, long, seed);
            let brief = round_trip(&e, short, seed);
            for (full, opening) in story.iter().zip(&brief) {
                assert_eq!(full.split('｜').count(), paragraphs);
                assert_eq!(opening.split('｜').count(), 2);
                assert!(full.strip_prefix(opening).unwrap().starts_with('｜'));
            }
            stories.insert(story);
        }
        assert!(stories.len() >= 24);
    }
}

#[test]
fn province_disambiguates_suzhou_in_both_directions() {
    let e = library();
    let id = e.id("place").unwrap();
    for (zh, en) in [
        ("江苏苏州", "Suzhou, Jiangsu"),
        ("安徽宿州", "Suzhou, Anhui"),
    ] {
        let path = e.reverse(id, None, Some(en)).unwrap().first().unwrap();
        assert_eq!(e.render(id, &path), [zh, en]);
    }
    assert!(e.reverse(id, Some("安徽苏州"), None).unwrap().is_empty());
    assert!(e
        .reverse(id, Some("江苏苏州"), Some("Suzhou, Anhui"))
        .unwrap()
        .is_empty());
}

#[test]
fn education_projects_and_career_dates_cohere() {
    let e = library();
    let id = e.id("resume").unwrap();
    let mut degrees = BTreeSet::new();
    for seed in 0..64 {
        let ([zh, en], path) = e.traced(id, &mut PyRandom::new(seed));
        let b = e.bindings(id, &path);
        let year = &b["transition:move"][0];
        assert!(b["cohort:grad"][0].parse::<u16>().unwrap() < year.parse().unwrap());
        assert_eq!(zh.matches(year).count(), 2);
        assert_eq!(en.matches(year).count(), 2);
        let role = &b["role:job"][0];
        assert_eq!(zh.matches(role).count(), 2);
        let major = &b["major:degree"][0];
        let (school, roles, projects, skills) = match major.as_str() {
            "地图学" => (
                "拾光学院",
                ["制图师", "地图编辑"],
                ["街巷", "步道"],
                ["图层", "测绘"],
            ),
            "数据科学" => (
                "拾光学院",
                ["数据分析师", "数据工程师"],
                ["客流", "借阅"],
                ["数据清洗", "数据库"],
            ),
            "视觉传达设计" => (
                "青麓学院",
                ["视觉设计师", "信息设计师"],
                ["标牌", "折页"],
                ["版式", "排印"],
            ),
            "交互设计" => (
                "青麓学院",
                ["交互设计师", "用户体验设计师"],
                ["续借", "候补"],
                ["用户访谈", "界面设计"],
            ),
            _ => panic!("unreviewed major {major}"),
        };
        degrees.insert(major.clone());
        assert_eq!(b["school:school"][0], school);
        assert!(roles.contains(&role.as_str()));
        assert!(projects.iter().any(|s| b["project:work"][0].contains(s)));
        assert!(skills.iter().any(|s| b["skill:tools"][0].contains(s)));
        // A different, individually valid role in only the first mention is invalid.
        let other = if role == roles[0] { roles[1] } else { roles[0] };
        let changed = zh.replacen(role, other, 1);
        assert!(e.reverse(id, Some(&changed), None).unwrap().is_empty());
    }
    assert_eq!(degrees.len(), 4);
}

// Only the test reads numerical temperatures. The engine still handles strings.
fn temperatures(sentence: &str) -> Vec<f64> {
    let mut values: Vec<_> = sentence
        .match_indices('℃')
        .map(|(end, _)| {
            let number = sentence[..end]
                .rsplit(|c: char| !c.is_ascii_digit() && c != '.' && c != '-')
                .next()
                .unwrap();
            number.parse::<f64>().unwrap()
        })
        .collect();
    values.sort_by(f64::total_cmp);
    values
}

#[test]
fn weather_title_lead_measurements_and_outlook_agree() {
    let e = library();
    let id = e.id("weather").unwrap();
    let mut processes = BTreeSet::new();
    for seed in 0..96 {
        let ([zh, en], path) = e.traced(id, &mut PyRandom::new(seed));
        let b = e.bindings(id, &path);
        let parts: Vec<_> = zh.split('｜').collect();
        let city = &b["city:c"][0];
        assert!(parts[..4].iter().all(|part| part.contains(city)));
        assert!(parts[0].starts_with("【模拟】"));
        let today = temperatures(parts[1]);
        assert_eq!(today.len(), 2);
        assert_eq!(today, temperatures(parts[3]));
        assert!(today[0] < today[1]);
        let hi = today[1];
        let yesterday = temperatures(&b["observed:past"][0])[0];
        let tomorrow = temperatures(parts[4]);
        let after = temperatures(parts[5]);
        assert_eq!((tomorrow.len(), after.len()), (2, 2));
        assert!(tomorrow[0] < tomorrow[1] && after[0] < after[1]);
        assert!(b["day:day"][0].contains('级') && b["night:night"][0].contains('级'));
        let process = &b["sky:process"][0];
        processes.insert(process.clone());
        match process.as_str() {
            "雨后转晴" => {
                assert!(hi > yesterday && tomorrow[1] > hi);
                assert!(
                    parts[3].contains('晴')
                        && (parts[6].contains("路面") || parts[6].contains("积水"))
                );
            }
            "北风增强" => {
                assert!(yesterday - hi > 9. && today[0] < 5.);
                assert!(hi < tomorrow[1] && tomorrow[1] < after[1]);
                assert!(parts[3].contains("北风") && parts[6].contains('风'));
            }
            "午后阵雨增多" => {
                assert!(yesterday - hi > 3. && tomorrow[1] < hi && tomorrow[1] < after[1]);
                assert!(parts[3].contains("阵雨") && parts[6].contains('雨'));
            }
            _ => panic!("unreviewed scenario {process}"),
        }
        // Change only the lead to another allowed high, retaining the daytime detail.
        let high = &b["high:hi"][0];
        let other = e
            .related("sky", Some(process), None, "high")
            .unwrap()
            .into_iter()
            .find(|p| &p[0] != high)
            .unwrap();
        let changed = zh.replacen(&format!("{high}℃"), &format!("{}℃", other[0]), 1);
        assert_ne!(zh, changed);
        assert!(e.reverse(id, Some(&changed), None).unwrap().is_empty());
        let wrong_city = if city == "杭州" { "宁波" } else { "杭州" };
        let changed = zh.replacen(city, wrong_city, 1);
        assert!(e.reverse(id, Some(&changed), Some(&en)).unwrap().is_empty());
    }
    assert_eq!(processes.len(), 3);
}
