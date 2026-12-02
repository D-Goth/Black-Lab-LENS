struct Item {
    rect: vec4<f32>,
    canvas: vec4<f32>,
    uv: vec4<f32>,
    misc: vec4<f32>,
    color_fx: vec4<f32>,
    chroma: vec4<f32>,
    look: vec4<f32>,
    look2: vec4<f32>,
    slices: vec4<f32>,
    slices2: vec4<f32>,
    slices3: vec4<f32>,
    glitch: vec4<f32>,
    glitch2: vec4<f32>,
    flags: vec4<f32>,
    flags2: vec4<f32>,
    pad: vec4<f32>,
    order: vec4<f32>,
    sharp: vec4<f32>,
};

@group(0) @binding(0) var<uniform> it: Item;
@group(0) @binding(1) var tex: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VOut {
    var corners = array<vec2<f32>, 6>(
        vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(0.0, 1.0),
        vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(1.0, 1.0)
    );
    let c = corners[i];
    let size = it.rect.zw;
    let center = it.rect.xy + size * 0.5;
    let a = radians(it.misc.x);
    let d = (c - vec2(0.5)) * size;
    let r = vec2(d.x * cos(a) - d.y * sin(a), d.x * sin(a) + d.y * cos(a));
    let px = center + r;
    let ndc = vec2(px.x / it.canvas.x * 2.0 - 1.0, 1.0 - px.y / it.canvas.y * 2.0);
    var o: VOut;
    o.pos = vec4(ndc, 0.0, 1.0);
    o.local = c;
    return o;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

fn rgb2hsv(c: vec3<f32>) -> vec3<f32> {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    let d = mx - mn;
    var h = 0.0;
    if (d > 1e-5) {
        if (mx == c.r) { h = (c.g - c.b) / d; }
        else if (mx == c.g) { h = 2.0 + (c.b - c.r) / d; }
        else { h = 4.0 + (c.r - c.g) / d; }
        h = fract(h / 6.0 + 1.0);
    }
    var s = 0.0;
    if (mx > 1e-5) { s = d / mx; }
    return vec3(h, s, mx);
}

fn apply_look(c: vec3<f32>, id: i32, strength: f32) -> vec3<f32> {
    let l = luma(c);
    var o = c;
    switch id {
        case 1: { o = vec3(c.r * 1.08 + 0.05, c.g * 0.98 + 0.03, c.b * 0.82 + 0.02); o = mix(o, vec3(l), 0.15); }
        case 2: { o = vec3((l - 0.5) * 1.2 + 0.5); }
        case 3: { o = vec3(l * 1.07, l * 0.86, l * 0.62) + vec3(0.04, 0.02, 0.0); }
        case 4: { o = mix(vec3(0.0, 0.32, 0.4), vec3(1.0, 0.62, 0.3), smoothstep(0.1, 0.9, l)) * 0.55 + c * 0.6; }
        case 5: { o = vec3(c.r * 1.1 + 0.1 * c.b, c.g * 0.75, c.b * 1.25 + 0.08) ; }
        case 6: { o = mix(vec3(0.16, 0.05, 0.38), vec3(1.0, 0.45, 0.55), l); }
        case 7: { o = vec3(c.r * 1.05, c.g * 0.95 + 0.03, c.b * 0.9 + 0.06); o = mix(o, vec3(l), 0.25); }
        case 8: { o = mix(c, vec3(1.0), 0.25) * vec3(1.02, 0.97, 1.04); }
        case 9: { o = vec3(c.r * 0.85, c.g * 0.97, c.b * 1.15 + 0.05); }
        case 10: { o = pow(c, vec3(1.3)) * vec3(1.15, 0.7, 1.35) + vec3(0.05, 0.0, 0.08); }
        case 11: { o = vec3(clamp(c.g * 1.6, 0.0, 1.0), c.r * 0.6, c.b * 0.9); }
        default: { o = c; }
    }
    return mix(c, clamp(o, vec3(0.0), vec3(1.0)), strength);
}

fn sample(uv: vec2<f32>) -> vec4<f32> {
    let base = textureSampleLevel(tex, samp, uv, 0.0);
    if (it.sharp.y < 0.5) {
        return base;
    }
    let texel = 1.0 / vec2<f32>(textureDimensions(tex));
    let n = textureSampleLevel(tex, samp, uv + vec2(texel.x, 0.0), 0.0)
        + textureSampleLevel(tex, samp, uv - vec2(texel.x, 0.0), 0.0)
        + textureSampleLevel(tex, samp, uv + vec2(0.0, texel.y), 0.0)
        + textureSampleLevel(tex, samp, uv - vec2(0.0, texel.y), 0.0);
    let k = it.sharp.x;
    return vec4(base.rgb + (base.rgb * 4.0 - n.rgb) * k, base.a);
}

fn band_look(band: f32, count: f32, seed: f32) -> f32 {
    let mode = i32(it.slices3.y + 0.5);
    if (mode == 0) { return 1.0; }
    if (mode == 1) { return select(0.0, 1.0, (i32(band) % 2) == 1); }
    if (mode == 2) { return select(0.0, 1.0, hash(vec2(band, seed)) > 0.5); }
    return band / max(count - 1.0, 1.0);
}

@fragment
fn fs(v: VOut) -> @location(0) vec4<f32> {
    var local = v.local;
    if (it.misc.y > 0.5) { local.x = 1.0 - local.x; }
    if (it.misc.z > 0.5) { local.y = 1.0 - local.y; }
    let time = it.canvas.z;
    var band_weight = -1.0;

    if (it.flags2.y > 0.5) {
        local = fract(local + it.pad.xy * time / max(it.rect.zw, vec2(1.0)));
    }

    if (it.flags.w > 0.5) {
        let count = max(floor(it.slices.x), 1.0);
        let vertical = it.slices.y > 0.5;
        let motion = i32(it.slices.z + 0.5);
        let speed = it.slices.w;
        let offset = it.slices2.x;
        let randomness = it.slices2.y * 0.01;
        let seed = it.slices2.z;
        let gap = it.slices3.w;
        let along = select(local.y, local.x, vertical);
        var edge = along * count;
        let jitter = (hash(vec2(floor(edge), seed)) - 0.5) * randomness;
        edge = edge + jitter;
        let band = clamp(floor(edge), 0.0, count - 1.0);
        let inside = fract(edge);
        let axis_len = select(it.rect.w, it.rect.z, vertical);
        let gap_frac = gap / max(axis_len / count, 1.0);
        if (gap > 0.0 && (inside < gap_frac * 0.5 || inside > 1.0 - gap_frac * 0.5)) {
            discard;
        }
        var dir = 0.0;
        if (motion == 1) { dir = 1.0; }
        else if (motion == 2) { dir = -1.0; }
        else if (motion == 3) { dir = select(-1.0, 1.0, (i32(band) % 2) == 0); }
        let cross_len = max(select(it.rect.z, it.rect.w, vertical), 1.0);
        let fixed = (hash(vec2(band, seed + 3.0)) - 0.5) * 2.0 * offset;
        let wrap = it.slices2.w < 0.5;
        var shift = fixed + dir * time * speed;
        if (!wrap && motion != 0) {
            let amp = max(offset, 1.0);
            let tri = 1.0 - abs(fract(time * speed / amp * 0.25) * 4.0 - 2.0);
            shift = dir * amp * tri;
        }
        let du = shift / cross_len;
        if (vertical) {
            local.y = local.y + du;
            if (wrap) { local.y = fract(local.y); }
        } else {
            local.x = local.x + du;
            if (wrap) { local.x = fract(local.x); }
        }
        if (local.x < 0.0 || local.x > 1.0 || local.y < 0.0 || local.y > 1.0) { discard; }
        band_weight = band_look(band, count, seed);
    }

    if (it.flags2.x > 0.5) {
        let intensity = it.glitch.x * 0.01;
        let freq = max(it.glitch.y, 0.0);
        let block = max(it.glitch.z, 2.0);
        let rgb = it.glitch.w;
        let step = floor(time * freq);
        let row = floor(local.y * it.rect.w / block);
        let r = hash(vec2(row, step + it.glitch2.z));
        if (r < intensity * 0.5) {
            local.x = local.x + (hash(vec2(row + 1.0, step)) - 0.5) * intensity * 0.3;
        }
        let shift = rgb / max(it.rect.z, 1.0) * select(0.0, 1.0, r < intensity);
        let uv0 = mix(it.uv.xy, it.uv.zw, local);
        let base = sample(uv0);
        let rs = textureSampleLevel(tex, samp, mix(it.uv.xy, it.uv.zw, local + vec2(shift, 0.0)), 0.0).r;
        let bs = textureSampleLevel(tex, samp, mix(it.uv.xy, it.uv.zw, local - vec2(shift, 0.0)), 0.0).b;
        var col = vec4(rs, base.g, bs, base.a);
        let noise = (hash(local * 997.0 + vec2(time)) - 0.5) * it.glitch2.x * 0.01;
        col = vec4(col.rgb + vec3(noise), col.a);
        if (it.glitch2.y > 0.0 && (i32(v.pos.y) % 3) == 0) {
            col = vec4(col.rgb * (1.0 - it.glitch2.y * 0.006), col.a);
        }
        return finish(col, v, local, band_weight);
    }

    let uvs = mix(it.uv.xy, it.uv.zw, local);
    let col = sample(uvs);
    return finish(col, v, local, band_weight);
}

fn finish(input: vec4<f32>, v: VOut, local: vec2<f32>, band_weight: f32) -> vec4<f32> {
    var c = clamp(input.rgb, vec3(0.0), vec3(1.0));
    var a = input.a;

    for (var step = 0; step < 3; step = step + 1) {
        if (it.flags.y > 0.5 && i32(it.order.x + 0.5) == step) {
            let key = it.chroma.x / 360.0;
            let hsv = rgb2hsv(c);
            var dh = abs(hsv.x - key);
            dh = min(dh, 1.0 - dh);
            let dist = dh * 2.0 + (1.0 - hsv.y) * 0.5;
            let sim = it.chroma.y / 1000.0;
            let smooth_w = max(it.chroma.z / 1000.0, 0.001);
            let keep = smoothstep(sim, sim + smooth_w, dist);
            a = a * keep;
            let spill = it.chroma.w / 1000.0 * (1.0 - keep);
            c = mix(c, vec3(luma(c)), clamp(spill, 0.0, 1.0));
        }
        if (it.flags.x > 0.5 && i32(it.order.y + 0.5) == step) {
            c = c + vec3(it.color_fx.x);
            c = (c - vec3(0.5)) * (1.0 + it.color_fx.y) + vec3(0.5);
            c = mix(vec3(luma(c)), c, 1.0 + it.color_fx.z);
            c = pow(clamp(c, vec3(0.0), vec3(1.0)), vec3(exp2(-it.color_fx.w)));
        }
        if (it.flags.z > 0.5 && i32(it.order.z + 0.5) == step) {
            let id = i32(it.look.x + 0.5);
            c = apply_look(c, id, it.look.y * 0.01);
            let warm = it.look2.y * 0.01;
            c = c + vec3(warm * 0.08, 0.0, -warm * 0.08);
            c = mix(c, vec3(0.5) + (c - vec3(0.5)) * 0.7 + vec3(0.08), it.look.w * 0.01);
            let dv = distance(local, vec2(0.5)) * 1.414;
            c = c * (1.0 - it.look.z * 0.01 * smoothstep(0.4, 1.0, dv));
            let g = (hash(local * 1013.0 + vec2(it.canvas.z * 31.0)) - 0.5) * it.look2.x * 0.0025;
            c = c + vec3(g);
        }
    }

    if (band_weight >= 0.0) {
        let id = i32(it.slices3.x + 0.5);
        if (id > 0) {
            c = apply_look(c, id, it.slices3.z * 0.01 * band_weight);
        }
    }

    a = a * it.misc.w;
    c = clamp(c, vec3(0.0), vec3(1.0));
    return vec4(c * a, a);
}
