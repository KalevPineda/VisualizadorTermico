use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui};
use byteorder::{LittleEndian, ReadBytesExt};
use std::io::Cursor;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

// Configuración
const WIDTH: usize = 256;
const HEIGHT: usize = 192;

// Estructura para datos de red
struct FetchResult {
    data: Vec<f32>,
    min_temp: f32,
    max_temp: f32,
}

// --- ESTRUCTURA DE CÁMARA ORBITAL ---
struct OrbitCamera {
    target: Vec3,       // El punto que miramos (Centro de la matriz)
    distance: f32,      // Zoom (Radio)
    yaw: f32,           // Rotación Horizontal (Ángulo)
    pitch: f32,         // Rotación Vertical (Ángulo)
}

impl OrbitCamera {
    fn new() -> Self {
        Self {
            target: vec3(WIDTH as f32 / 2.0, 0.0, HEIGHT as f32 / 2.0),
            distance: 250.0,
            yaw: 1.57, // 90 grados inicial
            pitch: 1.0, // 45 grados inicial
        }
    }

    fn update(&mut self) {
        // Evitar mover la cámara si estamos interactuando con la UI
        if root_ui().is_mouse_captured() {
            return;
        }

        let mouse_delta = mouse_delta_position();
        //let dt = get_frame_time();

        // 1. ZOOM (Rueda del ratón)
        let (_, wheel_y) = mouse_wheel();
        if wheel_y != 0.0 {
            self.distance -= wheel_y * 10.0;
            if self.distance < 10.0 { self.distance = 10.0; }
            if self.distance > 800.0 { self.distance = 800.0; }
        }

        // 2. PAN (Mover el objetivo): Click Derecho o Shift+Izquierdo
        if is_mouse_button_down(MouseButton::Right) || (is_key_down(KeyCode::LeftShift) && is_mouse_button_down(MouseButton::Left)) {
            // Calculamos vectores relativos a la cámara para movernos "plano"
            let forward = vec3(self.yaw.cos(), 0.0, self.yaw.sin());
            let right = vec3(-self.yaw.sin(), 0.0, self.yaw.cos());
            
            let speed = self.distance * 0.005; // Velocidad proporcional al zoom
            self.target -= right * mouse_delta.x * speed * 500.0; // Pan X
            self.target += forward * mouse_delta.y * speed * 500.0; // Pan Z (Adelante/Atras en el plano)
        }
        // 3. ORBITAR (Rotar alrededor): Click Izquierdo
        else if is_mouse_button_down(MouseButton::Left) {
            self.yaw -= mouse_delta.x * 2.0;
            self.pitch += mouse_delta.y * 2.0;

            // Limitar el pitch para no dar la vuelta completa (Gimbal lock prevention)
            // Entre 0.1 (casi piso) y PI/2 (cenital)
            self.pitch = self.pitch.clamp(0.1, 1.55);
        }
        
        // 4. RESET (Tecla C)
        if is_key_pressed(KeyCode::C) {
            self.target = vec3(WIDTH as f32 / 2.0, 0.0, HEIGHT as f32 / 2.0);
            self.distance = 250.0;
            self.pitch = 1.0;
        }
    }

    // Generar la estructura de cámara para Macroquad
    fn get_camera_struct(&self) -> Camera3D {
        // Conversión de Coordenadas Esféricas a Cartesianas
        let x = self.target.x + self.distance * self.pitch.cos() * self.yaw.cos();
        let y = self.target.y + self.distance * self.pitch.sin();
        let z = self.target.z + self.distance * self.pitch.cos() * self.yaw.sin();

        Camera3D {
            position: vec3(x, y, z),
            target: self.target,
            up: vec3(0.0, 1.0, 0.0),
            ..Default::default()
        }
    }
}

#[macroquad::main("Visualizador Térmico 3D")]
async fn main() {
    // --- ESTADO INICIAL ---
    let mut server_ip = String::from("127.0.0.1");
    let mut server_port = String::from("8000");
    let mut status_msg = String::from("Conecta para iniciar.");
    
    let mut thermal_data: Vec<f32> = vec![20.0; WIDTH * HEIGHT];
    let mut min_temp = 20.0;
    let mut max_temp = 35.0;
    
    // Canal de comunicación asíncrono
    let (tx, rx): (Sender<Result<FetchResult, String>>, Receiver<Result<FetchResult, String>>) = channel();
    let mut is_fetching = false;

    // Instanciamos nuestra nueva cámara
    let mut cam = OrbitCamera::new();
    
    // Cursor 3D
    let mut selected_x: usize = WIDTH / 2;
    let mut selected_y: usize = HEIGHT / 2;

    loop {
        // --- 1. LÓGICA DE RED ---
        if let Ok(result) = rx.try_recv() {
            is_fetching = false;
            match result {
                Ok(res) => {
                    thermal_data = res.data;
                    min_temp = res.min_temp;
                    max_temp = res.max_temp;
                    status_msg = format!("Rango: {:.1} - {:.1} C", min_temp, max_temp);
                }
                Err(e) => status_msg = format!("Error: {}", e),
            }
        }

        // --- 2. ACTUALIZAR CÁMARA ---
        cam.update();

        // --- 3. RENDERIZADO 3D ---
        clear_background(Color::new(0.05, 0.05, 0.08, 1.0)); // Fondo oscuro profesional

        // Activar cámara 3D
        set_camera(&cam.get_camera_struct());

        // Dibujar Grilla Base (Piso)
        draw_grid(20, 50.0, Color::new(0.2, 0.2, 0.2, 0.5), Color::new(0.1, 0.1, 0.1, 0.5));

        // Dibujar Terreno Térmico (Nube de puntos optimizada)
        // Iteramos con step_by(2) para mantener 60 FPS estables con muchos puntos
        let step = 2; 
        for y in (0..HEIGHT).step_by(step) {
            for x in (0..WIDTH).step_by(step) {
                let idx = y * WIDTH + x;
                let temp = thermal_data[idx];
                
                // Altura exagerada para mejor visualización
                let height = (temp - min_temp) * 4.0; 
                
                // Gradiente Térmico Manual (Azul->Verde->Rojo)
                let t_norm = (temp - min_temp) / (max_temp - min_temp + 0.001);
                let color = if t_norm < 0.5 {
                    // Azul a Verde
                    Color::new(0.0, t_norm * 2.0, 1.0 - t_norm * 2.0, 1.0)
                } else {
                    // Verde a Rojo
                    Color::new((t_norm - 0.5) * 2.0, (1.0 - t_norm) * 2.0, 0.0, 1.0)
                };

                // Dibujar voxel
                draw_cube(vec3(x as f32, height / 2.0, y as f32), vec3(1.8, height.abs(), 1.8), None, color);
            }
        }

        // Dibujar Cursor Seleccionado
        let idx_sel = selected_y * WIDTH + selected_x;
        let temp_sel = if idx_sel < thermal_data.len() { thermal_data[idx_sel] } else { 0.0 };
        let h_sel = (temp_sel - min_temp) * 4.0;
        
        // Indicador visual donde está el cursor
        let cursor_pos = vec3(selected_x as f32, h_sel + 2.0, selected_y as f32);
        draw_cube(cursor_pos, vec3(3.0, 3.0, 3.0), None, WHITE);
        draw_line_3d(cursor_pos, cursor_pos + vec3(0., 20., 0.), WHITE); // Linea guia vertical

        set_default_camera();

        // --- 4. INTERFAZ DE USUARIO (UI) ---
        // Panel de control
        root_ui().window(hash!(), vec2(20., 20.), vec2(280., 320.), |ui| {
            ui.label(None, " -- CONEXION API --");
            ui.label(None, "IP:");
            ui.input_text(hash!(), "", &mut server_ip);
            ui.label(None, "Puerto:");
            ui.input_text(hash!(), "", &mut server_port);
            
            if ui.button(None, "DESCARGAR FRAME RAW") {
                if !is_fetching {
                    is_fetching = true;
                    status_msg = String::from("Descargando...");
                    
                    let ip = server_ip.clone();
                    let port = server_port.clone();
                    let tx_clone = tx.clone();

                    thread::spawn(move || {
                        let url = format!("http://{}:{}/thermal/raw", ip, port);
                        let agent = ureq::AgentBuilder::new().timeout_read(std::time::Duration::from_secs(3)).build();
                        
                        match agent.get(&url).call() {
                            Ok(r) => {
                                let mut bytes = Vec::new();
                                if r.into_reader().read_to_end(&mut bytes).is_ok() {
                                    let mut floats = Vec::with_capacity(WIDTH * HEIGHT);
                                    let mut rdr = Cursor::new(bytes);
                                    let mut min = 1000.0;
                                    let mut max = -1000.0;

                                    while let Ok(f) = rdr.read_f32::<LittleEndian>() {
                                        floats.push(f);
                                        if f < min { min = f; }
                                        if f > max { max = f; }
                                    }
                                    
                                    if floats.len() == WIDTH * HEIGHT {
                                        let _ = tx_clone.send(Ok(FetchResult { data: floats, min_temp: min, max_temp: max }));
                                    } else {
                                        let _ = tx_clone.send(Err(format!("Datos corruptos ({})", floats.len())));
                                    }
                                }
                            },
                            Err(e) => { let _ = tx_clone.send(Err(format!("Error HTTP: {}", e))); }
                        }
                    });
                }
            }
            ui.label(None, &status_msg);
            
            ui.separator();
            ui.label(None, " -- INSPECTOR --");
            
            let mut val_x = selected_x as f32;
            let mut val_y = selected_y as f32;
            ui.slider(hash!(), "X", 0.0..255.0, &mut val_x);
            ui.slider(hash!(), "Y", 0.0..191.0, &mut val_y);
            selected_x = val_x as usize;
            selected_y = val_y as usize;

            ui.label(None, &format!("Temp: {:.2} C", temp_sel));
        });

        // Overlay Informativo Inferior
        draw_rectangle(0., screen_height() - 30., screen_width(), 30., Color::new(0., 0., 0., 0.7));
        draw_text("Click Izq: Rotar | Rueda: Zoom | Click Der: Pan | 'C': Centrar", 20.0, screen_height() - 10.0, 20.0, WHITE);

        next_frame().await
    }
}