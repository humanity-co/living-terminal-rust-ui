#import bevy_sprite::mesh2d_vertex_output::VertexOutput

@group(2) @binding(0) var<uniform> time: f32;
@group(2) @binding(1) var<uniform> mood_intensity: f32;
@group(2) @binding(2) var<uniform> base_color: vec4<f32>;

@fragment
fn fragment(mesh: VertexOutput) -> @location(0) vec4<f32> {
    let uv = mesh.uv;
    var p = uv * 2.0 - 1.0;
    
    var color = vec3<f32>(0.0);
    let t = time * (0.2 + mood_intensity * 0.5);
    
    // Procedural fluid-like noise
    for (var i: i32 = 1; i < 6; i++) {
        let fi = f32(i);
        p.x += 0.6 / fi * cos(fi * 2.5 * p.y + t);
        p.y += 0.6 / fi * cos(fi * 1.5 * p.x + t);
    }
    
    // Central glowing intensity
    let intensity = abs(sin(p.x + p.y + t)) / max(abs(p.x), 0.1);
    
    // Mix the base color
    color = base_color.rgb * intensity * 0.2;
    
    // Panic/Stress red shift
    if mood_intensity > 0.5 {
        color.r += (mood_intensity - 0.5) * intensity * 0.5;
        color.g *= 0.5;
        color.b *= 0.5;
    }
    
    // Heavy Cinematic Vignette
    let dist = length(uv - vec2<f32>(0.5));
    let vignette = smoothstep(0.8, 0.2, dist);
    color *= vignette;
    
    // Scanlines
    let scanline = sin(uv.y * 800.0) * 0.04;
    color -= vec3<f32>(scanline);
    
    return vec4<f32>(color, 1.0);
}
