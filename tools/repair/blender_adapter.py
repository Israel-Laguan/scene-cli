"""Repair one part of a rig in Blender, for `repair_rig` of scene-cli. It works on copies in the folder of the job, and on nothing else.

Blender 4.5 LTS as a program:
    blender --background --factory-startup --disable-autoexec --python-exit-code 1 --python blender_adapter.py -- job.json
or as the `bpy` package of the Blender Foundation, with Python 3.11:
    python3.11 blender_adapter.py job.json

The job names the change. There is no way to give this program code to run.
"""
import json
from pathlib import Path
import sys

import bpy
from mathutils import Matrix

JOB_VERSION = 1


def inside(folder, name):
    """A plain file name in the folder of the job."""
    path = folder/name
    if Path(name).name != name or path.is_symlink() or path.resolve().parent != folder.resolve():
        raise ValueError(f'{name} is not a file of the job')
    return path


def load(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    # The heuristic that gives each joint back as it was.
    bpy.ops.import_scene.gltf(filepath=str(path), bone_heuristic='BLENDER', guess_original_bind_pose=False)


def armature_of(joint):
    found = [o for o in bpy.data.objects if o.type == 'ARMATURE' and joint in o.data.bones]
    if len(found) != 1:
        raise ValueError(f'{joint} is a bone of {len(found)} armatures')
    return found[0]


def attach(change):
    """Hangs a joint on another one and leaves everything where it is."""
    joint, parent = change['joint'], change['parent']
    rig = armature_of(joint)
    if parent not in rig.data.bones:
        raise ValueError(f'{parent} is not a bone of the same armature')
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode='EDIT')
    bones = rig.data.edit_bones
    above = bones[parent]
    while above:
        if above.name == joint:
            raise ValueError(f'{parent} hangs on {joint} itself')
        above = above.parent
    bones[joint].use_connect = False
    bones[joint].parent = bones[parent]
    bpy.ops.object.mode_set(mode='OBJECT')
    return f'{joint} hangs on {parent}'


CHANGES = dict(attach=attach)


def save(path):
    bpy.ops.export_scene.gltf(filepath=str(path), export_format='GLB', export_extras=True, export_yup=True, export_apply=False, export_animations=True,
                              export_force_sampling=False, export_optimize_animation_size=False, export_skins=True, export_all_influences=True, export_morph=True,
                              export_def_bones=False, export_rest_position_armature=True, export_image_format='AUTO')


def picture(path, turned):
    """The model from the front, drawn on the processor. The body leans aside from the joint `turned`, which shows what follows it."""
    rig = armature_of(turned)
    bone = rig.pose.bones[turned]
    # The clip of the file must not add to the pose, in neither picture. A render plays it again, so it has to go meanwhile.
    clip = rig.animation_data
    if clip:
        played = clip.action, clip.action_slot, clip.use_nla
        clip.action, clip.use_nla = None, False
    bone.matrix_basis = Matrix()
    bpy.context.view_layer.update()
    rest = bone.matrix.copy()
    bone.matrix = Matrix.Translation(rest.translation)@Matrix.Rotation(.6, 4, 'Y')@Matrix.Translation(-rest.translation)@rest
    bpy.context.view_layer.update()
    scene = bpy.context.scene
    points = [o.matrix_world@v.co for o in bpy.data.objects if o.type == 'MESH' and len(o.vertex_groups) for v in o.data.vertices]
    low, high = ([f(p[i] for p in points) for i in range(3)] for f in (min, max))
    size, middle = max(b-a for a, b in zip(low, high)), [(a+b)/2 for a, b in zip(low, high)]
    camera = bpy.data.objects.new('camera', bpy.data.cameras.new('camera'))
    camera.data.type, camera.data.ortho_scale = 'ORTHO', size*1.15
    # Blender looks along -Z of a camera, and the front of a model is -Y there.
    camera.location, camera.rotation_euler = (middle[0], low[1]-size*2, middle[2]), (1.5707963, 0, 0)
    sun = bpy.data.objects.new('sun', bpy.data.lights.new('sun', 'SUN'))
    sun.data.energy, sun.rotation_euler = 3, (.9, .2, .4)
    for new in (camera, sun):
        scene.collection.objects.link(new)
    scene.camera = camera
    scene.world = bpy.data.worlds.new('world')
    scene.render.engine = 'CYCLES'
    scene.cycles.samples, scene.cycles.use_denoising = 8, False
    scene.render.resolution_x = scene.render.resolution_y = 320
    scene.render.image_settings.file_format = 'PNG'
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    for new in (camera, sun):
        bpy.data.objects.remove(new)
    if clip:
        action, slot, clip.use_nla = played
        clip.action = action
        if slot:
            clip.action_slot = slot
    bone.matrix_basis = Matrix()
    bpy.context.view_layer.update()


def main():
    given = sys.argv[sys.argv.index('--')+1:] if '--' in sys.argv else sys.argv[1:]
    job_file = Path(given[0]).resolve()
    folder, job = job_file.parent, json.loads(job_file.read_text())
    if job['version'] != JOB_VERSION:
        raise SystemExit(f"job version {job['version']} is not supported")
    if bpy.app.version[:2] != (4, 5):
        raise SystemExit(f'Blender {bpy.app.version_string} is not 4.5 LTS')
    report = dict(version=JOB_VERSION, program=f'Blender {bpy.app.version_string}', done=[])
    load(inside(folder, job['source']))
    turned = job['changes'][0]['parent'] if job.get('previews') and job['changes'] else None
    if turned:
        picture(inside(folder, 'before.png'), turned)
    for change in job['changes']:
        report['done'].append(CHANGES[change['op']](change))
    if turned:
        picture(inside(folder, 'after.png'), turned)
    save(inside(folder, job['output']))
    inside(folder, 'adapter.json').write_text(json.dumps(report))


if __name__ == '__main__':
    main()
