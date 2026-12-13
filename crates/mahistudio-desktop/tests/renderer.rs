//! Exercise the same dual Iced renderer used by the desktop, with no window manager.
use iced::{Color, Font, Pixels, Renderer, Size};
use iced_core::renderer::Headless;

#[test]
fn automatically_selects_a_working_backend_and_can_render_on_cpu() {
    let instance = iced::wgpu::Instance::new(&iced::wgpu::InstanceDescriptor {
        backends: iced::wgpu::Backends::PRIMARY,
        ..Default::default()
    });
    for adapter in instance.enumerate_adapters(iced::wgpu::Backends::PRIMARY) {
        let info = adapter.get_info();
        println!(
            "Hardware: {} ({:?}, {:?})",
            info.name, info.device_type, info.backend
        );
    }
    for backend in [None, Some("tiny-skia")] {
        let mut renderer = pollster::block_on(Renderer::new(Font::DEFAULT, Pixels(14.), backend))
            .expect("usable rendering backend");
        println!("requested {backend:?}, selected {}", renderer.name());
        if backend.is_some() {
            assert_eq!(renderer.name(), "tiny-skia");
        }
        let rgba = renderer.screenshot(Size::new(64, 32), 1.0, Color::from_rgb8(68, 74, 255));
        assert_eq!(rgba.len(), 64 * 32 * 4);
        assert!(
            rgba.as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[2] == 255 && pixel[3] == 255 && pixel[0] < 100)
        );
    }
}
