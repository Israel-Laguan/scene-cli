# Silent acting

A score moves the face, the eyes and the hands of a placement, and a prop that they hold. No sound is read or made. It is one optional field, on top of the pose and its keyframes:

```json
{
  "id": "ann", "assetId": "WOMAN", "poseOrAnim": "talk",
  "score": {
    "data": {
      "version": 3,
      "faceLimits": true,
      "tracks": {"happy": [[0, 0], [30, 0.7], [90, 0]], "autoBlink": [[0, 1]]},
      "visemes": [
        {"startSec": 0.10, "endSec": 0.22, "viseme": "PP", "weight": 0.9},
        {"startSec": 0.22, "endSec": 0.38, "viseme": "aa", "weight": 0.8}
      ],
      "look": [{"frame": 0, "at": "camera"}, {"frame": 60, "at": {"eyes": "bob"}, "head": 0.6}],
      "gestures": {"R": [{"frame": 0, "pose": "relaxed"}, {"frame": 24, "pose": "present"}], "L": "mirror"}
    }
  }
}
```

Set it with `update_placement` (`score`, or `null` to clear). A scene without it loads and saves as before.

| Field | Meaning |
| --- | --- |
| `data` | The score, of version 1, 2 or 3 of Il Teatrino's format. It is checked, and never rewritten |
| `timeSec` | The second of the score that a photo shows. A cut plays on from there. 0 if omitted |
| `seed` | Shifts blinks and small eye movements, so that a crowd does not move in step |
| `prop` | The id of the placement that a [grip](#grips) moves |

## Time

Tracks, looks and gestures count frames, and visemes count seconds. **A score always has 30 frames per second**, whatever the `fps` of the scene. A frame depends only on its time, so seeking back gives the same picture.

## What plays

- **Expressions, visemes and shapes** as `tracks`. Keys are a frame and a weight. They ease from key to key, and hold before the first and after the last.
- **`visemes`** come over `anticipation` (0.04 s) and go over 0.045 s. Of a cue and a track for one shape, the larger counts. Above 1 together, they share it. `offsetSec` shifts them and `intensity` scales them.
- **`look`** turns eyes and head to `"camera"`, `[x, y, z]`, `{"eyes": name}`, `{"object": name}`, `{"prop": name}` or `"none"`. A name is the id of a placement, or a `name` that only one has. `"prop"` is the prop of a grip, or else what a socket on a hand holds. Hidden targets count too.
- **`gestures`** and the older tracks such as `fistR` need finger joints in the model's tag. In `gestures`, fists, pinches and the like close until the skin of that hand touches, if the model has the skin of a whole hand. Otherwise they use preset angles, and the skin may not touch. The older tracks always have fixed angles.
- **`faceLimits`** keeps shapes from working against each other, measured on each face.

An expression adds to the weights of the pose and its keys. A track for a shape itself replaces them. Joints that the score does not name stay as the pose has them. If a `lookAt` aims the head, it keeps it, and only the eyes follow the score.

`capture_still` warns with `scoreNotPlayed` about everything that the model or the scene lacks.

## Grips

A `grip` says how the hands hold a prop. The prop is a placement of its own, and `score.prop` is its id:

```json
"baton": {"id": "baton", "assetId": "BATON"},
"ann": {
  "id": "ann", "assetId": "WOMAN",
  "score": {
    "prop": "baton",
    "data": {
      "version": 3,
      "grip": {
        "path": "props/baton.glb", "half": [0.015, 0.015, 0.18],
        "L": [0, 0, 0.1], "R": [0, 0, -0.1],
        "holds": [
          {"hand": "R", "start": 30, "end": 70, "approach": 20, "strength": 0.9},
          {"hand": "L", "start": 65, "end": 100}
        ],
        "carry": [
          {"frame": 0, "by": "world", "position": [0, 1.1, 0.4], "rotation": [0, 90, 0]},
          {"frame": 30, "by": "R"},
          {"frame": 65, "by": "L", "position": [0, 1.25, 0.4], "rotation": [0, 90, 0]},
          {"frame": 100, "by": "world", "position": [0.1, 1.1, 0.5], "rotation": [0, 90, 0]}
        ]
      }
    }
  }
}
```

The grip decides where the prop is, and the position and rotation of its placement do not count. It keeps its scale. Without `score.prop` the hands move and hold nothing. A prop has one holder: a second score or a socket for it is refused.

| Field | Meaning |
| --- | --- |
| `path` | The prop in Il Teatrino's format. Needed, but not loaded: the placement has the model |
| `L`, `R` | Grip point of each hand, in the middle of the handle. One hand is enough |
| `half` or `shapes` | Half extents of the prop as one box, which each hand takes in its middle as if it went on in both directions. Or, if the ends of the prop count, a list of `box` (`half`), `cylinder`, `capsule` (`radius`, `length` along Z) and `sphere` (`radius`), each with a `position` and `rotation`. A hand holds the shape at its grip point, and its digits avoid all of them |
| `position`, `rotation` | Place from the actor, without `carry` |
| `holds` | A hand touches the prop from `start` to `end`, or on and on. It comes in `approach` frames before (15) and leaves in `release` frames after (10). `strength` is how far the digits close. `point` is another grip point for this hold |
| `carry` | From each `frame` on, a hand has the prop, or it is in the scene (`world`). From a `world` key, the prop moves to the `position` of the next key, if that has one. To keep it still, repeat the place in a `world` key just before it moves. The first key is at frame 0. A hand that carries it needs a hold for that whole time. The arm eases between the pose and the place where it takes or leaves the prop, in `settle` frames (10) |
| `meet` | In a hold: where the arm that carries the prop brings it for this hand, as `position` and `rotation` from the actor. Use it for a handoff, because an arm that hangs has the prop beside the hip |
| `driver` | `L` or `R`: the prop is in that hand the whole time, and the hand stays with the pose. Not together with `holds` |

- **Lengths are metres in the scene.** Grip points and `shapes` count from the point of the prop that is at its position, and do not grow with its scale. Places in `carry` are in the scene, so a prop on a table does not go along when the actor walks. `position` and `meet` count from the actor and grow with it.
- Rotations are XYZ degrees. X is to the left of the actor and Z to the front.
- **A handoff** is a key for one hand after a key for the other. It needs a `position` where both meet.
- Without `holds` and `carry`, the tracks `gripL` and `gripR` move the hands to the prop. `closeL` and `closeR` set how far the digits close.
- A hand with all five digits wraps a thin bar palm first, and lays its palm on other props. The digits close until the skin of that hand touches. Other hands close by the length of their bones.
- The arms bend after `lookAt`, `aimAt` and `contacts`, and the prop follows before anything that hangs on it or looks at it.

`frame_report` has `contacts` for each hand on its way or there, next to those of the placement itself, such as feet. Without either, the field is missing. Each entry has `target`, `achieved`, the distance between them (`missM`) and `outOfReach`. An arm reaches as far as it can and never breaks. `gripProblems` names wrists beyond what a wrist can do, and hands in each other. It is missing if there are none.

## Not played yet

- **Commands that write a grip.** Il Teatrino picks up, hands over and releases a prop at the playhead. Write `holds` and `carry` here. The commands come with those for single keys in [#26](https://github.com/Israel-Laguan/scene-cli/issues/26).
- **Editing single keys.** Write the whole `data`.
- One actor cannot pass a prop to another.
- **From a pose with the arms straight out**, a wrist can be half a turn from the grip. It then takes the other way around at one frame. Start from a pose with the arms down.
- Clothes and hair in files of their own do not follow a face.

The older `gaze` field aims from where the actor stands in the frame. Il Teatrino aimed from the place before the actor moved in its cut, so a moving actor looks a little different here.
