struct Dest {
    size: vec4<f32>,
};

@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
@group(0) @binding(2) var<uniform> dest: Dest;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(p[i], 0.0, 1.0);
}

const KR: f32 = 0.2126;
const KG: f32 = 0.7152;
const KB: f32 = 0.0722;

@fragment
fn fs_y(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(src, vec2<i32>(pos.xy), 0).rgb;
    let y = dot(c, vec3(KR, KG, KB));
    return vec4(16.0 / 255.0 + y * 219.0 / 255.0, 0.0, 0.0, 1.0);
}

@fragment
fn fs_uv(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let full = vec2<f32>(textureDimensions(src));
    let c = textureSampleLevel(src, smp, pos.xy * 2.0 / full, 0.0).rgb;
    let y = dot(c, vec3(KR, KG, KB));
    let cb = (c.b - y) / 1.8556;
    let cr = (c.r - y) / 1.5748;
    return vec4(128.0 / 255.0 + cb * 224.0 / 255.0, 128.0 / 255.0 + cr * 224.0 / 255.0, 0.0, 1.0);
}

@fragment
fn fs_down(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let d = dest.size.xy;
    var c = vec3(0.0);
    c += textureSampleLevel(src, smp, (pos.xy + vec2(-0.25, -0.25)) / d, 0.0).rgb;
    c += textureSampleLevel(src, smp, (pos.xy + vec2(0.25, -0.25)) / d, 0.0).rgb;
    c += textureSampleLevel(src, smp, (pos.xy + vec2(-0.25, 0.25)) / d, 0.0).rgb;
    c += textureSampleLevel(src, smp, (pos.xy + vec2(0.25, 0.25)) / d, 0.0).rgb;
    return vec4(c * 0.25, 1.0);
}
