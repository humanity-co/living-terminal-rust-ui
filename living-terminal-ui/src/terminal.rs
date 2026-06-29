use bevy::prelude::*;
use bevy::input::keyboard::{Key, KeyboardInput};
use crossbeam_channel::{bounded, Receiver, Sender};
use portable_pty::{CommandBuilder, NativePtySystem, PtySize, PtySystem};
use std::io::{Read, Write};
use vte::{Params, Perform};

pub struct TerminalPlugin;

impl Plugin for TerminalPlugin {
    fn build(&self, app: &mut App) {
        let (pty_tx, pty_rx) = bounded::<Vec<u8>>(1024);
        let (input_tx, input_rx) = bounded::<Vec<u8>>(1024);
        
        // Spawn PTY thread
        std::thread::spawn(move || {
            let pty_system = NativePtySystem::default();
            let pair = pty_system.openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            }).unwrap();
            
            let mut cmd = CommandBuilder::new("bash");
            cmd.env("TERM", "xterm-256color");
            let mut child = pair.slave.spawn_command(cmd).unwrap();
            
            let mut reader = pair.master.try_clone_reader().unwrap();
            let mut writer = pair.master.take_writer().unwrap();
            
            // Thread to read from PTY
            let tx = pty_tx.clone();
            std::thread::spawn(move || {
                let mut buf = [0u8; 1024];
                while let Ok(n) = reader.read(&mut buf) {
                    if n > 0 {
                        let _ = tx.send(buf[..n].to_vec());
                    } else {
                        break;
                    }
                }
            });
            
            // Loop to write to PTY
            while let Ok(data) = input_rx.recv() {
                if writer.write_all(&data).is_err() {
                    break;
                }
            }
            
            let _ = child.wait();
        });

        app.insert_resource(PtyChannel {
            rx: pty_rx,
            tx: input_tx,
        })
        .init_resource::<TerminalState>()
        .add_systems(Startup, setup_terminal_ui)
        .add_systems(Update, (process_pty_output, handle_input, render_terminal));
    }
}

#[derive(Resource)]
pub struct PtyChannel {
    pub rx: Receiver<Vec<u8>>,
    pub tx: Sender<Vec<u8>>,
}

#[derive(Resource)]
pub struct TerminalState {
    pub grid: Vec<Vec<char>>,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub cols: usize,
    pub rows: usize,
}

impl Default for TerminalState {
    fn default() -> Self {
        let cols = 80;
        let rows = 24;
        Self {
            grid: vec![vec![' '; cols]; rows],
            cursor_x: 0,
            cursor_y: 0,
            cols,
            rows,
        }
    }
}

struct VteProcessor<'a> {
    state: &'a mut TerminalState,
}

impl<'a> Perform for VteProcessor<'a> {
    fn print(&mut self, c: char) {
        if self.state.cursor_y >= self.state.rows {
            self.state.grid.remove(0);
            self.state.grid.push(vec![' '; self.state.cols]);
            self.state.cursor_y = self.state.rows - 1;
        }
        if self.state.cursor_x < self.state.cols {
            self.state.grid[self.state.cursor_y][self.state.cursor_x] = c;
            self.state.cursor_x += 1;
        }
    }
    fn execute(&mut self, byte: u8) {
        match byte {
            b'\n' => {
                self.state.cursor_y += 1;
            }
            b'\r' => {
                self.state.cursor_x = 0;
            }
            0x08 => { // backspace
                if self.state.cursor_x > 0 {
                    self.state.cursor_x -= 1;
                }
            }
            _ => {}
        }
    }
    fn hook(&mut self, _params: &Params, _intermediates: &[u8], _ignore: bool, _action: char) {}
    fn put(&mut self, _byte: u8) {}
    fn unhook(&mut self) {}
    fn osc_dispatch(&mut self, _params: &[&[u8]], _bell_terminated: bool) {}
    fn csi_dispatch(&mut self, _params: &Params, _intermediates: &[u8], _ignore: bool, _action: char) {}
    fn esc_dispatch(&mut self, _intermediates: &[u8], _ignore: bool, _byte: u8) {}
}

fn process_pty_output(
    channel: Res<PtyChannel>,
    mut state: ResMut<TerminalState>,
    mut parser: Local<vte::Parser>,
) {
    for data in channel.rx.try_iter() {
        let mut processor = VteProcessor { state: &mut state };
        for byte in data {
            parser.advance(&mut processor, byte);
        }
    }
}

fn handle_input(
    mut kbd_evr: EventReader<KeyboardInput>,
    channel: Res<PtyChannel>,
) {
    for ev in kbd_evr.read() {
        if ev.state.is_pressed() {
            match &ev.logical_key {
                Key::Character(c) => {
                    let _ = channel.tx.send(c.as_bytes().to_vec());
                }
                Key::Enter => {
                    let _ = channel.tx.send(vec![b'\r']);
                }
                Key::Backspace => {
                    let _ = channel.tx.send(vec![0x7f]);
                }
                Key::Space => {
                    let _ = channel.tx.send(vec![b' ']);
                }
                Key::Tab => {
                    let _ = channel.tx.send(vec![b'\t']);
                }
                _ => {}
            }
        }
    }
}

#[derive(Component)]
pub struct TerminalText;

fn setup_terminal_ui(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font = asset_server.load("fonts/FiraCode-Regular.ttf");
    let mut text_bundle = TextBundle::from_section(
        "",
        TextStyle {
            font,
            font_size: 16.0,
            color: Color::srgb(0.0, 1.0, 1.0),
            ..default()
        },
    );
    text_bundle.text.linebreak_behavior = bevy::text::BreakLineOn::NoWrap;
    text_bundle.style.position_type = PositionType::Absolute;
    text_bundle.style.top = Val::Px(150.0); // Below the Brain status
    text_bundle.style.left = Val::Px(20.0);

    commands.spawn((text_bundle, TerminalText));
}

fn render_terminal(
    state: Res<TerminalState>,
    mut text_query: Query<&mut Text, With<TerminalText>>,
) {
    let mut display_str = String::new();
    for y in 0..state.rows {
        for x in 0..state.cols {
            display_str.push(state.grid[y][x]);
        }
        display_str.push('\n');
    }
    
    // Add cursor
    if state.cursor_y < state.rows {
        // We can render cursor by injecting a character or underscore. Let's just keep it simple.
    }
    
    for mut text in text_query.iter_mut() {
        text.sections[0].value = display_str.clone();
    }
}
