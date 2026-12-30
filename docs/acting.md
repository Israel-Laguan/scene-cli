# Silent acting

A score moves the face, the eyes and the fingers of a placement. No sound is read or made. It is one optional field, on top of the pose and its keyframes:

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

## Time

Tracks, looks and gestures count frames, and visemes count seconds. **A score always has 30 frames per second**, whatever the `fps` of the scene. A frame depends only on its time, so seeking back gives the same picture.

## What plays

- **Expressions, visemes and shapes** as `tracks`. Keys are a frame and a weight. They ease from key to key, and hold before the first and after the last.
- **`visemes`** come over `anticipation` (0.04 s) and go over 0.045 s. Of a cue and a track for one shape, the larger counts. Above 1 together, they share it. `offsetSec` shifts them and `intensity` scales them.
- **`look`** turns eyes and head to `"camera"`, `[x, y, z]`, `{"eyes": name}`, `{"object": name}`, `{"prop": name}` or `"none"`. A name is the id of a placement, or a `name` that only one has. `"prop"` is what a socket on a hand holds. Hidden targets count too.
- **`gestures`** and the older tracks such as `fistR` need finger joints in the model's tag.
- **`faceLimits`** keeps shapes from working against each other, measured on each face.

An expression adds to the weights of the pose and its keys. A track for a shape itself replaces them. Joints that the score does not name stay as the pose has them. If a `lookAt` aims the head, it keeps it, and only the eyes follow the score.

`capture_still` warns with `scoreNotPlayed` about everything that the model or the scene lacks.

## Not played yet

- **Grips.** `grip` with `gripL`, `closeR`, `holds` and `carry` stays in the score, but moves nothing ([#23](https://github.com/Israel-Laguan/scene-cli/issues/23)). Use a [socket](ai-api.md) meanwhile.
- **Fingers on skin.** Fists and pinches use fixed angles. Il Teatrino fits them to the skin of each hand, which needs the same contact solver.
- **Editing single keys.** Write the whole `data`. Commands for keys and regions come with [#26](https://github.com/Israel-Laguan/scene-cli/issues/26).
- Clothes and hair in files of their own do not follow a face.

The older `gaze` field aims from where the actor stands in the frame. Il Teatrino aimed from the place before the actor moved in its cut, so a moving actor looks a little different here.
