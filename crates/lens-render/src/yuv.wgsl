struct Plane {
    size: vec4<u32>,
};

@group(0) @binding(0) var<uniform> plane: Plane;
@group(0) @binding(1) var data: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    var p = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(p[i], 0.0, 1.0);
}

fn byte_at(index: u32) -> f32 {
    let w = plane.size.x;
    return textureLoad(data, vec2<i32>(i32(index % w), i32(index / w)), 0).r;
}

@fragment
fn fs(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let w = plane.size.x;
    let h = plane.size.y;
    let x = u32(pos.x);
    let y = u32(pos.y);
    let cw = w / 2u;
    let ci = (y / 2u) * cw + x / 2u;
    let luma = byte_at(y * w + x);
    let cb = byte_at(w * h + ci);
    let cr = byte_at(w * h + (w * h) / 4u + ci);
    let yy = (luma - 16.0 / 255.0) * (255.0 / 219.0);
    let u = (cb - 128.0 / 255.0) * (255.0 / 224.0);
    let v = (cr - 128.0 / 255.0) * (255.0 / 224.0);
    let rgb = vec3(
        yy + 1.5748 * v,
        yy - 0.1873 * u - 0.4681 * v,
        yy + 1.8556 * u,
    );
    return vec4(clamp(rgb, vec3(0.0), vec3(1.0)), 1.0);
}
