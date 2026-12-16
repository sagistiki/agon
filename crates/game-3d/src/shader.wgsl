// One light from above and to the side, a soft sky, and the light's own depth picture for
// shadows. No perspective: the direction to the viewer is the same everywhere.

struct Globals {
    view_proj: mat4x4<f32>,
    light_proj: mat4x4<f32>,
    to_light: vec4<f32>,
    to_viewer: vec4<f32>,
    sky: vec4<f32>,
    floor_light: vec4<f32>,
    sun: vec4<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(0) @binding(1) var shadow_map: texture_depth_2d;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;

struct VertexIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) m0: vec4<f32>,
    @location(3) m1: vec4<f32>,
    @location(4) m2: vec4<f32>,
    @location(5) m3: vec4<f32>,
    @location(6) colour: vec4<f32>,
    @location(7) look: vec4<f32>,
};

struct VertexOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) colour: vec4<f32>,
    @location(3) look: vec4<f32>,
    @location(4) local: vec3<f32>,
};

@vertex
fn vertex(in: VertexIn) -> VertexOut {
    let model = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    let world = model * vec4<f32>(in.position, 1.0);
    var out: VertexOut;
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = (model * vec4<f32>(in.normal, 0.0)).xyz;
    out.colour = in.colour;
    out.look = in.look;
    out.local = in.position;
    return out;
}

@vertex
fn shadow_vertex(in: VertexIn) -> @builtin(position) vec4<f32> {
    let model = mat4x4<f32>(in.m0, in.m1, in.m2, in.m3);
    return globals.light_proj * model * vec4<f32>(in.position, 1.0);
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

// How much of the sun reaches a point: nine looks at the light's depth picture.
fn lit(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let p = globals.light_proj * vec4<f32>(world + normal * 0.02, 1.0);
    let uv = vec2<f32>(p.x * 0.5 + 0.5, 0.5 - p.y * 0.5);
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;
    }
    let texel = 1.0 / 2048.0;
    var sum = 0.0;
    for (var x = -1; x <= 1; x++) {
        for (var y = -1; y <= 1; y++) {
            sum += textureSampleCompareLevel(
                shadow_map, shadow_sampler,
                uv + vec2<f32>(f32(x), f32(y)) * texel * 2.4, p.z - 0.0018);
        }
    }
    return sum / 9.0;
}

// The picture is handed to an interface that reads colours as the screen shows them, so the
// light worked out here is written in that encoding.
fn screen(c: vec3<f32>) -> vec3<f32> {
    let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
    let low = x * 12.92;
    let high = 1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(high, low, x <= vec3<f32>(0.0031308));
}

@fragment
fn fragment(in: VertexOut) -> @location(0) vec4<f32> {
    let kind = in.look.x;
    let n = normalize(in.normal);
    let l = globals.to_light.xyz;
    let v = globals.to_viewer.xyz;
    let sun = lit(in.world, n);

    // The table under the board is not drawn: only the shadow that falls on it.
    if (kind > 2.5) {
        let far = smoothstep(0.55, 1.0, length(in.local.xz) * 2.0);
        let shade = (1.0 - sun) * 0.26 * (1.0 - far);
        return vec4<f32>(0.0, 0.0, 0.0, shade);
    }
    // A flat mark on a square (the last move, a place to go): its own colour, barely lit.
    if (kind > 1.5) {
        return vec4<f32>(screen(in.colour.rgb * (0.82 + 0.18 * sun)), 1.0);
    }

    var albedo = in.colour.rgb;
    if (kind > 0.5) {
        // Wood: long grain along x, a little wander.
        let g = in.world.xz * vec2<f32>(1.4, 9.0);
        let grain = noise(g + noise(g * 0.35) * 2.5) * 0.6 + noise(g * vec2<f32>(4.0, 1.0)) * 0.4;
        albedo = albedo * (0.86 + 0.26 * grain);
    }
    let rough = clamp(in.colour.a, 0.05, 1.0);
    let ndl = max(dot(n, l), 0.0);
    let sky = mix(globals.floor_light.rgb, globals.sky.rgb, n.y * 0.5 + 0.5);
    let h = normalize(l + v);
    let shine = pow(max(dot(n, h), 0.0), mix(180.0, 12.0, rough)) * (1.0 - rough) * in.look.y;
    let rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * 0.10 * in.look.y;
    let colour = albedo * (sky + globals.sun.rgb * ndl * sun)
        + globals.sun.rgb * shine * sun * 1.2
        + sky * rim;
    return vec4<f32>(screen(colour), 1.0);
}
