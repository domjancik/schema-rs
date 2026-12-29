// Shared by the floor, projected beam shells, scenery and atlas passes.
// Keep the vec4 packing in stage_shadows.rs in sync with these definitions.
struct Spot {
    vp: mat4x4f,
    origin: vec4f,
    rgb: vec4f,
    tile: vec4f,
}
struct Camera {
    vp: mat4x4f,
    eye: vec4f,
    counts: vec4f,
    spots: array<Spot, 64>,
}
@group(0) @binding(0) var<uniform> cam: Camera;
@group(0) @binding(1) var atlas: texture_depth_2d;
@group(0) @binding(2) var comparison: sampler_comparison;

// Hardware comparison filtering uses a single sampler across the entire rig.
// Clamp to texel centres so even border taps stay inside this light's tile.
fn visibility(ndc: vec3f, tile: vec4f) -> f32 {
    let local = ndc.xy * vec2f(0.5, -0.5) + vec2f(0.5);
    let half_texel = vec2f(tile.w * 0.5);
    // Four bilinear comparison taps with a sub-texel footprint. Keep every tap
    // in this lamp's tile even at the rim of a wide cone.
    var total = 0.;
    for (var k = 0u; k < 4u; k++) {
        let offset = (vec2f(f32(k&1u), f32(k>>1u)) - .5) * tile.w * .85;
        let uv = tile.xy + clamp(local * tile.z + offset, half_texel, vec2f(tile.z) - half_texel);
        total += textureSampleCompareLevel(atlas, comparison, uv, ndc.z - .000055);
    }
    return total * .25;
}

// Compress peak luminance without clipping individual channels at the beam centre.
fn exposed(linear: vec3f) -> vec3f {
    let peak = max(linear.x, max(linear.y, linear.z));
    return pow(max(vec3f(0.),linear / (1. + peak)),vec3f(1./2.2));
}

fn illumination(world: vec3f, n: vec3f) -> vec3f {
    var rgb = vec3f(0.);
    for (var j = 0u; j < u32(cam.counts.x); j++) {
        let clip = cam.spots[j].vp * vec4f(world,1.);
        if (clip.z <= 0. || clip.z >= clip.w || dot(clip.xy,clip.xy) >= clip.w*clip.w) {
            continue;
        }
        let delta = cam.spots[j].origin.xyz - world;
        let incidence = dot(n,delta);
        if (incidence <= 0.) { continue; }
        let ndc = clip.xyz / clip.w;
        let d2 = max(dot(delta,delta), 0.00001);
        let radial = dot(ndc.xy,ndc.xy);
        let falloff = 11. * (1. - smoothstep(.32,1.,radial)) / ((1. + d2) * (1. + radial));
        let lit = visibility(ndc,cam.spots[j].tile);
        rgb += cam.spots[j].rgb.xyz * (lit * falloff * incidence * inverseSqrt(d2));
    }
    return rgb;
}

struct GroundOut {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
    @location(1) color: vec4f,
}
@vertex fn ground(@location(0) xyz: vec4f,@location(1) color: vec4f) -> GroundOut {
    return GroundOut(cam.vp * xyz, xyz.xyz, color);
}
@fragment fn ground_light(i: GroundOut) -> @location(0) vec4f {
    let incident = illumination(i.world,vec3f(0.,1.,0.));
    let sky = pow(i.color.xyz,vec3f(2.2)) * cam.counts.y;
    return vec4f(exposed(sky + incident * vec3f(.38,.36,.34)),1.);
}

struct HazeOut {
    @builtin(position) pos: vec4f,
    @location(0) world: vec3f,
    @location(1) color: vec4f,
    @location(2) @interpolate(flat) slot: u32,
}
@vertex fn volume(@location(0) xyz: vec4f,@location(1) color: vec4f) -> HazeOut {
    return HazeOut(cam.vp * vec4f(xyz.xyz,1.),xyz.xyz,color,u32(xyz.w));
}
@fragment fn haze(i: HazeOut) -> @location(0) vec4f {
    var power = i.color.w;
    if (i.slot > 0u) {
        let j = i.slot - 1u;
        let clip = cam.spots[j].vp * vec4f(i.world,1.);
        if (clip.z > 0.) {
            power *= visibility(clip.xyz / clip.w,cam.spots[j].tile);
        }
    }
    return vec4f(i.color.xyz,power);
}

@vertex fn clear_tile(@builtin(vertex_index) idx:u32) -> @builtin(position) vec4f {
    let points = array<vec2f,3>(vec2f(-1.,-1.), vec2f(3.,-1.), vec2f(-1.,3.));
    return vec4f(points[idx],1.,1.);
}
