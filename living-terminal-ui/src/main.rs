use bevy::prelude::*;
use tokio::runtime::Runtime;
use tokio_tungstenite::connect_async;
use futures_util::StreamExt;
use crossbeam_channel::{bounded, Receiver};
use serde::Deserialize;
use std::collections::VecDeque;

mod terminal;

#[derive(Debug, Deserialize, Clone)]
struct BrainState {
    mood: String,
    weather: String,
    heartbeat_bpm: f32,
    breathing_rate: f32,
    cpu_usage: f32,
    mem_usage: f32,
    disk_usage: f32,
    net_sent: f32,
    net_recv: f32,
    procs: f32,
}

#[derive(Resource)]
struct BrainReceiver(Receiver<BrainState>);

#[derive(Resource, Default)]
struct CurrentBrainState {
    state: Option<BrainState>,
}

#[derive(Resource)]
struct GraphData {
    cpu_history: VecDeque<f32>,
    mem_history: VecDeque<f32>,
    last_update: f32,
}

impl Default for GraphData {
    fn default() -> Self {
        Self {
            cpu_history: VecDeque::new(),
            mem_history: VecDeque::new(),
            last_update: 0.0,
        }
    }
}

fn main() {
    let (tx, rx) = bounded(10);
    
    std::thread::spawn(move || {
        let rt = Runtime::new().unwrap();
        rt.block_on(async {
            let url = "ws://localhost:8765";
            if let Ok((mut ws_stream, _)) = connect_async(url).await {
                println!("Connected to Brain WebSocket");
                while let Some(msg) = ws_stream.next().await {
                    if let Ok(msg) = msg {
                        if let Ok(text) = msg.to_text() {
                            if let Ok(state) = serde_json::from_str::<BrainState>(text) {
                                let _ = tx.send(state);
                            }
                        }
                    }
                }
            }
        });
    });

    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(terminal::TerminalPlugin)
        .insert_resource(ClearColor(Color::srgb(0.02, 0.03, 0.06))) // Aerospace deep dark blue
        .insert_resource(BrainReceiver(rx))
        .init_resource::<CurrentBrainState>()
        .init_resource::<GraphData>()
        .add_systems(Startup, setup)
        .add_systems(Update, (receive_brain_state, update_hud_labels, draw_dashboard))
        .run();
}

#[derive(Component)]
struct TerminalCamera;

#[derive(Component)]
struct HudLabel {
    id: &'static str,
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
) {
    commands.spawn((Camera2dBundle::default(), TerminalCamera));

    let font = asset_server.load("fonts/Orbitron-Regular.ttf");
    let cyan = Color::srgb(0.0, 1.0, 1.0);
    let amber = Color::srgb(1.0, 0.7, 0.0);
    
    // Top Bar
    commands.spawn(TextBundle::from_section(
        "ISRO / NASA COMMAND UPLINK - SYS.OP.STATUS: NOMINAL",
        TextStyle { font: font.clone(), font_size: 20.0, color: amber, ..default() }
    ).with_style(Style { position_type: PositionType::Absolute, top: Val::Px(15.0), left: Val::Px(25.0), ..default() }));

    // Right Panel labels (Aerospace telemetry themed)
    let labels = ["MAIN THRUSTER (CPU)", "CRYOGENIC FUEL (MEM)", "SATELLITE DOWNLINK", "ACTIVE ORBIT MODULES"];
    let ids = ["stat_cpu", "stat_mem", "stat_disk", "stat_proc"];
    
    for i in 0..4 {
        commands.spawn(TextBundle::from_section(
            labels[i],
            TextStyle { font: font.clone(), font_size: 14.0, color: cyan, ..default() }
        ).with_style(Style { position_type: PositionType::Absolute, top: Val::Px(80.0 + (i as f32)*70.0), right: Val::Px(150.0), ..default() }));
        
        commands.spawn((
            TextBundle::from_section(
                "[ ACQUIRING... ]",
                TextStyle { font: font.clone(), font_size: 28.0, color: Color::WHITE, ..default() }
            ).with_style(Style { position_type: PositionType::Absolute, top: Val::Px(100.0 + (i as f32)*70.0), right: Val::Px(150.0), ..default() }),
            HudLabel { id: ids[i] }
        ));
    }
}

fn receive_brain_state(
    receiver: Res<BrainReceiver>,
    mut current_state: ResMut<CurrentBrainState>,
) {
    for state in receiver.0.try_iter() {
        current_state.state = Some(state);
    }
}

fn update_hud_labels(
    state: Res<CurrentBrainState>,
    mut q: Query<(&HudLabel, &mut Text)>,
) {
    if let Some(brain) = &state.state {
        for (label, mut text) in q.iter_mut() {
            match label.id {
                "stat_cpu" => text.sections[0].value = format!("{:.1}% MAX", brain.cpu_usage),
                "stat_mem" => text.sections[0].value = format!("{:.1}% CAP", brain.mem_usage),
                "stat_disk" => text.sections[0].value = format!("{:.1}%", brain.disk_usage),
                "stat_proc" => text.sections[0].value = format!("{} OP", brain.procs),
                _ => {}
            }
        }
    }
}

fn draw_dashboard(
    mut gizmos: Gizmos,
    time: Res<Time>,
    state: Res<CurrentBrainState>,
    mut graph_data: ResMut<GraphData>,
) {
    let t = time.elapsed_seconds();
    
    if t - graph_data.last_update > 0.1 {
        if let Some(brain) = &state.state {
            graph_data.cpu_history.push_back(brain.cpu_usage);
            if graph_data.cpu_history.len() > 100 { graph_data.cpu_history.pop_front(); }
            graph_data.mem_history.push_back(brain.mem_usage);
            if graph_data.mem_history.len() > 100 { graph_data.mem_history.pop_front(); }
            graph_data.last_update = t;
        }
    }

    let cyan = Color::srgb(0.0, 1.0, 1.0);
    let amber = Color::srgb(1.0, 0.7, 0.0);
    let dark_cyan = Color::srgb(0.0, 0.3, 0.4);
    
    // --- 1. Radar Sweep / Orbital Map (Left) ---
    let radar_x = -350.0;
    let radar_y = 100.0;
    let radar_radius = 160.0;
    
    // Concentric rings
    for i in 1..=4 {
        gizmos.arc_2d(Vec2::new(radar_x, radar_y), 0.0, std::f32::consts::TAU, radar_radius * (i as f32 / 4.0), dark_cyan);
    }
    
    // Crosshairs
    gizmos.line_2d(Vec2::new(radar_x - radar_radius - 20.0, radar_y), Vec2::new(radar_x + radar_radius + 20.0, radar_y), dark_cyan);
    gizmos.line_2d(Vec2::new(radar_x, radar_y - radar_radius - 20.0), Vec2::new(radar_x, radar_y + radar_radius + 20.0), dark_cyan);
    
    // The rotating sweep line
    let sweep_angle = -t * 2.0; // Rotates clockwise
    let sweep_end = Vec2::new(
        radar_x + sweep_angle.cos() * radar_radius,
        radar_y + sweep_angle.sin() * radar_radius
    );
    gizmos.line_2d(Vec2::new(radar_x, radar_y), sweep_end, cyan);
    
    // Sweeping glow trail
    for i in 1..25 {
        let trail_angle = sweep_angle + (i as f32) * 0.04;
        let trail_end = Vec2::new(
            radar_x + trail_angle.cos() * radar_radius,
            radar_y + trail_angle.sin() * radar_radius
        );
        let alpha = 1.0 - (i as f32 / 25.0);
        gizmos.line_2d(Vec2::new(radar_x, radar_y), trail_end, cyan.with_alpha(alpha * 0.4));
    }
    
    // Procedural blinking tracking targets
    let seed1 = (t * 0.5).floor();
    let seed2 = (t * 0.8).floor();
    
    let dot1 = Vec2::new(
        radar_x + ((seed1 * 123.45).sin() * 0.8) * radar_radius,
        radar_y + ((seed1 * 678.90).cos() * 0.8) * radar_radius,
    );
    let dot2 = Vec2::new(
        radar_x + ((seed2 * 234.56).cos() * 0.9) * radar_radius,
        radar_y + ((seed2 * 789.01).sin() * 0.9) * radar_radius,
    );
    
    if (t * 5.0).fract() > 0.5 {
        gizmos.circle_2d(dot1, 5.0, amber);
        // Draw bracket around target 1
        gizmos.rect_2d(dot1, 0.0, Vec2::new(16.0, 16.0), amber);
    }
    gizmos.circle_2d(dot2, 3.0, cyan);

    // --- 2. Main Thruster Telemetry Chart (Bottom Right) ---
    let chart_x = 50.0;
    let chart_y = -150.0;
    let chart_w = 450.0;
    let chart_h = 100.0;
    
    // Chart Frame
    gizmos.rect_2d(Vec2::new(chart_x + chart_w/2.0, chart_y + chart_h/2.0), 0.0, Vec2::new(chart_w, chart_h), dark_cyan);
    
    // Draw Grid lines inside chart
    for i in 1..4 {
        let gy = chart_y + (i as f32) * (chart_h / 4.0);
        gizmos.line_2d(Vec2::new(chart_x, gy), Vec2::new(chart_x + chart_w, gy), dark_cyan.with_alpha(0.5));
    }

    let step = chart_w / 100.0;
    let mut prev_cpu = None;
    for (i, &cpu) in graph_data.cpu_history.iter().enumerate() {
        let px = chart_x + (i as f32) * step;
        let py = chart_y + (cpu / 100.0) * chart_h;
        let pt = Vec2::new(px, py);
        
        if let Some(prev) = prev_cpu {
            gizmos.line_2d(prev, pt, cyan);
            // Draw faint fill under the line
            gizmos.line_2d(Vec2::new(px, chart_y), pt, dark_cyan.with_alpha(0.2));
        }
        prev_cpu = Some(pt);
    }
    
    // Current value indicator
    if let Some(last_pt) = prev_cpu {
        gizmos.circle_2d(last_pt, 4.0, Color::WHITE);
        gizmos.line_2d(Vec2::new(chart_x, last_pt.y), last_pt, amber.with_alpha(0.5));
    }

    // --- 3. Terminal Framing Brackets (Center Bottom) ---
    // A high-tech HUD box surrounding the actual bash terminal
    let term_x = -550.0;
    let term_y = -350.0;
    let term_w = 1100.0;
    let term_h = 250.0;
    let br = 30.0; 
    
    // Corners
    gizmos.line_2d(Vec2::new(term_x, term_y), Vec2::new(term_x + br, term_y), amber);
    gizmos.line_2d(Vec2::new(term_x, term_y), Vec2::new(term_x, term_y + br), amber);
    
    gizmos.line_2d(Vec2::new(term_x + term_w, term_y), Vec2::new(term_x + term_w - br, term_y), amber);
    gizmos.line_2d(Vec2::new(term_x + term_w, term_y), Vec2::new(term_x + term_w, term_y + br), amber);
    
    gizmos.line_2d(Vec2::new(term_x, term_y + term_h), Vec2::new(term_x + br, term_y + term_h), amber);
    gizmos.line_2d(Vec2::new(term_x, term_y + term_h), Vec2::new(term_x, term_y + term_h - br), amber);

    gizmos.line_2d(Vec2::new(term_x + term_w, term_y + term_h), Vec2::new(term_x + term_w - br, term_y + term_h), amber);
    gizmos.line_2d(Vec2::new(term_x + term_w, term_y + term_h), Vec2::new(term_x + term_w, term_y + term_h - br), amber);
}
