// Client.rs written by Derek Molloy for the EEN1097 Module Assignment 2
//
// Introduction:
// This example shows how to combine a responsive eGUI interface with blocking TCP networking
// by running all network operations on a background thread. Because GUI code must never block,
// the program uses an mpsc (multi-producer, single-consumer) channel to communicate safely
// between threads. The background thread connects to the server, sends a JSON message, and
// waits for a reply, while the GUI thread continues to update normally. Status messages and
// server responses are sent over the channel, allowing the UI to remain smooth and interactive
// without ever freezing during network operations.

use eframe::egui;
use serde_json::json;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use assignment2::shared_data::CobotState;
use serde_json;

fn main() -> eframe::Result<()> {
    // Standard eframe setup: create window + run the app.
    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "EEN1097 Assignment 2 Client Application",
        options,
        Box::new(|_cc| Ok(Box::new(App::new()))),
    )
}

//--------------------------------------------------------------
// Application state structure for the eGUI interface.
// `status` shows messages to the user.
// `tx` and `rx` are channels to communicate with a background
// thread that performs TCP operations.
//--------------------------------------------------------------
struct App {
    status: String,
    tx: mpsc::Sender<String>,
    rx: mpsc::Receiver<String>,
    count_up: bool,

    // Cobot State (local) to be used in GUI
    cobot_id: String,
    cobot_x: f32,
    cobot_y: f32,
    cobot_speed: f32,
    cobot_status: String,

    // Direction string
    cobot_direction: String,

    // Thread flag
    running: bool,

    last_send: u128,

    log: Vec<String>,


}

impl App {
    fn new() -> Self {
        // Create an mpsc channel so the background thread
        // can send status messages back to the GUI.
        let (tx, rx) = mpsc::channel::<String>();
        Self {
            status: "Click the button to connect & send JSON.".to_owned(),
            tx,
            rx,
            count_up: true,

            // Initialize cobot state
            cobot_id: "Cobot1".to_owned(),
            cobot_x: 20.0,
            cobot_y: 20.0,
            cobot_speed: 0.0,
            cobot_status: "ok".to_owned(),

            // Default direction
            cobot_direction: "Right".to_owned(),

            // Cobot is inactive by default
            running: false,

            last_send: 0,

            log: Vec::new(),

        }
    }
}

//--------------------------------------------------------------
// Main eGUI update function -- See Rust Tutorial 4 for description
//--------------------------------------------------------------
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Pick up any new messages from the background thread..        
        while let Ok(msg) = self.rx.try_recv() {
            if msg  == "STOP" {
                self.running = false;
                self.cobot_speed = 0.0;
                self.status = "Received STOP from server".to_string();
                self.cobot_status = "STOP".to_string()
            }
            else {
                self.status = msg
            }
        }

        // The main UI panel
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Very Basic eGUI TCP Client");
            ui.label("Target: 127.0.0.1:5050");

            // Radio buttons for selecting mode
            ui.horizontal(|ui| {
                ui.label("Direction:");
                ui.radio_value( &mut self.count_up, true, "Count Up");
                ui.radio_value( &mut self.count_up, false, "Count Down");
            });

            let count_up = self.count_up;  // want to avoid transferring ownership of self to the thread
                                                 // cannot use let count_up = true as it would be set true each loop
            if ui.button("Connect & Send Message").clicked() {
                 // Immediate UI feedback
                self.status = "Connecting…".to_owned();

                // Clone the sender so the background thread can use it.
                let tx = self.tx.clone();

                // Spawn a new thread for networking.
                // This ensures the UI stays responsive.
                thread::spawn(move || {
                    // Build a tiny JSON payload using serde_json
                    let payload = json!({
                        "command": if count_up { "count_up" } else { "count_down" },
                        "value": "Hello from Assignment 2 client",
                        "time": SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0)
                    })
                    .to_string();

                    // Do the network work on a background thread so the UI never blocks
                    let result = send_and_receive(&payload);

                    // Report back to the UI
                    let _ = tx.send(match result {
                        Ok(reply) => format!("Received from server: {}", reply),
                        Err(e) => format!("Error: {}", e),
                    });
                });
            }

            ui.separator();
            ui.heading("Cobot State");

            // Toggle cobot
            let running_before = self.running;
            ui.checkbox(&mut self.running, "Running");
            
            // If user turned cobot off, update status
            if running_before && !self.running {
                self.cobot_speed = 0.0;
                self.cobot_status = "Stopped.".to_string();
            }

            // Cobot ID field
            ui.horizontal(|ui| {
                ui.label("Cobot ID:");
                ui.text_edit_singleline(&mut self.cobot_id);
            });

            // Position sliders
            ui.add(
                egui::Slider::new(&mut self.cobot_x, 0.0..=100.0)
                    .text("X position"),
            );
            ui.add(
                egui::Slider::new(&mut self.cobot_y, 0.0..=100.0)
                    .text("Y position"),
            );

            // Speed slider 
            ui.add(
                egui::Slider::new(&mut self.cobot_speed, 0.0..=100.0)
                    .text("Speed"),
            );

            // Status
            ui.horizontal(|ui| {
                ui.label("Status:");
                ui.text_edit_singleline(&mut self.cobot_status);
            });
            // Direction selection
            ui.horizontal(|ui| {
                ui.label("Direction:");
                if ui.radio(self.cobot_direction == "Up", "Up").clicked() {
                    self.cobot_direction = "Up".to_owned();
                }
                if ui.radio(self.cobot_direction == "Down", "Down").clicked() {
                    self.cobot_direction = "Down".to_owned();
                }
                if ui.radio(self.cobot_direction == "Left", "Left").clicked() {
                    self.cobot_direction = "Left".to_owned();
                }
                if ui.radio(self.cobot_direction == "Right", "Right").clicked() {
                    self.cobot_direction = "Right".to_owned();
                }
            });


            // Send cobot state
            if ui.button("Send cobot state").clicked() {
                if !self.running {
                    // If cobot is not running, do not send anything
                    self.status = "Cobot is not running – not sending state.".to_owned();
                } else {
                    self.status = "Sending cobot state".to_owned();

                    let tx = self.tx.clone();
                    // Copy cobot state values for thread
                    let cobot_id = self.cobot_id.clone();
                    let cobot_x = self.cobot_x;
                    let cobot_y = self.cobot_y;
                    let cobot_speed = self.cobot_speed;
                    let cobot_status = self.cobot_status.clone();

                    thread::spawn(move || {
                        let cobot_state = CobotState {
                            id: cobot_id,
                            x: cobot_x,
                            y: cobot_y,
                            speed: cobot_speed,
                            status: cobot_status,
                        };

                        // Send payload to server
                        let payload = match serde_json::to_string(&cobot_state) {
                            Ok(s) => s,
                            Err(e) => {
                                let _ = tx.send( format!("Error (cobot state serialization): {}",e));
                                return;
                            }
                        };

                        let result = send_and_receive(&payload);

                        let _ = tx.send(match result {
                            Ok(reply) => format!("Received: {}", reply),
                            Err(e) => format!("Error: {}", e),
                        });
                    });
                }
            }
            
            // If running, automatically send cobot state every second
            if self.running {
                let curr_time = timestamp_ms();

                // Find time since last update
                let mut time_since_update = 0;
                if curr_time >= self.last_send {
                    time_since_update = curr_time - self.last_send;
                }

                // Update every second
                if time_since_update >=1000 {
                    self.last_send = curr_time;

                    // Move cobat based on direction and speed
                    let step = self.cobot_speed * 0.1;

                    if self.cobot_direction == "Up" {
                        self.cobot_y += step;
                    }
                    else if self.cobot_direction == "Down" {
                        self.cobot_y -= step;
                    } 
                    else if self.cobot_direction == "Left" {
                        self.cobot_x -= step;
                    } 
                    else if self.cobot_direction == "Right" {
                        self.cobot_x += step;
                    }


                    // Automatic logging - always less than 5.
                    self.log.push(format!("Sent state to server. ID = {}, x={}, y={}, speed={}, status={}", self.cobot_id, self.cobot_x, self.cobot_y, self.cobot_speed, self.cobot_status));
                   
                    if self.log.len() > 5 {
                        self.log.remove(0);
                    }
                    self.status = "Sending cobot state".to_owned();
                    let tx = self.tx.clone();
                    let cobot_id = self.cobot_id.clone();
                    let cobot_x = self.cobot_x;
                    let cobot_y = self.cobot_y;
                    let cobot_speed = self.cobot_speed;
                    let cobot_status = self.cobot_status.clone();

                    thread::spawn(move || {
                        let cobot_state = CobotState {
                            id: cobot_id,
                            x: cobot_x,
                            y: cobot_y,
                            speed: cobot_speed,
                            status: cobot_status,
                        };

                        let payload = match serde_json::to_string(&cobot_state) {
                            Ok(s) => s,
                            Err(e) => {
                                let _ = tx.send(format!("Error (cobot state serialization): {}", e));
                                return;
                            }
                        };

                        let result = send_and_receive(&payload);

                        let _ = tx.send(match result {
                            Ok(reply) => reply,
                            Err(e) => format!("Error: {}", e),
                        });
                    });
                }
            }


            ui.separator();
            ui.label("Status / Response:");
            ui.code(&self.status);

            ui.separator();
            ui.label("Recent commands");
            for entry in &self.log {
                ui.monospace(entry);
            }
        });

        // Ask egui to redraw every 100 ms to stay responsive.
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}


//--------------------------------------------------------------
// Helper function that performs blocking TCP I/O.
// This runs on a background thread, so blocking is fine.
//--------------------------------------------------------------
fn send_and_receive(payload: &str) -> std::io::Result<String> {
    // Try to connect to the server.
    let mut stream = TcpStream::connect("127.0.0.1:5050")?;
    // Add a read timeout so we don't wait forever.
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;

    // Send the JSON string.
    // Adding a newline helps many basic echo servers read the message.
    stream.write_all(payload.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;

    // Buffer for server reply.
    let mut buf = [0u8; 1024];
    let n = stream.read(&mut buf)?;
    let reply = String::from_utf8_lossy(&buf[..n]).to_string();
    Ok(reply)
}


// Standard helper function for a millisecond timestamp (for JSON message timestamps).
fn timestamp_ms() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
