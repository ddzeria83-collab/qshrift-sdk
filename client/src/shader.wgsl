struct QshriftGpuCell {
    g: array<u32, 12>,
    q: array<u32, 12>,
};

struct FrameParams {
    frame_parity: u32,
    cols: u32,
    rows: u32,
    _pad: u32,
    fg_color: vec4<f32>,
    bg_color: vec4<f32>,
};

@group(0) @binding(0) var<storage, read> cells: array<QshriftGpuCell>;
@group(0) @binding(1) var<uniform> params: FrameParams;

@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let col = u32(floor(uv.x * f32(params.cols)));
    let row = u32(floor(uv.y * f32(params.rows)));
    let cell_idx = row * params.cols + col;

    let local_x = fract(uv.x * f32(params.cols));
    let local_y = fract(uv.y * f32(params.rows));

    let gx = u32(clamp(floor(local_x * 16.0), 0.0, 15.0));
    let gy = u32(clamp(floor(local_y * 24.0), 0.0, 23.0));
    let bit_idx = gy * 16u + gx;
    let w_idx = bit_idx / 32u;
    let b_idx = bit_idx % 32u;

    let g_word = cells[cell_idx].g[w_idx];
    let q_word = cells[cell_idx].q[w_idx];
    let q0 = cells[cell_idx].q[0];
    let q1 = cells[cell_idx].q[1];

    let is_glyph = ((g_word >> b_idx) & 1u) == 1u;
    let is_qr = ((q_word >> b_idx) & 1u) == 1u;

    let phase = params.frame_parity % 4u;
    let shard_id = ((gx * 7u) ^ (gy * 13u) ^ (q0 & 15u)) % 16u;
    // 16-დან 11 შარდი მუდმივად აქტიურია (სტაბილური გამოსახულება ციმციმის გარეშე)
    let is_shard_active = ((shard_id + (q1 % 16u)) % 16u) < 11u;

    let fg = params.fg_color.rgb;
    let bg = params.bg_color.rgb;

    if (is_glyph) {
        if (is_shard_active) {
            return vec4<f32>(fg, 1.0);
        } else {
            // დარჩენილ 5 შარდში 196-ის მინი-QR მატრიცა (ბლოკავს OCR-ს)
            let qr_mix = select(0.25, 0.55, is_qr);
            return vec4<f32>(mix(bg, fg, qr_mix), 1.0);
        }
    } else {
        // რბილი შარდირებული დეკოი-ხმაური (ფაზების მიხედვით მონაცვლეობით, ციმციმის გარეშე)
        let decoy_active = ((shard_id + phase * 4u) % 16u) < 3u;
        if (is_qr && decoy_active && gx > 0u && gx < 15u) {
            return vec4<f32>(mix(bg, fg, 0.045), 1.0);
        }
    }

    return vec4<f32>(bg, 1.0);
}
