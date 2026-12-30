#include "ufbx.h"
#include <limits.h>
#include <math.h>
#include <stdio.h>

static void sample(const ufbx_scene *scene) {
    for (size_t i = 0; i < scene->nodes.count; i++) {
        const ufbx_node *node = scene->nodes.data[i];
        if (!node->bone) continue;
        printf("%s", node->name.data);
        for (int k = 0; k < 12; k++) printf(" %.10g", node->node_to_world.v[k]);
        puts("");
    }
}

static int sample_stack(ufbx_scene *scene) {
    if (!scene->anim_stacks.count || !scene->bones.count) {
        fprintf(stderr, "Expected a skeleton and an animation stack\n");
        return 2;
    }
    ufbx_anim *anim = scene->anim_stacks.data[0]->anim;
    double duration = anim->time_end - anim->time_begin;
    if (!isfinite(duration) || duration <= 0 || ceil(duration * 30) >= INT_MAX) {
        fprintf(stderr, "Invalid animation duration\n");
        return 2;
    }
    int frames = (int)ceil(duration * 30);
    fprintf(stderr, "%zu bones %.5f seconds %.1f fps\n", scene->bones.count, duration, scene->settings.frames_per_second);
    printf("%.10g %d\n", duration, frames);
    // Rest pose, calibration at the start of the stack, then the performance.
    sample(scene);
    for (int f = 0; f <= frames; f++) {
        ufbx_error error;
        double time = anim->time_begin + duration * f / frames;
        ufbx_scene *pose = ufbx_evaluate_scene(scene, anim, time, NULL, &error);
        if (!pose) {
            fprintf(stderr, "Frame %d: %s\n", f, error.description.data);
            return 3;
        }
        sample(pose);
        ufbx_free_scene(pose);
    }
    return 0;
}

int main(int argc, char **argv) {
    if (argc != 2) {
        fprintf(stderr, "Usage: sample_cmu FILE.fbx\n");
        return 1;
    }
    ufbx_load_opts opts = {0};
    opts.target_axes = ufbx_axes_right_handed_y_up;
    opts.target_unit_meters = 1;
    ufbx_error error;
    ufbx_scene *scene = ufbx_load_file(argv[1], &opts, &error);
    if (!scene) {
        fprintf(stderr, "%s: %s\n", argv[1], error.description.data);
        return 2;
    }
    int status = sample_stack(scene);
    ufbx_free_scene(scene);
    return status;
}
