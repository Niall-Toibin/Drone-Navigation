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
        }
    }
}

//--------------------------------------------------------------
// Main eGUI update function -- See Rust Tutorial 4 for description
//--------------------------------------------------------------
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Pick up any new messages from the background thread.
        // Using try_recv means the UI never blocks.        
        while let Ok(msg) = self.rx.try_recv() {
            self.status = msg;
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

            // Testing button to verify cobot drawn on workspace

            if ui.button("Send test cobot").clicked() {
                self.status = "Sending test state".to_owned();

                let tx = self.tx.clone();
                thread::spawn(move || {
                    let test_cobot = CobotState {
                        id: "test".to_string(),
                        x: 20.0,
                        y: 30.0,
                        speed: 0.0,
                        status: "Ok".to_string(),
                    };

                    let payload = match serde_json::to_string(&test_cobot) {
                        Ok(s) => s,
                        Err(e) => {
                            let _ = tx.send(format!("Error serializing state: {}", e));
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
            


            ui.separator();
            ui.label("Status / Response:");
            ui.code(&self.status);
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
