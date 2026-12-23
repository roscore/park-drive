use park_drive::game::Car;
use serde_json::Value;
use std::collections::HashSet;

fn catalogue() -> Vec<Value> {
    serde_json::from_str(include_str!("../data/cars/park-drive.json")).unwrap()
}

#[test]
fn ranked_dimensions_and_sources_are_mandatory() {
    let cars = catalogue();
    let mut ids = HashSet::new();
    let mut ranks = HashSet::new();
    for c in &cars {
        let string = |key: &str| c[key].as_str().filter(|s| !s.trim().is_empty()).unwrap();
        let number = |key: &str| c[key].as_u64().filter(|x| *x > 0).unwrap();
        assert!(ids.insert(string("id")));
        assert!(
            string("id")
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        );
        for field in ["brand", "name", "trim"] {
            string(field);
        }
        let market = string("market");
        assert!(matches!(market, "domestic" | "imported"));
        let mut sources = vec!["spec_url", "colors_url"];
        if let Some(special) = c.get("special") {
            assert_eq!(special, true);
            for key in ["rank", "count", "period", "sales_url"] {
                assert!(c.get(key).is_none());
            }
        } else {
            assert_eq!(string("period"), "2026-01/2026-11");
            assert!(number("rank") <= 10 && ranks.insert((market, number("rank"))));
            number("count");
            assert_ne!(string("spec_url"), string("sales_url"));
            sources.push("sales_url");
        }
        if c["id"] == "ray" {
            assert!(c["front_mm"].is_null() && c["rear_mm"].is_null())
        } else {
            assert_eq!(
                number("length_mm"),
                number("wheelbase_mm") + number("front_mm") + number("rear_mm")
            );
        }
        if matches!(string("id"), "ray" | "grandeur") {
            assert!(c["radius_mm"].is_null() && c["radius_url"].is_null());
        } else {
            sources.push("radius_url");
            assert!(number("radius_mm") > number("wheelbase_mm"));
        }
        number("width_mm");
        number("height_mm");
        for field in sources {
            let url = string(field);
            let (host, path) = url
                .strip_prefix(concat!("https", "://"))
                .unwrap()
                .split_once('/')
                .unwrap();
            assert!(host.contains('.') && !path.is_empty() && !url.contains(char::is_whitespace));
        }
    }
    for rank in 1..=10 {
        assert!(ranks.contains(&("imported", rank)));
        assert!(ranks.contains(&("domestic", rank)));
    }
}

#[test]
fn avante_n_is_extra_and_uses_hyundais_n_sedan_geometry() {
    let cars = catalogue();
    let n = cars.iter().find(|c| c["id"] == "avante-n").unwrap();
    assert_eq!(cars.len(), 21);
    assert_eq!(n["special"], true);
    assert_eq!(n["name"], "아반떼 N");
    assert_eq!(n["market"], "domestic");
    let hyundai = concat!("https", "://www.hyundai.com/");
    let spec = n["spec_url"]
        .as_str()
        .unwrap()
        .strip_prefix(hyundai)
        .unwrap();
    let turn = n["radius_url"]
        .as_str()
        .unwrap()
        .strip_prefix(hyundai)
        .unwrap();
    assert!(spec.contains("/avante_n-"));
    assert!(turn.contains("/i30-sedan-n/"));
    let n: Car = serde_json::from_value(n.clone()).unwrap();
    assert_eq!((n.length_mm, n.width_mm, n.height_mm), (4710, 1825, 1415));
    assert_eq!(
        (n.front_mm, n.wheelbase_mm, n.rear_mm),
        (Some(920), 2720, Some(1070))
    );
    assert_eq!(n.radius_mm, Some(11700 / 2));
    assert_eq!(n.vehicle().radius, 5.85);
}

#[test]
fn ranked_and_special_fields_cannot_be_mixed() {
    let mut ranked = catalogue().remove(0);
    ranked["special"] = true.into();
    assert!(serde_json::from_value::<Car>(ranked.clone()).is_err());
    for key in ["rank", "count", "sales_url", "period"] {
        ranked.as_object_mut().unwrap().remove(key);
    }
    assert!(serde_json::from_value::<Car>(ranked.clone()).is_ok());
    ranked["special"] = false.into();
    assert!(serde_json::from_value::<Car>(ranked).is_err());
}

#[test]
fn profiles_paints_and_performance_are_traceable() {
    let mut profiles = HashSet::new();
    let mut bodies = HashSet::new();
    let url = |v: &Value| {
        let s = v.as_str().unwrap();
        assert!(
            s.starts_with(concat!("https", "://"))
                && s.matches('/').count() >= 3
                && !s.contains(char::is_whitespace)
        );
    };
    for raw in catalogue() {
        let c: Car = serde_json::from_value(raw.clone()).unwrap();
        let profile = &c.profile;
        assert!(matches!(profile.spokes, 6 | 8));
        assert!(profiles.insert(raw["profile"].to_string()));
        bodies.insert(profile.body.clone());
        assert!(
            profile.rear_deck < profile.roof_rear
                && profile.roof_rear < profile.roof_front
                && profile.roof_front < 100. - profile.hood
        );
        assert!((50.0..=85.).contains(&profile.wheel_cm));
        assert!(profile.pillar > 0. && (40.0..=75.).contains(&profile.nose));
        for lamp in [&profile.head, &profile.tail] {
            assert!(matches!(
                lamp.as_str(),
                "blade" | "twin" | "h" | "fork" | "hook" | "stack" | "bar" | "round"
            ));
        }
        assert!((3..=6).contains(&c.colors.len()));
        let mut names = HashSet::new();
        for color in &c.colors {
            assert!(!color.name.trim().is_empty() && names.insert(&color.name));
            assert!(color.rgb.len() == 6 && u32::from_str_radix(&color.rgb, 16).is_ok());
        }
        url(&raw["colors_url"]);
        let perf = &raw["performance"];
        url(&perf["source_url"]);
        if let Some(output) = perf.get("output_url") {
            url(output);
        }
        assert!(matches!(
            perf["rating"].as_str(),
            Some("engine" | "motor" | "system")
        ));
        let p = c.performance;
        assert!((700.0..=3500.).contains(&p.curb_kg));
        assert!((135.0..=355.).contains(&p.tire_mm));
        assert!((30.0..=600.).contains(&p.power_kw));
        assert!((50.0..=1000.).contains(&p.torque_nm));
        assert!(perf.get("differential").is_some() && perf.get("differential_url").is_some());
        if p.differential.is_some() {
            url(&perf["differential_url"]);
            assert_ne!(perf["differential_scope"], "unverified");
        } else {
            assert!(perf["differential_url"].is_null());
            assert_eq!(perf["differential_scope"], "unverified");
        }
        for key in ["radius_mm", "radius_url", "front_mm", "rear_mm"] {
            assert!(raw.get(key).is_some());
        }
    }
    assert_eq!(bodies.len(), 5);
}
