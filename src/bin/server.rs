// Server.rs written by Derek Molloy for the EEN1097 Module Assignment 2
//
// This example runs a blocking TCP echo server on a background thread and a very
// simple eGUI (eframe/egui) front-end that displays messages received from clients.
// The background thread accepts connections and reads bytes from each client,
// echoes them back, and forwards the received text to the GUI via an mpsc channel.
// The GUI never blocks; it just shows the most recent messages.

use eframe::egui;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use assignment2::shared_data::{JsonCommand, CobotState};


// A very simple initial setup that you can build upon
const BIND_ADDR: &str = "127.0.0.1:5050";

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "EEN1097 Assignment 2 Server Application",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}

// Represents cobot for use by server GUI
// Stores cobot state information after parsing
struct ServerCobotState {
    id: String,
    x: f32,
    y: f32,
    speed: f32,
    status: String,

    // Store last few positions
    trail: Vec<(f32, f32)>,

    // Time since last updated
    last_update: u128,

    collision: bool,
}
//--------------------------------------------------------------
// eGUI application state.
// - `messages` shows a short log of what the server received.
// - `rx` receives new log lines from the server thread.
//--------------------------------------------------------------
struct App {
    messages: Vec<String>,
    rx: mpsc::Receiver<String>,
    count: u32,   // count every time a count command is sent in JSON
    cobots: Vec<ServerCobotState>,
}

impl App {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel::<String>();

        // Spawn the server on a background thread so the UI never blocks.
        thread::spawn(move || run_server(tx));

        Self {
            messages: vec![format!("Listening on {} …", BIND_ADDR)],
            rx,
            count: 0,
            cobots: Vec::new(),
        }
    }
}

impl eframe::App for App {
    // Standard egui update function
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Drain any pending log lines from the server thread.
        while let Ok(line) = self.rx.try_recv() {


            // Cobot update commands
            if line.starts_with("COBOT:") {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() == 6 {
                    let id = parts[1].to_string();
                    let x = parts[2].parse::<f32>().unwrap_or(0.0);
                    let y = parts[3].parse::<f32>().unwrap_or(0.0);
                    let speed = parts[4].parse::<f32>().unwrap_or(0.0);
                    let status = parts[5].to_string();

                    // Check if the cobot exists first
                    let mut exists = false;
                    for c in &mut self.cobots {
                        if c.id == id {

                            // Push old position onto trail vector before updating
                            c.trail.push((c.x, c.y));

                            // Ensure only last 10 positions are kept if trail is bigger than 10
                            if c.trail.len() > 10 {
                                c.trail.remove(0);

                            }
                            c.x = x;
                            c.y = y;
                            c.speed = speed;
                            c.status = status.clone();
                            // Record update time
                            c.last_update = timestamp_ms();
                            exists = true;

                            
                            break;
                        }
                     }

                    // Create  new cobot
                    if !exists {
                        self.cobots.push(ServerCobotState {
                            id,
                            x,
                            y,
                            speed,
                            status,
                            trail: Vec::new(),
                            last_update: timestamp_ms(),
                            collision: false,
                        });
                    }
                }

                    
                continue;
                }

            else if line == "COUNT_INC" {         // our count increment command from the thread
                self.count += 1;
                self.messages.push(format!("Count incremented! Total = {}", self.count));
            }
            else if line == "COUNT_DEC" {    // our count decrement command from the thread
                self.count -= 1;
                self.messages.push(format!("Count decremented! Total = {}", self.count));
            } else {                         // otherwise an unknown command
                self.messages.push(line);
            }

            if self.messages.len() > 200 {
                let excess = self.messages.len() - 200;
                self.messages.drain(0..excess);
            }
        }

        let d_min: f32 = 10.0;  // min distance allowed

        // reset collision flag
        for cobot in &mut self.cobots {
            cobot.collision = false;
        }

        // Loop through cobots, get distance
        let len = self.cobots.len();
        let mut i: usize = 0;
        while i < len {
            let mut j: usize = i + 1;
            while j < len {
                let dx = self.cobots[i].x - self.cobots[j].x;
                let dy = self.cobots[i].y - self.cobots[j].y;
                let d_sq = dx * dx + dy * dy;

                if d_sq < d_min * d_min {
                    // Set colllision to true if distance below minimum
                    self.cobots[i].collision = true;
                    self.cobots[j].collision = true;
                }

                j += 1;
            }
            i += 1;
        }


        egui::CentralPanel::default().show(ctx, |ui| {
            // All GUI elements below in the Central Panel
            ui.heading("TCP Assignment 2 Server (JSON Count Server)");
            ui.horizontal(|ui|{
                ui.label(format!("Listening on {}", BIND_ADDR));
                ui.add(egui::Slider::new(&mut self.count,
                         0..=100).text("Count"));            
            });
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("Clear log").clicked() {
                    self.messages.clear();
                }
                ui.label("Showing last ~200 messages.");
            });
            ui.label(format!("The current JSON count command value is {}", self.count));
            ui.separator();

            // Displays cobots being tracked (number)
            ui.label(format!("Cobots being tracked: {}", self.cobots.len()));

            // Button to clear all cobots
            if ui.button("Clear cobots").clicked() {
                self.cobots.clear();
                self.messages.push("Cleared cobots".to_string());
            }
            
            // Workspace for cobots
            ui.label("Cobot Workspace");

            // 600x600 drawing area
            let (response, painter) = ui.allocate_painter(
                egui::Vec2::new(200.0, 200.0), egui::Sense::hover(),
            );

            let rect = response.rect;


            // Map coordinates into rectangle
            let screen_pos = |x: f32, y: f32| -> egui::Pos2 {
                let px = rect.left() + (x / 100.0) * rect.width();
                let py = rect.bottom() - (y / 100.0) * rect.height();
                egui::Pos2::new(px, py)
            };

            // Draw cobots as circles
            for cobot in &self.cobots {
                // Draw trail as small circles
                for (tx, ty) in &cobot.trail {
                    let p = screen_pos(*tx, *ty);
                    painter.circle_filled(
                        p,
                        4.0,
                        egui::Color32::BLACK,
                    );
                }
                

                let center = screen_pos(cobot.x, cobot.y);

                // Yellow circle if cobot at risk of collision
                let mut colour = egui::Color32::RED;
                if cobot.collision == true {
                    colour = egui::Color32::YELLOW;

                }
                painter.circle_filled(
                    center,
                    10.0,
                    colour,
                );

                // Label cobots
                let label_position = egui::Pos2::new(center.x, center.y - 14.0);

                painter.text(label_position, egui::Align2::CENTER_BOTTOM, &cobot.id, egui::FontId::proportional(12.0), egui::Color32::BLUE);
                
            }


            
            ui.separator();
            ui.heading("Cobot status");

            // Connection Status per cobot
            let curr_time = timestamp_ms();
            for cobot in &self.cobots {

                // Find last update time
                let mut time_since_update: u128 = 0;
                if curr_time >= cobot.last_update {
                    time_since_update = curr_time - cobot.last_update;
                }

                // Find connection text
                let mut connection_text = String::new();
                if time_since_update < 3000 {
                    connection_text = "Connected".to_string();
                }
                else if time_since_update < 10000 {
                    connection_text = "Timed out".to_string();
                }
                else {
                    connection_text = "Disconnected".to_string();
                }

                // Display cobot connection values
                ui.label(
                    format!(
                        "Cobot: {} . {} (last updated {} ms ago)",
                        cobot.id,
                        connection_text,
                        time_since_update
                    )
                );
            }



            egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                for msg in &self.messages {
                    // Show the raw line. Keep things simple.
                    ui.monospace(msg);
                }
            });
        });

        // Regular repaint to keep UI snappy.
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

//--------------------------------------------------------------
// Background server logic (blocking I/O is fine here).
// Accept connections serially; for each connection, read and echo.
// Forward any received text to the UI via `tx`.
//--------------------------------------------------------------
fn run_server(tx: mpsc::Sender<String>) {
    // Bind the listener (report errors to stdout and exit the thread if it fails).
    let listener = match TcpListener::bind(BIND_ADDR) {
        Ok(l) => l,
        Err(e) => {
            let _ = tx.send(format!("ERROR: Failed to bind {}: {}", BIND_ADDR, e));
            return;
        }
    };

    let _ = tx.send(format!("Server bound on {}", BIND_ADDR));

    // Clone sender so each thread can use it
    let tx_main = tx.clone();
    // Accept connections in a simple serial loop (kept minimal for the assignment).
    for stream_result in listener.incoming() {
        match stream_result {
            Ok(stream) => {
                let peer = stream
                    .peer_addr()
                    .map(|a| a.to_string())
                    .unwrap_or_else(|_| "unknown".to_string());
                
                // Clone sender for thread
                let tx_thread = tx_main.clone();

                let _ = tx.send(format!("Accepted connection from {}", &peer));

                // Create a new thread for this client
                thread::spawn(move || {
                    let peer_thread = peer.clone();
                    handle_client(stream, &tx_thread, &peer_thread);
                    let _ = tx_thread.send(
                        format!("Client {} disconnected.", peer_thread)
                    );
                });
            }
            Err(e) => {
                let _ = tx_main.send(format!("ERROR: Accept failed: {}", e));
            }
        }
    }
}

//--------------------------------------------------------------
// Handle one client connection (serially).
// Reads bytes into a buffer, sends them back (echo), and logs them.
//--------------------------------------------------------------
fn handle_client(mut stream: TcpStream, tx: &mpsc::Sender<String>, peer: &str) {
    let mut buffer = [0u8; 1024];

    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break, // EOF: client closed
            Ok(n) => {
                let text = String::from_utf8_lossy(&buffer[..n]).to_string();

                if text.trim().is_empty() {
                    continue;
                }

                // First try to parse CobotState
                if let Ok(state) = serde_json::from_str::<CobotState>(&text) {
                    let display_line = format!(
                        "[{}] Cobot '{}' @ ({:.1}, {:.1}), speed {:.1}, status {}",
                        timestamp_ms(),
                        state.id,
                        state.x,
                        state.y,
                        state.speed,
                        state.status
                    );
                    let _ = tx.send(display_line);

                    // Boundary Check. boundary margin = 8
                    let mut stop = false;

                    if state.x < 8.0 || state.x > 92.0 {
                        stop = true;
                    }

                    if state.y < 8.0 || state.y > 92.0 {
                        stop = true;
                    }

                    if stop == true {
                       // Send STOP message to client
                        if let Err(e) = stream.write_all(b"STOP") {
                            let _ = tx.send(
                                format!("ERROR: failed to send STOP to {}: {}", peer, e));
                        }
                    }

                    // Send update
                    let update_command = format!(
                        "COBOT:{}:{}:{}:{}:{}",
                        state.id, state.x, state.y, state.speed, state.status
                    );
                    

                    let _ = tx.send(update_command);

                } else {
                    // Parse JsonCommand as a backup
                    if let Ok(cmd) = serde_json::from_str::<JsonCommand>(&text) {
                        match cmd.command.as_str() {
                            "count_up" => {
                                let _ = tx.send("COUNT_INC".to_string());
                            }
                            "count_down" => {
                                let _ = tx.send("COUNT_DEC".to_string());
                            }
                            _ => {}
                        }
                    }

                    // Pretty Print for display line
                    let display_line = match serde_json::from_str::<serde_json::Value>(&text) {
                        Ok(val) => format!(
                            "[{}] JSON from {}:\n{}",
                            timestamp_ms(),
                            peer,
                            serde_json::to_string_pretty(&val).unwrap_or_else(|_| text.clone())
                        ),
                        Err(_) => format!("[{}] Raw from {}: {}", timestamp_ms(), peer, text),
                    };

                    let _ = tx.send(display_line);
                }

                // Echo back to the client exactly what was sent.
                if let Err(e) = stream.write_all(&buffer[..n]) {
                    let _ = tx.send(format!("ERROR: echo to {} failed: {}", peer, e));
                    break;
                }
            }
            Err(e) => {
                let _ = tx.send(format!("ERROR: read from {} failed: {}", peer, e));
                break;
            }
        }
    }
}

// Standard helper function for a millisecond timestamp (for JSON message timestamps).
fn timestamp_ms() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
