#![warn(clippy::all, rust_2018_idioms)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod rdfind_parser;
mod script_generator;

#[cfg(not(target_arch = "wasm32"))]
mod server;

pub use app::RdfindPlannerApp;

// Native entry point
#[cfg(not(target_arch = "wasm32"))]
fn main() {
    env_logger::init();
    
    let args: Vec<String> = std::env::args().collect();
    
    // Check for --help flag
    if args.iter().any(|arg| arg == "--help" || arg == "-h") {
        print_usage();
        return;
    }
    
    // Check for --serve flag to run in server mode
    if args.iter().any(|arg| arg == "--serve" || arg == "-s") {
        run_server_mode(&args);
    } else {
        run_gui_mode();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn run_gui_mode() {
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200.0, 800.0])
            .with_min_inner_size([800.0, 600.0])
            .with_title("Rdfind Duplicate Planner"),
        ..Default::default()
    };

    eframe::run_native(
        "Rdfind Duplicate Planner",
        native_options,
        Box::new(|cc| Ok(Box::new(RdfindPlannerApp::new(cc)))),
    ).expect("Failed to start GUI");
}

#[cfg(not(target_arch = "wasm32"))]
fn run_server_mode(args: &[String]) {
    use std::net::SocketAddr;
    
    // Parse port from arguments (--port 8080 or -p 8080)
    let port = args.windows(2)
        .find(|w| w[0] == "--port" || w[0] == "-p")
        .and_then(|w| w[1].parse::<u16>().ok())
        .unwrap_or(8080);
    
    // Parse static directory (--static ./dist or -d ./dist)
    let static_dir = args.windows(2)
        .find(|w| w[0] == "--static" || w[0] == "-d")
        .map(|w| w[1].clone())
        .unwrap_or_else(|| "dist".to_string());
    
    let addr: SocketAddr = format!("0.0.0.0:{}", port).parse().unwrap();
    
    println!("╔═══════════════════════════════════════════════════════════╗");
    println!("║           🔍 Rdfind Duplicate Planner Server              ║");
    println!("╠═══════════════════════════════════════════════════════════╣");
    println!("║  Server mode started                                      ║");
    println!("╚═══════════════════════════════════════════════════════════╝");
    println!();
    
    // Run the async server
    let rt = tokio::runtime::Runtime::new().expect("Failed to create Tokio runtime");
    rt.block_on(async {
        if let Err(e) = server::run_server(addr, &static_dir).await {
            eprintln!("Server error: {}", e);
            std::process::exit(1);
        }
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn print_usage() {
    println!("Usage: egui_rdfind_planner [OPTIONS]");
    println!();
    println!("Options:");
    println!("  --serve, -s          Run in server mode (REST API + static files)");
    println!("  --port, -p PORT      Server port (default: 8080)");
    println!("  --static, -d DIR     Static files directory (default: dist)");
    println!("  --help, -h           Show this help message");
    println!();
    println!("Without options, runs the native GUI application.");
}

// WASM entry point
#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;
    
    console_error_panic_hook::set_once();
    
    wasm_bindgen_futures::spawn_local(async {
        let web_options = eframe::WebOptions::default();
        
        // Get the canvas element by ID
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");
        
        let canvas = document
            .get_element_by_id("egui_canvas")
            .expect("Failed to find egui_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("egui_canvas is not a canvas element");
        
        eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| Ok(Box::new(RdfindPlannerApp::new(cc)))),
            )
            .await
            .expect("Failed to start eframe");
    });
}
