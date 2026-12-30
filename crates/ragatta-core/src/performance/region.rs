//! Take one region out of a score, for example to act the face again and keep the hands.
use super::gestures::{HANDS, TRACKS};
use super::{Names, Score, upgraded};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Region {
    Face,
    Eyes,
    /// Left (0) or right (1).
    Hand(usize),
    Grip,
}

impl Region {
    pub const NAMES: [&str; 5] = ["face", "eyes", "left_hand", "right_hand", "grip"];

    pub fn parse(name: &str) -> Option<Self> {
        Some([Self::Face, Self::Eyes, Self::Hand(0), Self::Hand(1), Self::Grip][Self::NAMES.iter().position(|n| *n == name)?])
    }

    /// The region that a track belongs to.
    fn of(track: &str, names: &dyn Names) -> Self {
        let name = names.channel(track);
        if name.starts_with("gaze") || name.starts_with("EyeLook") || name == "saccade" {
            return Self::Eyes;
        }
        if let Some(hand) = names.hand_of(name) {
            return Self::Hand(hand);
        }
        match name.strip_suffix(['L', 'R']) {
            Some("grip" | "close") => Self::Grip,
            Some(base) if TRACKS.contains(&base) => Self::Hand(usize::from(name.ends_with('R'))),
            _ => Self::Face,
        }
    }
}

/// A score without one region. None if nothing else was in it.
pub fn without(data: &Value, names: &dyn Names, region: Region) -> Result<Option<Value>, String> {
    Score::parse(data, names)?;
    let mut v = upgraded(data)?;
    let all = v.as_object_mut().ok_or("a performance is a JSON object")?;
    if let Some(tracks) = all.get_mut("tracks").and_then(Value::as_object_mut) {
        tracks.retain(|k, _| Region::of(k, names) != region);
        if tracks.is_empty() {
            all.remove("tracks");
        }
    }
    let fields: &[&str] = match region {
        Region::Face => &["visemes", "faceLimits"],
        Region::Eyes => &["look", "eyes", "gaze"],
        Region::Grip => &["grip"],
        Region::Hand(_) => &[],
    };
    fields.iter().for_each(|k| _ = all.remove(*k));
    if let Region::Hand(i) = region
        && let Some(hands) = all.get_mut("gestures").and_then(Value::as_object_mut)
    {
        let [own, other] = [HANDS[i], HANDS[1 - i]];
        let mine = hands.remove(own);
        // The other hand keeps its poses, also if it only mirrored this one.
        if hands.get(other).is_some_and(|v| v == "mirror") {
            match mine {
                Some(mine) => hands.insert(other.into(), mine),
                None => hands.remove(other),
            };
        }
        if hands.is_empty() {
            all.remove("gestures");
        }
    }
    // Limits also work on the face of the pose.
    if !["tracks", "visemes", "faceLimits", "look", "eyes", "gaze", "grip", "gestures"].iter().any(|k| all.contains_key(*k)) {
        return Ok(None);
    }
    Score::parse(&v, names)?;
    Ok(Some(v))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Model([String; 3]);
    impl Names for Model {
        fn channel<'a>(&'a self, name: &'a str) -> &'a str {
            if name == "AK_jaw" { "JawOpen" } else { name }
        }
        fn hand_of(&self, joint: &str) -> Option<usize> {
            if self.0.iter().any(|n| n == joint) { Some(0) } else { ["hand.L", "hand.R"].iter().position(|n| *n == joint) }
        }
    }

    #[test]
    fn a_region_goes_and_the_rest_stays() {
        let model = Model(["i0", "i1", "i2"].map(String::from));
        let grip = json!({"path":"props/a.glb","half":[0.01,0.01,0.1],"position":[0,1,0],"L":[0,0,0]});
        let tracks = json!({"happy":[[0,1]],"AK_jaw":[[0,1]],"autoBlink":[[0,1]],"gazeX":[[0,1]],"EyeLookUpLeft":[[0,1]],"i1":[[0,1]],"hand.R":[[0,1]],"gripL":[[0,1]],"closeL":[[0,1]]});
        let visemes = json!([{"startSec":0,"endSec":1,"viseme":"PP","weight":1}]);
        let score = json!({"version":3,"faceLimits":true,"tracks":tracks,"visemes":visemes,"look":[{"frame":0,"at":"camera"}],"eyes":{"up":9},"grip":grip,
            "gestures":{"L":[{"frame":0,"pose":"fist"}],"R":"mirror"}});
        let left = |region: &str| without(&score, &model, Region::parse(region).unwrap()).unwrap().unwrap();
        let gone = |region: &str| {
            let v = left(region);
            let fields = ["visemes", "look", "eyes", "grip"].into_iter().filter(|k| v.get(*k).is_none());
            let tracks = tracks.as_object().unwrap().keys().map(String::as_str).filter(|k| v["tracks"].get(*k).is_none());
            fields.chain(tracks).map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(gone("face"), ["visemes", "AK_jaw", "autoBlink", "happy"]);
        assert_eq!(gone("eyes"), ["look", "eyes", "EyeLookUpLeft", "gazeX"]);
        assert_eq!(gone("grip"), ["grip", "closeL", "gripL"]);
        assert_eq!((gone("left_hand"), gone("right_hand")), (vec!["i1".to_owned()], vec!["hand.R".to_owned()]));
        assert_eq!(left("left_hand")["gestures"], json!({"R":[{"frame":0,"pose":"fist"}]}));
        assert_eq!(left("right_hand")["gestures"], json!({"L":[{"frame":0,"pose":"fist"}]}));
        assert!(left("face").get("faceLimits").is_none() && left("eyes")["faceLimits"] == true);
        // A mirror of nothing does not wait for the next gesture.
        assert_eq!(without(&json!({"version":3,"gestures":{"R":"mirror"}}), &model, Region::Hand(0)).unwrap(), None);
        let limits = json!({"version":3,"faceLimits":true,"look":[{"frame":0,"at":"camera"}]});
        assert_eq!(without(&limits, &model, Region::Eyes).unwrap(), Some(json!({"version":3,"faceLimits":true})));
        // The old gaze belongs to the eyes, and a score with nothing left is no score.
        assert_eq!(without(&json!({"version":1,"gaze":"camera"}), &model, Region::Eyes).unwrap(), None);
        assert!(without(&json!({"version":7}), &model, Region::Eyes).is_err() && Region::parse("mouth").is_none());
    }
}
