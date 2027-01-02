# Scene files

A scene file is three.js JSON: what `Object3D.toJSON` writes, and what `ObjectLoader` and the [three.js editor](https://threejs.org/editor/) read. Tested with three.js r188.

[`scene-manifest.example.json`](schemas/scene-manifest.example.json) is a scene of several objects and cuts.

## Where things are

| In three.js | Ours |
|---|---|
| Object with `userData.sceneCli.placement` | A placement: its name, place, turn, size and visibility. The model, pose and acting are in the `userData` |
| Group with `userData.sceneCli.group` | A group, with its members inside |
| `DirectionalLight` or `PointLight` | A light. A directional one points at the object that is its `target` |
| Animation | A shared clip. `userData` is text there, because three.js reads it that way |
| `userData.sceneCli` of the scene | All else: size, frames per second, cuts with their cameras, shared poses, takes |

`userData` is the only field that three.js keeps for others. It drops `extra`, `extras`, `custom` and any other name.

`exact` in a `userData` has the angles and sizes as they were. The editor saves a matrix, and many angles fit one matrix. A cut moves from angle to angle, so other ones would make a character tumble. If the object was turned since, the nearest angles count.

Seeds above 2^53 are text, because JavaScript would round them.

## In the three.js editor

Use **File > Import** for a file of scene-cli, and **File > Save** to get it back. `load_scene` reads that project file, and `save_scene` turns it into a plain scene file again.

- Moved, turned, renamed, hidden, grouped and deleted objects arrive. So do lights, also new ones.
- A copy gets an id of its own, such as `man_2`. What cuts do with the first one, they do not do with the copy.
- After a move to another group, a cut still shows the object in the same place. A group inside of another one becomes a group of its own.
- Models are not shown. three.js JSON has no link to a model file, so a character is an empty object.
- Cuts, poses and acting are text in the `userData` field of an object. The cameras of cuts are there too.
- A scene cannot keep meshes, cameras, scripts, backgrounds, fog or foreign animations. The same goes for hidden lights, and for objects that an uneven size of their parent skews. A file with them is refused, because the next save would lose them.
- Other settings of three.js, such as the shadow size of a light, are dropped.

## Files from before

Files with `schemaVersion` at the top still load, everywhere. The next `save_scene` writes the new form. `scene-cli upgrade --scene old.json --out-dir new` converts one without opening it. Older versions of scene-cli cannot read the new form.
