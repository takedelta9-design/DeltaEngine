// How far the wind moves a point of a tree. The trunk bends as a whole, branches swing more the farther they reach out, both as smooth
// functions of the place, so leaves stay on their twigs; then each leaf flutters on its own stalk. Gone before the impostors, which stand
// still, take over.
fn tree_wind(q: vec3<f32>, root: vec2<f32>, n: vec3<f32>, along: f32, leaf: bool, dc: f32) -> vec3<f32> {
    let k = pv(P_WIND) * (1.0 - smoothstep(80.0, MID0, dc));
    if (k <= 0.0) { return vec3<f32>(0.0); }
    let tm = g.cam_pos.w;
    let gu = gust_at(root);
    let key = fract(root.x * 0.731 + root.y * 0.417) * 6.2831853;
    let h = q.y / 12.0;
    let sway = h * h * (0.02 + 0.20 * gu + 0.045 * sin(tm * 1.1 + key) * (0.4 + gu));
    var d = vec3<f32>(0.93, 0.0, 0.37) * sway + vec3<f32>(-0.37, 0.0, 0.93) * (h * h * 0.035 * sin(tm * 0.83 + key * 1.7));
    let reach = min(length(q.xz), 5.0) * (0.35 + 0.9 * gu);
    let a = tm * 1.9 + key + dot(q, vec3<f32>(0.60, 0.35, 0.50));
    d += vec3<f32>(sin(a), 0.8 * sin(a * 1.31 + q.x * 0.4), cos(a * 0.87 + q.z * 0.3)) * (reach * 0.013);
    if (leaf && dc < 70.0) {
        let f = tm * 6.5 + dot(q, vec3<f32>(3.3, 2.1, 2.9)) + key;
        d += n * (sin(f) + 0.5 * sin(f * 1.73 + 1.0)) * along * (0.008 + 0.030 * gu * gu) * (1.0 - smoothstep(40.0, 70.0, dc));
    }
    return d * k;
}

