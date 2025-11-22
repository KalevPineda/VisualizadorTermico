use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui}; 
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

// Configuración de la Matriz Térmica
const WIDTH: usize = 256;
const HEIGHT: usize = 192;

// Estructura para pasar datos entre el hilo de red y el de renderizado
struct FetchResult {
    data: Vec<f32>,
    min_temp: f32,
    max_temp: f32,
}

#[macroquad::main("Visualizador Térmico 3D")]
async fn main() {
    // Estado de la Interfaz
    let mut server_ip = String::from("127.0.0.1");
    let mut server_port = String::from("8000");
    let mut status_msg = String::from("Listo para conectar.");
    
    // Datos Térmicos
    let mut thermal_data: Vec<f32> = vec![20.0; WIDTH * HEIGHT];
    let mut min_temp = 20.0;
    let mut max_temp = 35.0;
    
    // Hilos y Comunicación
    let (tx, rx): (Sender<Result<FetchResult, String>>, Receiver<Result<FetchResult, String>>) = channel();
    let mut is_fetching = false;

    // Configuración de Cámara 3D
    let mut cam_x = 128.0;
    let mut cam_y = 150.0;
    let mut cam_z = 200.0;
    
    // Para la selección del pixel (Indices enteros)
    let mut selected_x: usize = WIDTH / 2;
    let mut selected_y: usize = HEIGHT / 2;

    loop {
        // --- 1. LÓGICA DE RED (NO BLOQUEANTE) ---
        if let Ok(result) = rx.try_recv() {
            is_fetching = false;
            match result {
                Ok(res) => {
                    thermal_data = res.data;
                    min_temp = res.min_temp;
                    max_temp = res.max_temp;
                    status_msg = format!("Datos recibidos. Rango: {:.1} - {:.1} C", min_temp, max_temp);
                }
                Err(e) => {
                    status_msg = format!("Error: {}", e);
                }
            }
        }

        // --- 2. INPUTS DE CÁMARA (WASD + Flechas) ---
        if is_key_down(KeyCode::W) { cam_z -= 4.0; }
        if is_key_down(KeyCode::S) { cam_z += 4.0; }
        if is_key_down(KeyCode::A) { cam_x -= 4.0; }
        if is_key_down(KeyCode::D) { cam_x += 4.0; }
        if is_key_down(KeyCode::Up) { cam_y += 4.0; }
        if is_key_down(KeyCode::Down) { cam_y -= 4.0; }

        // --- 3. RENDERIZADO 3D ---
        clear_background(BLACK);

        set_camera(&Camera3D {
            position: vec3(cam_x, cam_y, cam_z),
            up: vec3(0., 1., 0.),
            target: vec3(WIDTH as f32 / 2.0, 0.0, HEIGHT as f32 / 2.0),
            ..Default::default()
        });

        // Dibujar malla de puntos (Terreno Térmico)
        // Optimizamos dibujando solo si la temperatura varía un poco para rendimiento
        for y in (0..HEIGHT).step_by(2) { // Step para mejorar FPS si es necesario
            for x in (0..WIDTH).step_by(2) {
                let idx = y * WIDTH + x;
                let temp = thermal_data[idx];
                
                // Altura basada en temperatura
                let height = (temp - min_temp) * 5.0; 
                
                // Color Heatmap
                let t_norm = (temp - min_temp) / (max_temp - min_temp + 0.001);
                // Gradiente simple: Azul (frio) -> Rojo (caliente)
                let color = Color::new(t_norm, 0.2, 1.0 - t_norm, 1.0);

                // Dibujamos cubo pequeño
                draw_cube(vec3(x as f32, height, y as f32), vec3(1.5, 1.5, 1.5), None, color);
            }
        }

        // Obtener temperatura del cursor seleccionado
        let idx_sel = selected_y * WIDTH + selected_x;
        // Protección de límites del vector
        let temp_sel = if idx_sel < thermal_data.len() { thermal_data[idx_sel] } else { 0.0 };
        let h_sel = (temp_sel - min_temp) * 5.0;
        
        // Dibujar Cursor
        draw_cube(vec3(selected_x as f32, h_sel + 5.0, selected_y as f32), vec3(3.0, 30.0, 3.0), None, WHITE);
        draw_cube_wires(vec3(selected_x as f32, h_sel + 5.0, selected_y as f32), vec3(3.0, 30.0, 3.0), GREEN);

        set_default_camera();

        // --- 4. INTERFAZ DE USUARIO (UI) ---
        root_ui().window(hash!(), vec2(20., 20.), vec2(300., 300.), |ui| {
            ui.label(None, "CONFIGURACION DE CONEXION");
            ui.separator();
            
            ui.label(None, "IP Servidor:");
            ui.input_text(hash!(), "", &mut server_ip);
            
            ui.label(None, "Puerto:");
            ui.input_text(hash!(), "", &mut server_port);
            
            ui.separator();
            
            if ui.button(None, "ACTUALIZAR DATOS") {
                if !is_fetching {
                    is_fetching = true;
                    status_msg = String::from("Solicitando datos...");
                    
                    let ip = server_ip.clone();
                    let port = server_port.clone();
                    let tx_clone = tx.clone();

                    thread::spawn(move || {
                        let url = format!("http://{}:{}/thermal/raw", ip, port);
                        // Timeout corto para no colgar la UI si no hay server
                        let agent = ureq::AgentBuilder::new().timeout_read(std::time::Duration::from_secs(3)).build();
                        let resp = agent.get(&url).call();
                        
                        match resp {
                            Ok(r) => {
                                let mut bytes = Vec::new();
                                if let Err(_) = r.into_reader().read_to_end(&mut bytes) {
                                    let _ = tx_clone.send(Err("Error leyendo bytes".to_string()));
                                    return;
                                }
                                
                                let mut floats = Vec::new();
                                let mut rdr = Cursor::new(bytes);
                                let mut min = 1000.0;
                                let mut max = -1000.0;

                                while let Ok(f) = rdr.read_f32::<LittleEndian>() {
                                    floats.push(f);
                                    if f < min { min = f; }
                                    if f > max { max = f; }
                                }
                                
                                if floats.len() == WIDTH * HEIGHT {
                                    let _ = tx_clone.send(Ok(FetchResult {
                                        data: floats,
                                        min_temp: min,
                                        max_temp: max,
                                    }));
                                } else {
                                    let _ = tx_clone.send(Err(format!("Tamaño incorrecto: {}", floats.len())));
                                }
                            },
                            Err(e) => {
                                let _ = tx_clone.send(Err(format!("Error HTTP: {}", e)));
                            }
                        }
                    });
                }
            }
            
            ui.label(None, &status_msg);
            ui.separator();
            
            ui.label(None, "INSPECTOR DE PIXEL");
            
            // --- CORRECCIÓN DE SLIDERS ---
            // Creamos variables flotantes temporales para la UI
            let mut val_x = selected_x as f32;
            let mut val_y = selected_y as f32;
            
            ui.slider(hash!(), "Pos X", 0.0..255.0, &mut val_x);
            ui.slider(hash!(), "Pos Y", 0.0..191.0, &mut val_y);
            
            // Asignamos de vuelta a los enteros
            selected_x = val_x as usize;
            selected_y = val_y as usize;
            // -----------------------------

            ui.label(None, &format!("Temp en [{}, {}]:", selected_x, selected_y));
            ui.label(None, &format!("{:.2} C", temp_sel));
        });

        draw_text("WASD: Mover Camara | Flechas: Subir/Bajar", 20.0, screen_height() - 30.0, 20.0, WHITE);

        next_frame().await
    }
}