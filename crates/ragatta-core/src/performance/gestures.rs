//! The `gestures` of a score: poses of each hand with their frames.
use super::num;
use crate::{Beat, Bends, Gesture};
use serde_json::Value;

/// Digits by the names that scores and model tags use.
pub(super) const DIGITS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];
pub(super) const HANDS: [&str; 2] = ["L", "R"];
/// Frames to reach a pose without an `ease` of its own.
const EASE: f32 = 10.;
/// Gesture tracks of older scores, without their side.
pub(super) const TRACKS: [&str; 8] = ["fist", "point", "open", "pinch", "victory", "thumbUp", "relaxed", "talk"];

/// Whether a hand has gestures as tracks. Those keep their own angles.
pub(super) fn has_tracks(names: impl Fn(&str) -> bool, hand: usize) -> bool {
    TRACKS.iter().any(|t| names(&format!("{t}{}", HANDS[hand])))
}

/// Read the `gestures` of a score, or say what is wrong with them.
pub(super) fn parse(v: &Value) -> Result<[Vec<Beat>; 2], String> {
    let all = v.as_object().ok_or("gestures is not an object")?;
    if let Some(k) = all.keys().find(|k| !HANDS.contains(&k.as_str())) {
        return Err(format!("{k} is not a hand. Use L and R"));
    }
    let read = |hand: &str| match all.get(hand) {
        None => Ok(vec![]),
        Some(list) => beats(list).map_err(|e| format!("{hand}: {e}")),
    };
    let mirror = |hand: &str| all.get(hand).is_some_and(|v| v == "mirror");
    match [mirror("L"), mirror("R")] {
        [true, true] => Err("both hands mirror each other".into()),
        // The angles count from the anatomy, so they are the same for both hands.
        [true, _] => read("R").map(|r| [r.clone(), r]),
        [_, true] => read("L").map(|l| [l.clone(), l]),
        _ => Ok([read("L")?, read("R")?]),
    }
}

fn beats(v: &Value) -> Result<Vec<Beat>, String> {
    let mut out: Vec<Beat> = vec![];
    for (i, key) in v.as_array().filter(|a| !a.is_empty()).ok_or("not a list with entries, or \"mirror\"")?.iter().enumerate() {
        let at = |e: &str| format!("entry {i}: {e}");
        let frame = num(&key["frame"]).filter(|f| *f >= 0.).ok_or_else(|| at("frame is missing"))?;
        if out.last().is_some_and(|b| b.frame >= frame) {
            return Err(at("frames must increase"));
        }
        let field = |name: &str, default: f32, fits: &dyn Fn(f32) -> bool| match key.get(name) {
            None => Ok(default),
            Some(v) => num(v).filter(|v| fits(*v)).ok_or_else(|| at(&format!("{name} is not valid"))),
        };
        out.push(Beat {
            frame,
            ease: field("ease", EASE, &|v| v >= 0.)?,
            mix: mix(&key["pose"]).ok_or_else(|| at("pose must name a gesture, or several with a weight above 0"))?,
            weight: field("weight", 1., &|v| (0.0..=1.).contains(&v))?,
            extra: extra(key.get("fingers")).ok_or_else(|| at("fingers needs up to five angles in degrees for each finger"))?,
        });
    }
    Ok(out)
}

fn mix(v: &Value) -> Option<Vec<(Gesture, f32)>> {
    if let Some(name) = v.as_str() {
        return Some(vec![(Gesture::parse(name)?, 1.)]);
    }
    let all: Option<Vec<_>> = v.as_object()?.iter().map(|(name, weight)| Some((Gesture::parse(name)?, num(weight).filter(|w| *w > 0.)?))).collect();
    all.filter(|all| !all.is_empty() && all.iter().map(|m| m.1).sum::<f32>().is_finite())
}

fn extra(v: Option<&Value>) -> Option<[Bends; 5]> {
    let mut out = [[0.; 5]; 5];
    let Some(v) = v else { return Some(out) };
    for (name, angles) in v.as_object()? {
        let angles = angles.as_array().filter(|a| a.len() <= 5)?;
        for (to, angle) in out[DIGITS.iter().position(|d| d == name)?].iter_mut().zip(angles) {
            *to = num(angle).filter(|a| a.abs() <= 180.)?;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn gestures_are_read_and_mirrored() {
        let read = |v: Value| parse(&v);
        let [l, r] = read(json!({"L":"mirror","R":[{"frame":0,"pose":"relaxed"},{"frame":24,"pose":{"fist":0.6,"point":0.4},"weight":0.9,"ease":8,"fingers":{"index":[5,0,-3]}}]})).unwrap();
        assert_eq!(l, r);
        assert_eq!((r[0].ease, r[1].ease, r[1].weight, r[1].extra[1]), (EASE, 8., 0.9, [5., 0., -3., 0., 0.]));
        assert_eq!(r[1].mix, [(Gesture::Fist, 0.6), (Gesture::Point, 0.4)]);
        for (bad, reason) in [
            (json!({"L":"mirror","R":"mirror"}), "mirror each other"),
            (json!({"left":[]}), "not a hand"),
            (json!({"L":[]}), "not a list"),
            (json!({"L":[{"pose":"fist"}]}), "frame is missing"),
            (json!({"L":[{"frame":3,"pose":"fist"},{"frame":3,"pose":"open"}]}), "increase"),
            (json!({"L":[{"frame":0,"pose":"wave"}]}), "name a gesture"),
            (json!({"L":[{"frame":0,"pose":{"fist":0}}]}), "name a gesture"),
            (json!({"L":[{"frame":0,"pose":"fist","weight":2}]}), "weight is not valid"),
            (json!({"L":[{"frame":0,"pose":"fist","ease":-1}]}), "ease is not valid"),
            (json!({"L":[{"frame":0,"pose":"fist","fingers":{"toe":[1]}}]}), "five angles"),
        ] {
            let found = read(bad).unwrap_err();
            assert!(found.contains(reason), "{found}");
        }
    }
}
