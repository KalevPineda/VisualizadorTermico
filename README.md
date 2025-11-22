#  Visualizador Térmico 3D

Este proyecto es una herramienta de visualización científica de alto rendimiento escrita en **Rust** utilizando el motor gráfico **Macroquad**.

Su objetivo es renderizar en tiempo real los datos radiométricos provenientes de una cámara térmica, generando una **topografía 3D** donde la altura y el color representan la temperatura exacta de cada píxel del sensor.

## Características Principales

*   **Renderizado GPU:** Visualización fluida de nubes de puntos (aprox. 50,000 puntos) a 60 FPS.
*   **Mapa de Calor Dinámico:** Coloración automática basada en el rango dinámico de la escena (Auto-AGC: Azul=Frío $\rightarrow$ Rojo=Caliente).
*   **Topografía Térmica:** Representación volumétrica donde el eje Y (altura) equivale a la temperatura.
*   **Navegación Profesional:** Controles de cámara orbitales similares a Blender o software CAD.
*   **Inspector de Precisión:** Herramienta para seleccionar coordenadas $(X, Y)$ específicas y leer su temperatura con precisión decimal.
*   **Cliente de Red:** Se conecta vía HTTP a la API de recolección (Python/FastAPI) para descargar los *Frames* en formato binario crudo (`Float32`).

## Arquitectura del Sistema

Este visualizador actúa como el **Cliente (Frontend)** en una arquitectura distribuida:

1.  **Cámara (Hardware):** Captura la imagen.
2.  **Daemon C++ (Raspberry Pi):** Extrae los datos Raw y los publica en ZeroMQ.
3.  **API Python (Servidor):** Recibe los datos y los expone en el endpoint `/thermal/raw`.
4.  **Visualizador Rust (Este Software):** Consume el endpoint, reconstruye la matriz y la dibuja en 3D.

```mermaid
graph LR
    A[Cámara USB] -->|LibUVC| B(Daemon C++)
    B -->|ZeroMQ| C(API Python)
    C -->|HTTP Binary| D[Visualizador Rust 3D]
```



## Requisitos Previos

Para ejecutar este proyecto necesitas tener instalado el entorno de desarrollo de **Rust**:

```bash
# Instalar Rust (Linux / macOS)
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

## Instalación y Ejecución

1.  **Clonar el repositorio o entrar a la carpeta:**
    ```bash
    cd visualizador_termico
    ```

2.  **Compilar y Ejecutar:**
    Cargo descargará automáticamente las dependencias (`macroquad`, `ureq`, `byteorder`) y lanzará la ventana.
    ```bash
    cargo run --release
    ```
    *(Usar `--release` optimiza el binario para máximo rendimiento gráfico).*


## Controles y Navegación

El sistema utiliza un modelo de **Cámara Orbital**. La cámara gira alrededor de un punto de interés (el centro de la matriz térmica).

| Acción | Control (Ratón/Teclado) | Descripción |
| :--- | :--- | :--- |
| **Orbitar** | `Click Izquierdo` + Arrastrar | Gira la cámara alrededor del modelo 3D. |
| **Zoom** | `Rueda del Ratón` | Acerca o aleja la cámara. |
| **Pan (Desplazar)** | `Click Derecho` + Arrastrar | Mueve el centro de atención lateralmente. |
| **Centrar** | Tecla `C` | Resetea la cámara a la posición inicial. |



## Interfaz de Usuario (UI)

El panel flotante semitransparente permite controlar la conexión y el análisis:

### 1. Configuración de Conexión
*   **IP Servidor:** Ingresa la IP de la Raspberry Pi (ej. `192.168.1.50`) o `127.0.0.1` si es local.
*   **Puerto:** Por defecto `8000`.
*   **Botón "ACTUALIZAR FRAME":** Solicita una nueva captura instantánea al servidor. La descarga es asíncrona (no congela la pantalla).

### 2. Inspector
*   **Sliders X / Y:** Permiten mover el **cursor verde** sobre la matriz.
*   **TEMP:** Muestra la temperatura exacta en grados Celsius del punto seleccionado por los sliders.

## Solución de Problemas

*   **"Sin conexión" / "Error HTTP":**
    *   Verifica que la API Python (`api_termica.py`) esté corriendo en la IP y puerto especificados.
    *   Asegúrate de que no haya un firewall bloqueando el puerto 8000.
*   **Rendimiento lento:**
    *   Asegúrate de compilar con `cargo run --release`. El modo `debug` es significativamente más lento.
*   **Error de compilación en Linux:**
    *   Macroquad requiere librerías del sistema. En Ubuntu/Debian instala:
        `sudo apt install libasound2-dev libxi-dev libgl1-mesa-dev`


**Developed with 🦀 Rust & ❤️ for Science**