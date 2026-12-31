// Rim light and soft scatter for the skin of generated bodies. Adapted from Il Teatrino.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions,
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct Sheen {
    // Colour and strength
    rim: vec4<f32>,
    scatter: vec4<f32>,
    power: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100) var<uniform> sheen: Sheen;

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    var out: FragmentOutput;
    // As the plain material does it: holes stay holes, and a material without light stays so.
    pbr_input.material.base_color = pbr_functions::alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = pbr_functions::apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }

    let n = normalize(pbr_input.N);
    let facing = clamp(dot(n, normalize(pbr_input.V)), 0.0, 1.0);
    let edge = pow(1.0 - facing, max(sheen.power.x, 0.5));
    let above = clamp(n.y * 0.5 + 0.5, 0.0, 1.0);

    let rim = sheen.rim.rgb * (sheen.rim.a * edge);
    let scatter = sheen.scatter.rgb * (sheen.scatter.a * (0.35 + 0.65 * above) * (0.45 + 0.55 * (1.0 - facing)));
    out.color = vec4<f32>(out.color.rgb + (rim + scatter) * pbr_input.material.base_color.rgb, out.color.a);

    out.color = pbr_functions::main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
