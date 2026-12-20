// GLSL shaders (OpenGL 3.1 core, GLSL 140). Scene is rendered in HDR, then post-processed.

pub const BLOCK_VS: &str = r#"#version 140
in vec3 in_pos;
in vec2 in_uv;
in vec4 in_l0;   // sky, ao, flags, face
in vec3 in_l1;   // block light rgb
uniform mat4 mvp;
uniform mat4 light_vp;
uniform vec4 cam;     // xyz camera, w time
uniform vec4 sun;     // xyz sun dir, w daylight
uniform vec4 ldir;    // xyz main light dir (sun or moon), w shadows on
uniform vec4 lcol;    // rgb main light colour, w ambient strength
uniform vec4 fogc;    // rgb fog colour, a fog end
uniform vec4 misc;    // x fog start, y underwater, z cave darkness, w held mode
uniform vec4 hand;    // xyz hand light pos, w strength
uniform vec4 handc;   // rgb hand light colour
uniform vec4 org;     // xyz: where the drawing is centred (far-off places like the Aether stay precise)
out vec2 v_uv;
out vec4 v_l0;
out vec3 v_l1;
out vec3 v_wpos;
out vec4 v_spos;
out float v_dist;

vec3 faceN(int f) {
    if (f == 0) return vec3(1.0, 0.0, 0.0);
    if (f == 1) return vec3(-1.0, 0.0, 0.0);
    if (f == 2) return vec3(0.0, 1.0, 0.0);
    if (f == 3) return vec3(0.0, -1.0, 0.0);
    if (f == 4) return vec3(0.0, 0.0, 1.0);
    if (f == 5) return vec3(0.0, 0.0, -1.0);
    return vec3(0.0, 1.0, 0.0);
}

void main() {
    vec3 p = in_pos - org.xyz;
    int fl = int(in_l0.z + 0.5);
    if ((fl & 1) != 0) {
        float t = cam.w;
        float wind = sin(t * 0.35 + p.x * 0.02) * 0.5 + 0.8;
        p.x += sin(t * 1.9 + p.z * 0.7 + p.y * 0.4) * 0.05 * wind;
        p.z += cos(t * 1.5 + p.x * 0.6 + p.y * 0.3) * 0.05 * wind;
        p.y += sin(t * 2.3 + p.x * 0.9 + p.z * 0.8) * 0.018;
    }
    gl_Position = mvp * vec4(p, 1.0);
    v_uv = in_uv;
    v_l0 = in_l0;
    v_l1 = in_l1;
    v_wpos = p;
    vec3 n = faceN(int(in_l0.w + 0.5));
    v_spos = light_vp * vec4(p + n * 0.045, 1.0);
    v_dist = length(p - cam.xyz);
}
"#;

pub const BLOCK_FS: &str = r#"#version 140
in vec2 v_uv;
in vec4 v_l0;
in vec3 v_l1;
in vec3 v_wpos;
in vec4 v_spos;
in float v_dist;
uniform sampler2D tex;
uniform sampler2D avgtex;
uniform sampler2D shadowmap;
uniform vec4 cam;
uniform vec4 sun;
uniform vec4 ldir;
uniform vec4 lcol;
uniform vec4 fogc;
uniform vec4 misc;
uniform vec4 hand;
uniform vec4 handc;
out vec4 frag;

vec3 faceN(int f) {
    if (f == 0) return vec3(1.0, 0.0, 0.0);
    if (f == 1) return vec3(-1.0, 0.0, 0.0);
    if (f == 2) return vec3(0.0, 1.0, 0.0);
    if (f == 3) return vec3(0.0, -1.0, 0.0);
    if (f == 4) return vec3(0.0, 0.0, 1.0);
    if (f == 5) return vec3(0.0, 0.0, -1.0);
    return vec3(0.0, 1.0, 0.0);
}
float h3(vec3 p) { return fract(sin(dot(p, vec3(12.9898, 78.233, 37.719))) * 43758.5453); }
float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = h3(vec3(i, 0.0)), b = h3(vec3(i + vec2(1.0, 0.0), 0.0));
    float c = h3(vec3(i + vec2(0.0, 1.0), 0.0)), d = h3(vec3(i + vec2(1.0, 1.0), 0.0));
    return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
float lumT(vec2 uv) { return dot(texture(tex, uv).rgb, vec3(0.3, 0.55, 0.15)); }
float unpackD(vec4 c) { return dot(c, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 1.0 / 16581375.0)); }

float shadowAt(vec4 sp) {
    vec3 p = sp.xyz / sp.w * 0.5 + 0.5;
    if (p.x <= 0.002 || p.y <= 0.002 || p.x >= 0.998 || p.y >= 0.998 || p.z >= 1.0) return 1.0;
    vec2 ts = 1.0 / vec2(textureSize(shadowmap, 0));
    float bias = 0.0012;
    float s = 0.0;
    // rotated 8-tap poisson + centre
    vec2 off[9] = vec2[](vec2(0.0, 0.0), vec2(-0.94, -0.40), vec2(0.95, -0.77), vec2(-0.09, -0.93), vec2(0.34, 0.29),
                         vec2(-0.91, 0.46), vec2(-0.20, 0.74), vec2(0.78, 0.15), vec2(0.45, -0.95));
    for (int i = 0; i < 9; i++) {
        float d = unpackD(texture(shadowmap, p.xy + off[i] * ts * 1.4));
        s += (p.z - bias > d) ? 0.0 : 1.0;
    }
    s /= 9.0;
    // fade out at the border of the shadow area
    vec2 e = min(p.xy, 1.0 - p.xy);
    float fade = smoothstep(0.0, 0.06, min(e.x, e.y));
    return mix(1.0, s, fade);
}

void main() {
    vec2 uv = v_uv;
    if ((int(v_l0.z + 0.5) & 128) != 0) {
        // flames: step through four frames, each fire block at its own pace
        vec2 cell = floor(v_wpos.xz);
        float ph = fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.5453);
        float fr = floor(mod(cam.w * (8.0 + ph * 3.0) + ph * 4.0, 4.0));
        uv.x += fr / 16.0;
    }
    vec4 c = texture(tex, uv);
    if (c.a < 0.5) discard;
    vec2 fw = fwidth(uv) * 256.0;
    float lod = clamp(max(fw.x, fw.y) - 0.8, 0.0, 1.0);
    c.rgb = mix(c.rgb, texture(avgtex, uv).rgb, lod * 0.8);
    vec3 albedo = pow(c.rgb, vec3(2.2));   // to linear
    if ((int(v_l0.z + 0.5) & 66) == 0) {
        // break up repetition: each block slightly different, plus large lush / dry patches on vegetation
        vec3 cell = floor(v_wpos - faceN(int(v_l0.w + 0.5)) * 0.01);
        albedo *= 0.9 + 0.16 * h3(cell);
        if (c.g > c.r * 1.05 && c.g > c.b * 1.15) {
            float m = vnoise(v_wpos.xz * 0.045) * 0.65 + vnoise(v_wpos.xz * 0.17) * 0.35;
            albedo *= mix(vec3(0.7, 0.86, 0.78), vec3(1.18, 1.05, 0.7), smoothstep(0.2, 0.85, m));
        }
    }

    int fl = int(v_l0.z + 0.5);
    int face = int(v_l0.w + 0.5);
    vec3 N = faceN(face);

    // ---- surface relief from the painted texture (bump + cavity), fades out with distance
    vec3 Np = N;
    float cavity = 1.0;
    if (face < 6 && lod < 0.95 && (fl & 2) == 0) {
        float ts = 1.0 / float(textureSize(tex, 0).x);
        vec2 lo = v_uv - vec2(ts);
        vec2 hi = v_uv + vec2(ts);
        if ((fl & 64) == 0) {
            // stay inside the 16x16 tile of the block atlas
            vec2 tile = floor(v_uv * 16.0) / 16.0;
            lo = max(lo, tile + vec2(ts * 0.5));
            hi = min(hi, tile + vec2(1.0 / 16.0 - ts * 0.5));
        }
        float h0 = dot(c.rgb, vec3(0.3, 0.55, 0.15));
        float hl = lumT(vec2(lo.x, v_uv.y)), hr = lumT(vec2(hi.x, v_uv.y));
        float hu = lumT(vec2(v_uv.x, lo.y)), hd = lumT(vec2(v_uv.x, hi.y));
        vec2 g = vec2(hr - hl, hd - hu);
        // cotangent frame from screen derivatives (works for any face / rotated models)
        vec3 dp1 = dFdx(v_wpos), dp2 = dFdy(v_wpos);
        vec2 du1 = dFdx(v_uv), du2 = dFdy(v_uv);
        vec3 dp2p = cross(dp2, N), dp1p = cross(N, dp1);
        vec3 T = dp2p * du1.x + dp1p * du2.x;
        vec3 B = dp2p * du1.y + dp1p * du2.y;
        float im = inversesqrt(max(max(dot(T, T), dot(B, B)), 1e-12));
        float k = (fl & 1) != 0 ? 0.7 : 1.9;
        Np = normalize(N - (T * g.x + B * g.y) * im * k * (1.0 - lod));
        float avgL = dot(texture(avgtex, v_uv).rgb, vec3(0.3, 0.55, 0.15));
        if ((fl & 64) != 0) avgL = h0;
        cavity = mix(1.0, clamp(0.62 + 0.38 * h0 / max(avgL, 0.04), 0.6, 1.12), 1.0 - lod);
    }
    float sky = v_l0.x;
    float ao = v_l0.y;
    vec3 L = normalize(ldir.xyz);
    float t = cam.w;

    float ndl;
    if (face == 6) ndl = 0.55 + 0.45 * max(L.y, 0.0);
    else ndl = max(dot(Np, L), 0.0) * smoothstep(-0.05, 0.15, dot(N, L));
    if ((fl & 8) != 0) ndl = max(ndl, 0.45);              // foliage lets light through

    float sh = ldir.w > 0.5 ? shadowAt(v_spos) : 1.0;
    float skyVis = smoothstep(0.45, 0.95, sky);
    vec3 direct = lcol.rgb * ndl * sh * skyVis;

    float day = sun.w;
    vec3 ambSky = mix(vec3(0.03, 0.04, 0.08), vec3(0.30, 0.38, 0.55), day) * lcol.w;
    // hemispheric sky light: up-facing surfaces see more sky than walls and undersides
    float hemi = 0.5 + 0.5 * Np.y;
    vec3 amb = ambSky * pow(sky, 1.8) * (0.62 + 0.38 * hemi);
    // bounce light from the ground on downward faces
    amb += vec3(0.05, 0.045, 0.03) * day * pow(sky, 2.0) * (face == 3 ? 1.0 : 0.3);

    float flick = 0.93 + 0.07 * sin(t * 11.0 + v_wpos.x * 2.7 + v_wpos.z * 1.9) * sin(t * 6.3 + v_wpos.y * 3.1);
    vec3 blk = pow(v_l1, vec3(2.3)) * 2.6 * flick;

    vec3 hl = vec3(0.0);
    if (hand.w > 0.0) {
        float d = length(v_wpos - hand.xyz);
        float a = clamp(1.0 - d / 10.0, 0.0, 1.0);
        hl = handc.rgb * a * a * hand.w * (0.92 + 0.08 * sin(t * 13.0));
    }

    vec3 light = (amb + blk + hl) * ao * cavity + direct * (0.55 + 0.45 * ao) * mix(1.0, cavity, 0.5);
    light += vec3(0.010, 0.010, 0.016);  // never fully black
    vec3 col = albedo * light;
    // a hint of rough, dielectric sheen at grazing angles (stone, wood, skin) instead of a flat matte
    vec3 Vv = normalize(cam.xyz - v_wpos);
    float fres = pow(1.0 - max(dot(Np, Vv), 0.0), 5.0);
    col += amb * fres * 0.08 * cavity;

    if ((fl & 2) != 0) {
        float lum = dot(c.rgb, vec3(0.3, 0.5, 0.2));
        float pulse = 0.9 + 0.1 * sin(t * 2.0 + v_wpos.x * 0.7 + v_wpos.z * 0.5);
        float m = smoothstep(0.25, 0.75, lum);
        if ((fl & 16) != 0) {
            // lava: flowing bright veins
            float f = sin(v_wpos.x * 1.7 + t * 0.6) * sin(v_wpos.z * 1.3 - t * 0.4) * 0.5 + 0.5;
            m = 0.6 + 0.4 * f;
            col = albedo * (2.2 + 1.5 * f);
        }
        col = mix(col, albedo * 2.6 * pulse, m);
    }

    // fog with sun scattering
    vec3 V = normalize(v_wpos - cam.xyz);
    float scatter = pow(max(dot(V, normalize(sun.xyz)), 0.0), 8.0) * day;
    vec3 fogCol = fogc.rgb + vec3(1.0, 0.7, 0.4) * scatter * 0.35 * (1.0 - misc.y);
    float fs = misc.x;
    float fe = fogc.a;
    float fog = clamp((v_dist - fs) / max(fe - fs, 1.0), 0.0, 1.0);
    fog = fog * fog * (3.0 - 2.0 * fog);
    // low-lying valley mist in the morning
    float mist = exp(-max(v_wpos.y - 68.0, 0.0) * 0.12) * clamp(v_dist / 90.0, 0.0, 1.0) * 0.12 * (1.0 - misc.y) * (1.0 - misc.z);
    fog = clamp(fog + mist, 0.0, 1.0);
    col = mix(col, fogCol, fog);
    frag = vec4(col, 1.0);
}
"#;

pub const SHADOW_VS: &str = r#"#version 140
in vec3 in_pos;
in vec2 in_uv;
in vec4 in_l0;
in vec3 in_l1;
uniform mat4 light_vp;
uniform vec4 cam;
uniform vec4 org;
out vec2 v_uv;
void main() {
    vec3 p = in_pos - org.xyz;
    int fl = int(in_l0.z + 0.5);
    if ((fl & 1) != 0) {
        float t = cam.w;
        float wind = sin(t * 0.35 + p.x * 0.02) * 0.5 + 0.8;
        p.x += sin(t * 1.9 + p.z * 0.7 + p.y * 0.4) * 0.05 * wind;
        p.z += cos(t * 1.5 + p.x * 0.6 + p.y * 0.3) * 0.05 * wind;
    }
    gl_Position = light_vp * vec4(p, 1.0);
    v_uv = in_uv;
}
"#;

pub const SHADOW_FS: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D tex;
out vec4 frag;
void main() {
    if (texture(tex, v_uv).a < 0.5) discard;
    float z = gl_FragCoord.z;
    vec4 enc = fract(z * vec4(1.0, 255.0, 65025.0, 16581375.0));
    enc -= enc.yzww * vec4(1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0);
    frag = enc;
}
"#;

pub const WATER_VS: &str = r#"#version 140
in vec3 in_pos;
in vec2 in_uv;
in vec4 in_l0;
in vec3 in_l1;
uniform mat4 mvp;
uniform vec4 cam;
uniform vec4 sun;
uniform vec4 fogc;
uniform vec4 misc;
uniform vec4 skyz;
uniform vec4 lcol;
uniform vec4 org;
out vec3 v_wpos;
out vec4 v_l0;
out vec3 v_l1;
out float v_dist;
void main() {
    vec3 p = in_pos - org.xyz;
    int f = int(in_l0.z + 0.5);
    if ((f & 4) != 0) {
        float t = cam.w;
        p.y += (sin(t * 1.4 + p.x * 0.9) + cos(t * 1.1 + p.z * 0.8)) * 0.035 - 0.03;
    }
    gl_Position = mvp * vec4(p, 1.0);
    v_wpos = p;
    v_l0 = in_l0;
    v_l1 = in_l1;
    v_dist = length(p - cam.xyz);
}
"#;

pub const WATER_FS: &str = r#"#version 140
in vec3 v_wpos;
in vec4 v_l0;
in vec3 v_l1;
in float v_dist;
uniform vec4 cam;
uniform vec4 sun;
uniform vec4 fogc;
uniform vec4 misc;
uniform vec4 skyz;
uniform vec4 lcol;
out vec4 frag;

float h(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float vn(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h(i), h(i + vec2(1, 0)), f.x), mix(h(i + vec2(0, 1)), h(i + vec2(1, 1)), f.x), f.y);
}
float wav(vec2 p, float t) { return vn(p * 0.9 + t * 0.35) + 0.5 * vn(p * 2.1 - t * 0.5) + 0.25 * vn(p * 4.3 + vec2(t * 0.7, -t * 0.3)); }
void main() {
    float t = cam.w;
    vec2 p = v_wpos.xz;
    float e = 0.12;
    float n0 = wav(p, t);
    float nx = wav(p + vec2(e, 0.0), t);
    float nz = wav(p + vec2(0.0, e), t);
    vec3 N = normalize(vec3((n0 - nx) * 1.1, 1.0, (n0 - nz) * 1.1));
    vec3 V = normalize(cam.xyz - v_wpos);
    if (V.y < 0.0) N.y = -N.y;
    float fres = 0.04 + 0.96 * pow(1.0 - clamp(abs(dot(N, V)), 0.0, 1.0), 5.0);
    float day = sun.w;
    float sky = v_l0.x;
    vec3 blk = pow(v_l1, vec3(1.9)) * 3.0;
    vec3 deep = mix(vec3(0.004, 0.012, 0.03), vec3(0.02, 0.11, 0.22), day);
    vec3 col = deep * (pow(sky, 1.5) + 0.1) + blk * vec3(0.05, 0.15, 0.2);
    vec3 refl = mix(fogc.rgb, skyz.rgb, 0.6) * pow(sky, 1.2);
    col = mix(col, refl, fres);
    vec3 R = reflect(-V, N);
    vec3 S = normalize(sun.xyz);
    float spec = pow(max(dot(R, S), 0.0), 400.0) * step(0.0, S.y);
    col += lcol.rgb * spec * 12.0 * smoothstep(0.5, 1.0, sky);
    float moon = pow(max(dot(R, -S), 0.0), 300.0) * step(0.0, -S.y);
    col += vec3(0.5, 0.6, 1.0) * moon * 2.0 * sky;
    float foam = smoothstep(0.8, 0.95, vn(p * 3.0 + t * 0.6)) * 0.05;
    col += foam * day;
    float alpha = mix(0.7, 0.95, fres);
    float fs = misc.x;
    float fe = fogc.a;
    float fog = clamp((v_dist - fs) / max(fe - fs, 1.0), 0.0, 1.0);
    fog = fog * fog * (3.0 - 2.0 * fog);
    col = mix(col, fogc.rgb, fog);
    alpha = mix(alpha, 1.0, fog);
    if (misc.y > 0.5) alpha = 0.6;
    frag = vec4(col, alpha);
}
"#;

pub const SKY_VS: &str = r#"#version 140
in vec2 in_pos;
out vec2 v_ndc;
void main() {
    v_ndc = in_pos;
    gl_Position = vec4(in_pos, 0.9999, 1.0);
}
"#;

pub const SKY_FS: &str = r#"#version 140
in vec2 v_ndc;
uniform mat4 inv_vp;
uniform vec4 cam;
uniform vec4 sun;
uniform vec4 hor;
uniform vec4 zen;
out vec4 frag;

float h2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float h3(vec3 p) { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453); }
float vn(vec2 p) {
    vec2 i = floor(p); vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) {
    float s = 0.0; float a = 0.5;
    for (int i = 0; i < 5; i++) { s += vn(p) * a; p = p * 2.03 + vec2(1.7, 9.2); a *= 0.5; }
    return s;
}
void main() {
    // inv_vp has no translation: a point on the near plane is already the view direction
    // (subtracting near and far points lost precision and made the sky shake while walking)
    vec4 a = inv_vp * vec4(v_ndc, -1.0, 1.0);
    vec3 dir = normalize(a.xyz / a.w);
    vec3 S = normalize(sun.xyz);
    float day = sun.w;
    float y = dir.y;

    vec3 col = mix(hor.rgb, zen.rgb, smoothstep(-0.02, 0.5, y));
    col = mix(col, hor.rgb * 0.8, smoothstep(0.0, -0.3, y));
    float d = dot(dir, S);
    float sunset = clamp(1.0 - abs(S.y) * 2.5, 0.0, 1.0);
    col += vec3(1.0, 0.38, 0.12) * pow(max(d, 0.0), 5.0) * sunset * 0.8 * smoothstep(-0.3, 0.25, y + 0.1);
    // mie glow around the sun
    col += vec3(1.0, 0.85, 0.65) * pow(max(d, 0.0), 40.0) * 0.5 * day;

    float night = (1.0 - smoothstep(0.0, 0.45, day)) * (1.0 - hor.a);
    if (night > 0.01 && y > -0.05) {
        vec3 sd = dir * 230.0;
        vec3 cell = floor(sd);
        float r = h3(cell);
        if (r > 0.9972) {
            float dd = length(sd - (cell + 0.5));
            float tw = 0.6 + 0.4 * sin(cam.w * (2.0 + r * 5.0) + r * 100.0);
            vec3 sc = mix(vec3(0.75, 0.85, 1.0), vec3(1.0, 0.85, 0.7), fract(r * 731.0));
            col += sc * smoothstep(0.55, 0.0, dd) * night * tw * 2.0;
        }
        float band = exp(-pow(dir.x * 0.8 + dir.y * 0.5 - 0.1, 2.0) * 10.0);
        float neb = fbm(dir.xz * 3.0 / (abs(dir.y) + 0.3) + 3.0);
        col += (vec3(0.22, 0.08, 0.42) * neb + vec3(0.03, 0.22, 0.28) * neb * neb) * band * night * 0.7;
        // aurora curtains in the north
        float az = dir.z;
        if (az < 0.0) {
            float ay = smoothstep(0.05, 0.25, y) * smoothstep(0.75, 0.3, y);
            float wave = fbm(vec2(dir.x * 3.0 + cam.w * 0.03, cam.w * 0.02));
            float curtain = smoothstep(0.35, 0.8, fbm(vec2(dir.x * 9.0 + wave * 4.0, y * 2.0)));
            col += mix(vec3(0.1, 0.9, 0.5), vec3(0.5, 0.2, 0.9), y * 2.0) * curtain * ay * -az * night * 0.35;
        }
    }

    float rain = hor.a;
    float sunDisc = smoothstep(0.99955, 0.99975, d) * (1.0 - rain);
    col += vec3(18.0, 15.0, 11.0) * sunDisc;
    col += vec3(1.0, 0.8, 0.55) * pow(max(d, 0.0), 600.0) * 3.0 * (1.0 - rain);
    float md = dot(dir, -S);
    float moon = smoothstep(0.99955, 0.9997, md);
    // the moon's spots are fixed on its face, so they don't crawl as it moves across the sky
    vec3 mu = normalize(cross(-S, abs(S.y) < 0.95 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0)));
    vec3 mv = cross(mu, -S);
    vec2 ml = vec2(dot(dir, mu), dot(dir, mv));
    col += vec3(1.6, 1.7, 2.0) * moon * (0.78 + 0.22 * vn(ml * 260.0 + 7.0));
    col += vec3(0.3, 0.4, 0.7) * pow(max(md, 0.0), 300.0) * 0.6;

    float alpha = 0.0;
    if (y > 0.0) {
        float ch = 430.0;
        float t = (ch - cam.y) / max(y, 0.02);
        vec2 p = cam.xz + dir.xz * t;
        vec2 q = p * 0.0035 + vec2(cam.w * 0.004, cam.w * 0.0015);
        float n = fbm(q);
        float cov = smoothstep(0.48 - 0.42 * rain, 0.78 - 0.3 * rain, n);
        float shade = fbm(q * 1.7 + 4.0);
        vec3 cl = mix(vec3(0.03, 0.035, 0.06), vec3(0.95, 0.95, 0.95), day);
        cl = mix(cl, vec3(1.0, 0.55, 0.35), sunset * 0.6 * smoothstep(-0.2, 0.2, S.y));
        cl *= 0.7 + 0.4 * shade;
        cl *= mix(1.0, 0.42 + 0.25 * shade, rain);
        cl += vec3(1.0, 0.8, 0.6) * pow(max(d, 0.0), 6.0) * 0.8 * day * (1.0 - cov * 0.5);
        float fade = smoothstep(0.0, 0.18, y) * exp(-t * 0.00025);
        col = mix(col, cl, cov * fade * 0.92);
        alpha = cov * fade * 0.9;
    }
    frag = vec4(col, max(alpha, rain * 0.9));
}
"#;

pub const COLOR_VS: &str = r#"#version 140
in vec3 in_pos;
in vec4 in_col;
in vec2 in_uv;
uniform mat4 mvp;
uniform vec4 org;
out vec4 v_col;
out vec2 v_uv;
out float v_t;
void main() {
    gl_Position = mvp * vec4(in_pos - org.xyz, 1.0);
    v_col = in_col;
    v_uv = in_uv;
    v_t = org.w;
}
"#;

pub const COLOR_FS: &str = r#"#version 140
in vec4 v_col;
in vec2 v_uv;
in float v_t;
out vec4 frag;
float h21(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
float vn(vec2 p) {
    vec2 i = floor(p);
    vec2 f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h21(i), h21(i + vec2(1.0, 0.0)), f.x), mix(h21(i + vec2(0.0, 1.0)), h21(i + vec2(1.0, 1.0)), f.x), f.y);
}
void main() {
    vec4 c = v_col;
    if (v_uv.x > 15.0) {
        // smoke: a soft cloud with billowy, uneven edges and gentle self-shading
        float s = floor((v_uv.y + 2.0) / 4.0);
        vec2 q = vec2(v_uv.x - 20.0, v_uv.y - s * 4.0);
        vec2 o = vec2(s * 7.31, s * 3.17);
        // the inside churns: layers of noise rolling past each other
        float t = v_t;
        vec2 w = vec2(vn(q * 1.3 + o + vec2(t * 0.11, -t * 0.17)), vn(q * 1.3 + o.yx - vec2(t * 0.13, t * 0.09))) - 0.5;
        vec2 qq = q + w * 0.6;
        float n = vn(qq * 2.1 + o - vec2(0.0, t * 0.25)) * 0.5 + vn(qq * 4.3 + o * 1.7 + vec2(t * 0.18, -t * 0.4)) * 0.3 + vn(qq * 9.1 + o * 2.3 - vec2(0.0, t * 0.6)) * 0.2;
        float d = length(q) + (n - 0.5) * 0.85;
        float a = smoothstep(1.0, 0.1, d);
        c.a *= a * (0.45 + 0.75 * n);
        // lit from above: lighter on top, darker underneath, darker in the folds, bright soft rims
        float lit = 0.72 + 0.4 * (q.y * 0.5 + 0.5);
        float rim = smoothstep(0.35, 0.95, d) * 0.18;
        c.rgb *= lit * (0.7 + 0.5 * n) + rim;
        if (c.a < 0.01) discard;
        frag = c;
        return;
    }
    if (v_uv.x > -5.0) {
        float d = length(v_uv);
        float a = clamp(1.0 - d, 0.0, 1.0);
        c.a *= a * a;
        c.rgb += c.rgb * 1.5 * pow(a, 6.0);
    }
    if (c.a < 0.03) discard;
    frag = c;
}
"#;

pub const UI_VS: &str = r#"#version 140
in vec2 in_pos;
in vec2 in_uv;
in vec4 in_col;
uniform vec4 screen;
out vec2 v_uv;
out vec4 v_col;
void main() {
    vec2 p = in_pos / screen.xy * 2.0 - 1.0;
    gl_Position = vec4(p.x, -p.y, 0.0, 1.0);
    v_uv = in_uv;
    v_col = in_col;
}
"#;

pub const UI_FS: &str = r#"#version 140
in vec2 v_uv;
in vec4 v_col;
uniform sampler2D tex;
out vec4 frag;
void main() {
    vec4 c = texture(tex, v_uv) * v_col;
    if (c.a < 0.01) discard;
    frag = c;
}
"#;

// ---------------------------------------------------------------- post processing
pub const POST_VS: &str = r#"#version 140
in vec2 in_pos;
out vec2 v_uv;
void main() {
    v_uv = in_pos * 0.5 + 0.5;
    gl_Position = vec4(in_pos, 0.0, 1.0);
}
"#;

// downsample + bright pass (bloom source)
pub const BRIGHT_FS: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D src;
uniform vec4 params; // x threshold, y knee, zw texel
out vec4 frag;
void main() {
    vec2 o = params.zw;
    vec3 c = texture(src, v_uv + vec2(-o.x, -o.y)).rgb + texture(src, v_uv + vec2(o.x, -o.y)).rgb
           + texture(src, v_uv + vec2(-o.x, o.y)).rgb + texture(src, v_uv + vec2(o.x, o.y)).rgb;
    c *= 0.25;
    float l = max(c.r, max(c.g, c.b));
    float soft = clamp(l - params.x + params.y, 0.0, 2.0 * params.y);
    soft = soft * soft / (4.0 * params.y + 1e-4);
    float w = max(soft, l - params.x) / max(l, 1e-4);
    frag = vec4(min(c * w, vec3(30.0)), 1.0);
}
"#;

pub const BLUR_FS: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D src;
uniform vec4 params; // xy direction * texel
out vec4 frag;
void main() {
    vec2 d = params.xy;
    vec3 c = texture(src, v_uv).rgb * 0.227027;
    c += (texture(src, v_uv + d * 1.384615).rgb + texture(src, v_uv - d * 1.384615).rgb) * 0.316216;
    c += (texture(src, v_uv + d * 3.230769).rgb + texture(src, v_uv - d * 3.230769).rgb) * 0.070270;
    frag = vec4(c, 1.0);
}
"#;

// crepuscular rays: radial blur of the visible sky toward the sun
pub const RAYS_FS: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D src;
uniform vec4 params; // xy sun screen uv, z strength, w aspect
out vec4 frag;
void main() {
    vec2 sp = params.xy;
    vec2 delta = (v_uv - sp) / 48.0;
    vec2 uv = v_uv;
    float decay = 1.0;
    vec3 acc = vec3(0.0);
    for (int i = 0; i < 48; i++) {
        uv -= delta;
        vec4 s = texture(src, clamp(uv, 0.001, 0.999));
        float skyMask = 1.0 - clamp(s.a, 0.0, 1.0);
        vec2 dd = (uv - sp) * vec2(params.w, 1.0);
        float near = exp(-dot(dd, dd) * 6.0);
        acc += min(s.rgb, vec3(4.0)) * skyMask * near * decay;
        decay *= 0.965;
    }
    frag = vec4(acc / 48.0 * params.z, 1.0);
}
"#;

pub const COMPOSITE_FS: &str = r#"#version 140
in vec2 v_uv;
uniform sampler2D scene;
uniform sampler2D bloom;
uniform sampler2D rays;
uniform vec4 params;  // x bloom, y rays, z exposure, w time
uniform vec4 params2; // x underwater, y in lava, zw texel
uniform vec4 tint;    // rgb rays colour, a gloom (dead lands)
out vec4 frag;

vec3 aces(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
vec3 tm(vec3 c) { return aces(c * params.z); }

void main() {
    vec2 uv = v_uv;
    if (params2.x > 0.5) {
        uv += vec2(sin(uv.y * 30.0 + params.w * 2.0), cos(uv.x * 25.0 + params.w * 1.7)) * 0.0025;
    }
    vec2 tx = params2.zw;
    // FXAA-lite on tonemapped luma
    vec3 cM = texture(scene, uv).rgb;
    vec3 cN = texture(scene, uv + vec2(0.0, tx.y)).rgb;
    vec3 cS = texture(scene, uv - vec2(0.0, tx.y)).rgb;
    vec3 cE = texture(scene, uv + vec2(tx.x, 0.0)).rgb;
    vec3 cW = texture(scene, uv - vec2(tx.x, 0.0)).rgb;
    float lM = luma(tm(cM)), lN = luma(tm(cN)), lS = luma(tm(cS)), lE = luma(tm(cE)), lW = luma(tm(cW));
    float lmin = min(lM, min(min(lN, lS), min(lE, lW)));
    float lmax = max(lM, max(max(lN, lS), max(lE, lW)));
    vec3 c = cM;
    if (lmax - lmin > max(0.06, lmax * 0.12)) {
        vec2 dir = vec2(-((lN + lS) - 2.0 * lM) * 0.0 + (lN - lS), (lE - lW));
        dir = normalize(vec2(-(lN - lS), (lE - lW)) + 1e-5) * tx;
        vec3 a = 0.5 * (texture(scene, uv + dir * (1.0 / 3.0 - 0.5)).rgb + texture(scene, uv + dir * (2.0 / 3.0 - 0.5)).rgb);
        vec3 b = a * 0.5 + 0.25 * (texture(scene, uv - dir * 0.5).rgb + texture(scene, uv + dir * 0.5).rgb);
        float lb = luma(tm(b));
        c = (lb < lmin || lb > lmax) ? a : b;
        c = mix(cM, c, 0.85);
    }
    c += texture(bloom, uv).rgb * params.x;
    c += texture(rays, uv).rgb * tint.rgb * params.y;
    if (params2.y > 0.5) c = mix(c, vec3(3.0, 0.8, 0.1), 0.6);
    vec3 col = tm(c);
    // grading: gentle contrast & saturation, cool shadows / warm highlights
    float l = luma(col);
    // natural colour: slightly less saturated, more in the shadows; soft filmic toe
    col = mix(vec3(l), col, mix(0.86, 0.98, smoothstep(0.05, 0.5, l)));
    col = col * mix(vec3(0.96, 0.99, 1.05), vec3(1.04, 1.0, 0.94), smoothstep(0.2, 0.8, l));
    col = pow(col, vec3(1.0 / 2.2));
    col = mix(col, col * col * (3.0 - 2.0 * col), 0.18);
    // gloom: drained colours, a cold grey-green cast, lifted blacks and a darker frame
    float g = tint.a;
    if (g > 0.001) {
        float lg = luma(col);
        col = mix(col, vec3(lg) * vec3(0.93, 0.97, 0.93), 0.72 * g);
        col = mix(col, col * 0.84 + 0.035, g);
    }
    // vignette
    vec2 q = v_uv - 0.5;
    col *= 1.0 - dot(q, q) * (0.55 + 0.75 * g);
    if (params2.x > 0.5) col = mix(col, col * vec3(0.55, 0.85, 1.0), 0.5);
    // dither to avoid banding
    float n = fract(sin(dot(v_uv * 1000.0 + params.w, vec2(12.9898, 78.233))) * 43758.5453);
    // fine film grain (stronger in the darks) breaks up perfectly smooth gradients
    col += (n - 0.5) * (1.2 / 255.0 + 0.018 * (1.0 - smoothstep(0.0, 0.6, l)));
    frag = vec4(col, 1.0);
}
"#;
