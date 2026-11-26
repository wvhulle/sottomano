const BAND_COUNT: u32 = 12u;
const BASE_WAVENUMBER: f32 = 9.42477796;
const WAVENUMBER_GROWTH: f32 = 1.28;
const EDGE_TAPER: f32 = 0.12;
const STEADY_SHARE: f32 = 0.6;
const CREST_GAIN: f32 = 1.4;
const SILENT_LEVEL_SUM: f32 = 0.0001;

struct WaveformUniforms {
    bands: array<vec4<f32>, 3>,
    color: vec4<f32>,
    strip_bounds: vec4<f32>,
    motion: vec4<f32>,
};

@group(0) @binding(0) var<uniform> waveform: WaveformUniforms;

@vertex
fn covering_triangle(@builtin(vertex_index) vertex_index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(
        f32((vertex_index << 1u) & 2u) * 2.0 - 1.0,
        f32(vertex_index & 2u) * 2.0 - 1.0,
    );
    return vec4<f32>(corner, 0.0, 1.0);
}

fn band_level(band_index: u32) -> f32 {
    return waveform.bands[band_index / 4u][band_index % 4u];
}

@fragment
fn standing_wave_trace(@builtin(position) fragment_position: vec4<f32>) -> @location(0) vec4<f32> {
    let strip_size = waveform.strip_bounds.zw;
    let local_position = fragment_position.xy - waveform.strip_bounds.xy;
    let along_strip = clamp(local_position.x / strip_size.x, 0.0, 1.0);
    let elapsed_seconds = waveform.motion.x;
    let edge_anchor = waveform.motion.y;

    var displacement = 0.0;
    var level_sum = 0.0;
    var wavenumber = BASE_WAVENUMBER;
    for (var band_index = 0u; band_index < BAND_COUNT; band_index++) {
        let level = band_level(band_index);
        let band_offset = f32(band_index) * 1.7;
        let angular_speed = 2.0 + f32(band_index) * 0.9;
        let oscillation = cos(angular_speed * elapsed_seconds + band_offset * 0.5);
        displacement += level * sin(wavenumber * along_strip + band_offset) * oscillation;
        level_sum += level;
        wavenumber *= WAVENUMBER_GROWTH;
    }
    let loudness = level_sum / f32(BAND_COUNT);
    let wave_shape = clamp(displacement / max(level_sum, SILENT_LEVEL_SUM), -1.0, 1.0);

    let taper = smoothstep(0.0, EDGE_TAPER, along_strip)
        * smoothstep(0.0, EDGE_TAPER, 1.0 - along_strip);
    let fill_share = clamp(
        loudness * CREST_GAIN * (STEADY_SHARE + (1.0 - STEADY_SHARE) * wave_shape) * taper,
        0.0,
        1.0,
    );
    let reach_from_anchor = max(edge_anchor, 1.0 - edge_anchor) * strip_size.y;
    let fill_depth = fill_share * reach_from_anchor;
    let depth_from_anchor = abs(local_position.y - edge_anchor * strip_size.y);

    let coverage = (1.0 - smoothstep(fill_depth - 0.5, fill_depth + 0.5, depth_from_anchor))
        * waveform.color.a;
    return vec4<f32>(waveform.color.rgb * coverage, coverage);
}
