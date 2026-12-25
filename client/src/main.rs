use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};

const MAX_CELLS: usize = 4096;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
struct FrameParams {
    frame_parity: u32,
    cols: u32,
    rows: u32,
    _pad: u32,
    fg_color: [f32; 4],
    bg_color: [f32; 4],
}

#[derive(Serialize)]
struct RenderRequest<'a> {
    payload: &'a str,
    cols: u32,
    rows: u32,
}

#[derive(Deserialize)]
struct RenderResponse {
    cells_b64: String,
    remaining_credits: u64,
}

fn fetch_cells_from_cloud(server_url: &str, api_key: &str, text: &str, cols: u32, rows: u32) -> Result<Vec<u8>, String> {
    let req = RenderRequest { payload: text, cols, rows };
    let resp: RenderResponse = ureq::post(&format!("{}/v1/render", server_url))
        .set("x-qshrift-key", api_key)
        .send_json(&req)
        .map_err(|e| format!("API შეცდომა: {}", e))?
        .into_json()
        .map_err(|e| format!("JSON შეცდომა: {}", e))?;

    println!("დარჩენილი API კვოტა: {}", resp.remaining_credits);
    STANDARD.decode(&resp.cells_b64).map_err(|e| format!("Base64 შეცდომა: {}", e))
}

fn main() {
    if std::env::var("WGPU_BACKEND").is_err() {
        std::env::set_var("WGPU_BACKEND", "gl");
    }
    pollster::block_on(run());
}
async fn run() {
    let server_url = std::env::var("QSHRIFT_SERVER").unwrap_or_else(|_| "http://127.0.0.1:8080".to_string());
    let api_key = std::env::var("QSHRIFT_KEY").unwrap_or_else(|_| "qsh_live_client_001".to_string());

    let cols = 64u32;
    let rows = 14u32;
    let secret_payload = "BANK_API_SECRET=sk-prod-9918273645 | ქართული_საიდუმლო_კოდი_2026";
    let mut padded_text = secret_payload.to_string();
    let len = padded_text.chars().count();
    let total = (cols * rows) as usize;
    if len < total {
        padded_text.push_str(&" ".repeat(total - len));
    }

    let mut cell_bytes = fetch_cells_from_cloud(&server_url, &api_key, &padded_text, cols, rows)
        .expect("სერვერთან კავშირი ან ლიცენზია არავალიდურია!");
    cell_bytes.resize(MAX_CELLS * 96, 0);

    let event_loop = EventLoop::new().unwrap();
    let window = Arc::new(
        WindowBuilder::new()
            .with_title("Qshrift Thin Client (Cloud Protected)")
            .with_inner_size(winit::dpi::LogicalSize::new(1024.0, 364.0))
            .with_visible(true)
            .build(&event_loop)
            .unwrap(),
    );

    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::util::backend_bits_from_env().unwrap_or(wgpu::Backends::GL),
        ..Default::default()
    });

    let surface = instance.create_surface(window.clone()).unwrap();
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        })
        .await
        .unwrap();

    let (device, queue) = adapter
        .request_device(
            &wgpu::DeviceDescriptor {
                required_limits: adapter.limits(),
                ..Default::default()
            },
            None,
        )
        .await
        .unwrap();

    let surface_caps = surface.get_capabilities(&adapter);
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: surface_caps.formats[0],
        width: 1024,
        height: 364,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode: surface_caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 1,
    };
    surface.configure(&device, &config);
    let shader_src = format!(
        "{}\n{}",
        r#"
        struct VertexOut {
            @builtin(position) pos: vec4<f32>,
            @location(0) uv: vec2<f32>,
        };
        @vertex
        fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
            var pos = array<vec2<f32>, 6>(
                vec2<f32>(-1.0, -1.0), vec2<f32>( 1.0, -1.0), vec2<f32>(-1.0,  1.0),
                vec2<f32>(-1.0,  1.0), vec2<f32>( 1.0, -1.0), vec2<f32>( 1.0,  1.0)
            );
            var out: VertexOut;
            out.pos = vec4<f32>(pos[idx], 0.0, 1.0);
            out.uv = vec2<f32>((pos[idx].x + 1.0) * 0.5, (1.0 - pos[idx].y) * 0.5);
            return out;
        }
        "#,
        include_str!("shader.wgsl")
    );

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Thin Client Shader"),
        source: wgpu::ShaderSource::Wgsl(shader_src.into()),
    });

    let cell_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Cloud Cell Buffer"),
        contents: &cell_bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    });

    let mut frame_params = FrameParams {
        frame_parity: 0,
        cols,
        rows,
        _pad: 0,
        fg_color: [0.02, 0.02, 0.03, 1.0],
        bg_color: [0.94, 0.95, 0.93, 1.0],
    };

    let param_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Params Buffer"),
        contents: bytemuck::bytes_of(&frame_params),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    });

    let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    });

    let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bind_group_layout,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: cell_buffer.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: param_buffer.as_entire_binding() },
        ],
    });

    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[&bind_group_layout],
        push_constant_ranges: &[],
    });

    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState { module: &shader, entry_point: "vs_main", buffers: &[] },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: "fs_main",
            targets: &[Some(config.format.into())],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
    });
    let mut frame_counter: u64 = 0;

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Poll);
            match event {
                Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => elwt.exit(),
                Event::AboutToWait => window.request_redraw(),
                Event::WindowEvent { event: WindowEvent::RedrawRequested, .. } => {
                    frame_counter = frame_counter.wrapping_add(1);
                    frame_params.frame_parity = (frame_counter % 4) as u32;
                    queue.write_buffer(&param_buffer, 0, bytemuck::bytes_of(&frame_params));

                    if let Ok(output) = surface.get_current_texture() {
                        let view = output.texture.create_view(&wgpu::TextureViewDescriptor::default());
                        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
                        {
                            let mut rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                label: None,
                                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                    view: &view,
                                    resolve_target: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                        store: wgpu::StoreOp::Store,
                                    },
                                })],
                                depth_stencil_attachment: None,
                                timestamp_writes: None,
                                occlusion_query_set: None,
                            });
                            rpass.set_pipeline(&pipeline);
                            rpass.set_bind_group(0, &bind_group, &[]);
                            rpass.draw(0..6, 0..1);
                        }
                        queue.submit(std::iter::once(encoder.finish()));
                        output.present();
                    }
                }
                _ => {}
            }
        })
        .unwrap();
}
